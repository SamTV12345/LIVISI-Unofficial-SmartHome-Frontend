//! The Livisi API reference (`spec/*.yaml`, a copy of `api_reference/` at the
//! repository root) as JSON schemas and examples.

use std::collections::HashMap;
use std::sync::OnceLock;

use jsonschema::Validator;
use serde_json::{Map, Value, json};

const FILES: [(&str, &str); 8] = [
    ("action", include_str!("../spec/action.yaml")),
    ("capability", include_str!("../spec/capability.yaml")),
    ("device", include_str!("../spec/device.yaml")),
    ("interaction", include_str!("../spec/interaction.yaml")),
    ("location", include_str!("../spec/location.yaml")),
    ("message", include_str!("../spec/message.yaml")),
    ("product", include_str!("../spec/product.yaml")),
    ("status", include_str!("../spec/status.yaml")),
];

struct Document {
    root: Value,
}

fn documents() -> &'static HashMap<&'static str, Document> {
    static DOCUMENTS: OnceLock<HashMap<&'static str, Document>> = OnceLock::new();
    DOCUMENTS.get_or_init(|| {
        FILES
            .iter()
            .map(|(name, source)| {
                // The reference was copied through a tool that left stray control characters.
                let clean: String = source
                    .chars()
                    .filter(|c| matches!(c, '\n' | '\t') || !c.is_control())
                    .collect();
                let mut root: Value = serde_yaml::from_str(&clean)
                    .unwrap_or_else(|err| panic!("spec/{name}.yaml is not valid YAML: {err}"));
                // The reference wants text only, but the original app sends the days and the shift
                // of a time trigger as numbers.
                if let Some(properties) =
                    root.pointer_mut("/components/schemas/customTrigger/properties/properties")
                {
                    properties["additionalProperties"] = json!(true);
                }
                // "class" is read-only, so no request needs it, and the recorded controller sends none.
                if let Some(Value::Array(required)) =
                    root.pointer_mut("/components/schemas/capability/required")
                {
                    required.retain(|field| field != "class");
                }
                (*name, Document { root })
            })
            .collect()
    })
}

fn lookup<'a>(root: &'a Value, pointer: &str) -> Option<&'a Value> {
    root.pointer(pointer.trim_start_matches('#'))
}

/// Inlines the local `$ref`s of `node` and turns OpenAPI's `nullable` into a
/// JSON schema type union, so the result validates on its own.
fn inline(root: &Value, node: &Value, depth: usize) -> Value {
    assert!(depth < 32, "the spec references itself too deeply");
    match node {
        Value::Object(map) => {
            if let Some(Value::String(pointer)) = map.get("$ref") {
                // The reference points into files (Link, Constant, Function, Action)
                // that are not part of it; those parts are not checked.
                if !pointer.starts_with('#') {
                    return json!({});
                }
                let target =
                    lookup(root, pointer).unwrap_or_else(|| panic!("the spec has no {pointer}"));
                return inline(root, target, depth + 1);
            }
            let mut out = Map::new();
            for (key, value) in map {
                // `readOnly` fields are not part of a request; `example` is documentation.
                if matches!(key.as_str(), "readOnly" | "example" | "description") {
                    continue;
                }
                let key = if key == "oneOf" {
                    "anyOf"
                } else {
                    key.as_str()
                };
                out.insert(key.to_string(), inline(root, value, depth + 1));
            }
            if out.remove("nullable") == Some(Value::Bool(true))
                && let Some(Value::String(kind)) = out.get("type").cloned()
            {
                out.insert("type".to_string(), json!([kind, "null"]));
            }
            // OpenAPI 3.0 spells exclusive bounds differently; the reference does not use them.
            Value::Object(out)
        }
        Value::Array(items) => {
            Value::Array(items.iter().map(|v| inline(root, v, depth + 1)).collect())
        }
        other => other.clone(),
    }
}

fn schema_value(file: &str, name: &str) -> Value {
    let document = documents()
        .get(file)
        .unwrap_or_else(|| panic!("no spec file {file}"));
    let schema = lookup(&document.root, &format!("/components/schemas/{name}"))
        .unwrap_or_else(|| panic!("spec/{file}.yaml has no schema {name}"));
    inline(&document.root, schema, 0)
}

/// The JSON schema of `components.schemas.<name>` of `spec/<file>.yaml`.
pub fn schema(file: &str, name: &str) -> Validator {
    jsonschema::validator_for(&schema_value(file, name))
        .unwrap_or_else(|err| panic!("schema {file}/{name} is not usable: {err}"))
}

/// `components.examples.<name>.value` of `spec/<file>.yaml`.
pub fn example(file: &str, name: &str) -> Value {
    let document = documents()
        .get(file)
        .unwrap_or_else(|| panic!("no spec file {file}"));
    lookup(
        &document.root,
        &format!("/components/examples/{name}/value"),
    )
    .cloned()
    .unwrap_or_else(|| panic!("spec/{file}.yaml has no example {name}"))
}

/// The errors of `value` against `validator`, empty when it conforms.
pub fn errors(validator: &Validator, value: &Value) -> Vec<String> {
    validator
        .iter_errors(value)
        .map(|err| format!("{} at {}", err, err.instance_path()))
        .collect()
}
