//! The message texts of the SHC. The controller sends only a message type; the wording lives in
//! the plugins of its resource server, as it does for the original app: a plugin names a title
//! and a body tag per message type and brings the translations of those tags.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use async_trait::async_trait;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use livisi_postgres::PostgresPluginTextsRepository;

use crate::application::{AppState, Mode};

/// The version of the original web app the plugin index is asked for.
const CORE_VERSION: &str = "3.44.13";
/// Plugins fetched per request; a bundle of one request is a few MB.
const PLUGINS_PER_REQUEST: usize = 8;
const MESSAGE_PLUGIN_TYPES: [&str; 3] = ["device", "shc", "service"];
/// Raised when what is read out of the plugins changes, so texts stored by an older gateway are read again.
const TEXT_FORMAT: &str = "2";
/// The key under which the name of a plugin is kept: `<product type>-AppName`. Messages such as
/// `ProductLoadingFailed` fill their `{AppName}` placeholder with it.
pub const APP_NAME_MESSAGE: &str = "AppName";

/// The wording of one message type, per language, with the placeholders still in it
/// (`{DeviceName}`, `{LocationName}`, `{MessageDate}` …).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessageTemplate {
    pub title: BTreeMap<String, String>,
    pub body: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

/// Keyed like the original app does: `<product type>-<message type>`, and for the messages a
/// device type words differently `<product type>-<device type>-<message type>`.
pub type MessageTemplates = BTreeMap<String, MessageTemplate>;

#[derive(Debug, Serialize)]
pub struct MessageTemplatesResponse {
    pub templates: MessageTemplates,
}

static PRODUCT_TYPE_LITERAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bProductType:"([^"]+)""#).expect("a constant pattern"));
static PRODUCT_TYPE_CONSTANT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"productType\s*[:=]\s*(?:[\w$.()]*getProductType\()?"([^"]+)""#)
        .expect("a constant pattern")
});
static MESSAGE_ENTRY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"([A-Za-z0-9_]+):\{Title:"([^"]+)",Body:"([^"]+)""#).expect("a constant pattern")
});
static APP_NAME_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\bAppName:"([^"]+)""#).expect("a constant pattern"));
static ICON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"Icon:"([^"]+)""#).expect("a constant pattern"));
static STRING_LITERAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""([^"]*)""#).expect("a constant pattern"));

/// The text from the opening brace at `start` to its closing brace.
fn balanced_block(source: &str, start: usize) -> Option<&str> {
    let mut depth = 0usize;
    for (offset, byte) in source.as_bytes()[start..].iter().enumerate() {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return source.get(start..=start + offset);
                }
            }
            _ => {}
        }
    }
    None
}

/// Every `<marker>{ ... }` block of the plugin code; `marker` must not be part of a longer name.
fn blocks_after<'a>(source: &'a str, marker: &str) -> Vec<(usize, &'a str)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(position) = source[from..].find(marker) {
        let at = from + position;
        let preceded_by_name = source[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        let open = at + marker.len() - 1;
        if !preceded_by_name && let Some(block) = balanced_block(source, open) {
            found.push((at, block));
        }
        from = at + marker.len();
    }
    found
}

/// The name the plugin's messages are sent under, e.g. `core.RWE` or `CosipDevices.RWE`.
fn product_type(content: &str) -> Option<String> {
    PRODUCT_TYPE_LITERAL
        .captures(content)
        .or_else(|| PRODUCT_TYPE_CONSTANT.captures(content))
        .map(|captures| captures[1].to_string())
}

/// `(message type, title tag, body tag, icon)` of every message of a block.
fn entries(block: &str) -> Vec<(String, String, String, Option<String>)> {
    let matches: Vec<_> = MESSAGE_ENTRY.captures_iter(block).collect();
    matches
        .iter()
        .enumerate()
        .filter_map(|(index, captures)| {
            let whole = captures.get(0)?;
            let end = matches
                .get(index + 1)
                .and_then(|next| next.get(0))
                .map_or(block.len(), |next| next.start());
            let icon = ICON
                .captures(&block[whole.end()..end])
                .map(|icon| icon[1].to_string());
            Some((
                captures[1].to_string(),
                captures[2].to_string(),
                captures[3].to_string(),
                icon,
            ))
        })
        .collect()
}

/// The device type a supported device of the plugin stands for, from its `DeviceUid`
/// expression (`<product type> + ".SIR." + <version>` is the type `SIR`).
fn device_type(uid_expression: &str) -> Option<String> {
    STRING_LITERAL
        .captures_iter(uid_expression)
        .filter_map(|literal| {
            literal[1]
                .trim_matches('.')
                .rsplit('.')
                .next()
                .filter(|token| token.len() >= 2 && !token.chars().all(|c| c.is_ascii_digit()))
                .map(str::to_string)
        })
        .last()
}

fn words(localization: &Value, tag: &str) -> BTreeMap<String, String> {
    localization
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(language, texts)| {
            let text = texts.get(tag)?.as_str()?;
            Some((language.clone(), text.to_string()))
        })
        .collect()
}

fn template(
    localization: &Value,
    title_tag: &str,
    body_tag: &str,
    icon: Option<String>,
) -> Option<MessageTemplate> {
    let title = words(localization, title_tag);
    let body = words(localization, body_tag);
    if title.is_empty() && body.is_empty() {
        return None;
    }
    Some(MessageTemplate { title, body, icon })
}

/// What one plugin says about its messages.
pub fn templates_of_plugin(content: &str, localization: &Value) -> MessageTemplates {
    let mut templates = MessageTemplates::new();
    let Some(product) = product_type(content) else {
        return templates;
    };
    if let Some(tag) = APP_NAME_TAG.captures(content) {
        let names = words(localization, &tag[1]);
        if !names.is_empty() {
            templates.insert(
                format!("{product}-{APP_NAME_MESSAGE}"),
                MessageTemplate {
                    title: names,
                    body: BTreeMap::new(),
                    icon: None,
                },
            );
        }
    }
    for (_, block) in blocks_after(content, "Messages:{") {
        for (message, title, body, icon) in entries(block) {
            if let Some(found) = template(localization, &title, &body, icon) {
                templates
                    .entry(format!("{product}-{message}"))
                    .or_insert(found);
            }
        }
    }
    for (at, block) in blocks_after(content, "CustomMessages:{") {
        let Some(uid_at) = content[..at].rfind("DeviceUid:") else {
            continue;
        };
        let expression = content[uid_at..at].split(',').next().unwrap_or_default();
        let Some(device) = device_type(expression) else {
            continue;
        };
        for (message, title, body, icon) in entries(block) {
            if let Some(found) = template(localization, &title, &body, icon) {
                templates
                    .entry(format!("{product}-{device}-{message}"))
                    .or_insert(found);
            }
        }
    }
    templates
}

fn version_key(version: &str) -> Vec<u64> {
    version
        .split(['.', '-'])
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// `<id>@<version>` of the newest version of every plugin the wording may come from.
fn plugins_to_load(index: &Value) -> Vec<String> {
    index
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, plugin)| {
            plugin["type"]
                .as_str()
                .is_some_and(|kind| MESSAGE_PLUGIN_TYPES.contains(&kind))
        })
        .filter_map(|(id, plugin)| {
            let newest = plugin["versions"]
                .as_object()?
                .keys()
                .max_by_key(|version| version_key(version))?;
            Some(format!("{id}@{newest}"))
        })
        .collect()
}

async fn fetch_json(url: &str) -> Result<Value, String> {
    let response = reqwest::get(url).await.map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err(format!("{url}: {}", response.status()));
    }
    response.json().await.map_err(|err| err.to_string())
}

async fn resource_hash(base: &str) -> Result<String, String> {
    let hash = fetch_json(&format!("{base}/resources/hash")).await?;
    hash["hash"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "the resource server sent no hash".to_string())
}

async fn load_templates(base: &str, shc_type: Option<&str>) -> Result<MessageTemplates, String> {
    let mut index_url = format!("{base}/resources/?core={CORE_VERSION}");
    if let Some(shc_type) = shc_type {
        index_url.push_str(&format!("&shcType={shc_type}"));
    }
    let to_load = plugins_to_load(&fetch_json(&index_url).await?);

    let mut templates = MessageTemplates::new();
    for chunk in to_load.chunks(PLUGINS_PER_REQUEST) {
        let query: Vec<String> = chunk.iter().map(|plugin| format!("id={plugin}")).collect();
        let bundle = fetch_json(&format!(
            "{base}/resources/@bundle/custom/?{}",
            query.join("&")
        ))
        .await?;
        for plugin in bundle.as_array().into_iter().flatten() {
            let content = plugin["content"].as_str().unwrap_or_default();
            for (key, found) in templates_of_plugin(content, &plugin["localization"]) {
                // The first plugin that words a message wins, like in the original app.
                templates.entry(key).or_insert(found);
            }
        }
    }
    Ok(templates)
}

/// Where the texts are kept between two starts of the gateway.
#[async_trait]
pub trait PluginTextStore: Send + Sync {
    /// The hash of the plugins the stored texts come from, and the texts.
    async fn load(&self) -> Option<(String, MessageTemplates)>;
    async fn save(&self, hash: &str, templates: &MessageTemplates);
}

#[async_trait]
impl PluginTextStore for PostgresPluginTextsRepository {
    async fn load(&self) -> Option<(String, MessageTemplates)> {
        match PostgresPluginTextsRepository::load(self).await {
            Ok(stored) => {
                let (hash, document) = stored?;
                match serde_json::from_value(document) {
                    Ok(templates) => Some((hash, templates)),
                    Err(err) => {
                        log::warn!("The stored message texts are unreadable: {err}");
                        None
                    }
                }
            }
            Err(err) => {
                log::warn!("{err}");
                None
            }
        }
    }

    async fn save(&self, hash: &str, templates: &MessageTemplates) {
        let result = match serde_json::to_value(templates) {
            Ok(document) => PostgresPluginTextsRepository::save(self, hash, &document).await,
            Err(err) => Err(err.to_string()),
        };
        if let Err(err) = result {
            log::warn!("Could not keep the message texts: {err}");
        }
    }
}

/// The message wording of the controller; read again from the plugins when their hash changed.
pub(crate) async fn get_message_templates(State(state): State<AppState>) -> Response {
    let base = state.resource_base_url.clone();
    let stored = state.plugin_texts.load().await;
    if state.mode == Mode::Standalone {
        // No controller, no plugins; what an earlier one said is still right.
        let templates = stored.map(|(_, templates)| templates).unwrap_or_default();
        return Json(MessageTemplatesResponse { templates }).into_response();
    }
    let hash = match resource_hash(&base).await {
        Ok(hash) => format!("{hash}+{TEXT_FORMAT}"),
        Err(err) => {
            log::warn!("Could not read the plugin hash: {err}");
            return match stored {
                Some((_, templates)) => {
                    Json(MessageTemplatesResponse { templates }).into_response()
                }
                None => (StatusCode::BAD_GATEWAY, "The plugins are not reachable").into_response(),
            };
        }
    };
    if let Some((stored_hash, templates)) = &stored
        && *stored_hash == hash
    {
        return Json(MessageTemplatesResponse {
            templates: templates.clone(),
        })
        .into_response();
    }

    let shc_type = (!state.home.is_classic_controller()).then_some("Avatar");
    match load_templates(&base, shc_type).await {
        Ok(templates) => {
            state.plugin_texts.save(&hash, &templates).await;
            Json(MessageTemplatesResponse { templates }).into_response()
        }
        Err(err) => {
            log::error!("Could not load the plugins: {err}");
            match stored {
                Some((_, templates)) => {
                    Json(MessageTemplatesResponse { templates }).into_response()
                }
                None => {
                    (StatusCode::BAD_GATEWAY, "The plugins could not be loaded").into_response()
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const PLUGIN: &str = r#"var o=1;a.default={productType:o.sharedDependencies.sharedDeviceOperations().getProductType("Lamps.RWE"),productVersion:"1.0"};
        var d={DeviceUid:c.default.productType+".SIR."+c.default.productVersion,Image:"x.png",CustomMessages:{DeviceUnreachable:{Title:"SirUnreachableTitleTag",Body:"SirUnreachableBodyTag",Actions:[],Icon:"warn"}},JsPages:{}};
        var u={Messages:{DeviceLowBattery:{Title:"LowTitleTag",Body:"LowBodyTag",Actions:[{Name:"A",OnAction:f}],Icon:"battery"},Silent:{Title:"NoTextTitleTag",Body:"NoTextBodyTag",Actions:[]}},ProductType:r.productType};"#;

    fn localization() -> Value {
        json!({
            "de": {"LowTitleTag": "Batterie schwach", "LowBodyTag": "{DeviceName} braucht Batterien",
                   "SirUnreachableTitleTag": "Sirene weg", "SirUnreachableBodyTag": "Sirene nicht erreichbar"},
            "en": {"LowTitleTag": "Battery low", "LowBodyTag": "{DeviceName} needs batteries"}
        })
    }

    #[test]
    fn a_message_is_worded_in_every_language_the_plugin_translates_it() {
        let templates = templates_of_plugin(PLUGIN, &localization());
        let low = &templates["Lamps.RWE-DeviceLowBattery"];
        assert_eq!(low.title["de"], "Batterie schwach");
        assert_eq!(low.body["en"], "{DeviceName} needs batteries");
        assert_eq!(low.icon.as_deref(), Some("battery"));
    }

    #[test]
    fn a_message_a_device_type_words_on_its_own_is_keyed_with_that_type() {
        let templates = templates_of_plugin(PLUGIN, &localization());
        assert_eq!(
            templates["Lamps.RWE-SIR-DeviceUnreachable"].body["de"],
            "Sirene nicht erreichbar"
        );
        assert!(!templates.contains_key("Lamps.RWE-DeviceUnreachable"));
    }

    #[test]
    fn a_message_without_any_translated_text_is_left_out() {
        assert!(!templates_of_plugin(PLUGIN, &localization()).contains_key("Lamps.RWE-Silent"));
    }

    #[test]
    fn a_plugin_is_named_by_the_tag_it_gives_as_app_name() {
        let content = r#"var a={productType:o.getProductType("Lamps.RWE")};var d={AppName:"DriverTag",Image:"x.png"};"#;
        let localization = json!({"de": {"DriverTag": "Lampen"}, "en": {"DriverTag": "Lamps"}});
        let templates = templates_of_plugin(content, &localization);
        let name = &templates["Lamps.RWE-AppName"];
        assert_eq!(name.title["de"], "Lampen");
        assert_eq!(name.title["en"], "Lamps");
        assert!(name.body.is_empty());
    }

    #[test]
    fn a_plugin_whose_name_tag_is_not_translated_is_not_named() {
        let content =
            r#"var a={productType:o.getProductType("Lamps.RWE")};var d={AppName:"DriverTag"};"#;
        assert!(templates_of_plugin(content, &json!({"de": {}})).is_empty());
    }

    #[test]
    fn a_plugin_without_a_product_type_words_nothing() {
        let code = r#"var u={Messages:{X:{Title:"A",Body:"B",Actions:[]}}};"#;
        assert!(templates_of_plugin(code, &json!({"de": {"A": "a", "B": "b"}})).is_empty());
    }

    #[test]
    fn the_product_type_is_read_from_a_literal_a_constant_or_a_helper_call() {
        assert_eq!(
            product_type(r#"{ProductType:"Hue.Philips",x:1}"#).as_deref(),
            Some("Hue.Philips")
        );
        assert_eq!(
            product_type(r#"a.productType="core.RWE",a.x=1"#).as_deref(),
            Some("core.RWE")
        );
        assert_eq!(
            product_type(r#"productType:n.s().getProductType("VRCC.RWE")"#).as_deref(),
            Some("VRCC.RWE")
        );
    }

    #[test]
    fn the_device_type_is_the_name_between_the_product_type_and_the_version() {
        assert_eq!(
            device_type(r#"DeviceUid:T.productType+".SHCA."+e"#).as_deref(),
            Some("SHCA")
        );
        assert_eq!(
            device_type(r#"DeviceUid:"core.RWE.SHC."+e"#).as_deref(),
            Some("SHC")
        );
    }

    #[test]
    fn only_the_newest_version_of_a_message_plugin_is_loaded() {
        let index = json!({
            "Hue.Philips": {"type": "device", "versions": {"2.0.9": {}, "2.0.55": {}}},
            "Category.Doors": {"type": "category", "versions": {"2.0.6": {}}}
        });
        assert_eq!(
            plugins_to_load(&index),
            vec!["Hue.Philips@2.0.55".to_string()]
        );
    }
}
