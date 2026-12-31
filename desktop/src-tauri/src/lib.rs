//! LIVISI Unofficial for the desktop: the web UI of your gateway in a native window,
//! with a tray icon, autostart and a hint when a newer release is out.

mod gateway;
mod settings;
mod texts;
mod update;

use gateway::Problem;
use settings::{Settings, SettingsFile};
use std::path::{Path, PathBuf};
use tauri::menu::{CheckMenuItem, CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::{DownloadEvent, NewWindowResponse};
use tauri::{
    AppHandle, Manager, State, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_opener::OpenerExt;

const NAME: &str = "LIVISI Unofficial";
const MAIN_WINDOW: &str = "main";
/// Passed by the autostart entry: start in the tray instead of opening the window.
const MINIMIZED_FLAG: &str = "--minimized";

/// The bundled setup page; Windows serves app pages from http://tauri.localhost.
fn setup_page() -> Url {
    let origin = if cfg!(windows) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    };
    Url::parse(&format!("{origin}/index.html")).expect("valid setup page URL")
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN_WINDOW)
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = main_window(app) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Connects to a gateway: checks that one answers there, remembers it and
/// opens its web UI.
#[tauri::command]
async fn connect(
    app: AppHandle,
    settings: State<'_, SettingsFile>,
    url: String,
) -> Result<(), Problem> {
    let gateway = gateway::normalize_gateway_url(&url)?;
    gateway::check_gateway(&gateway).await?;
    settings
        .save(&Settings {
            gateway_url: Some(gateway.to_string()),
        })
        .map_err(|_| Problem::NotSaved)?;

    if let Some(window) = main_window(&app) {
        window
            .navigate(gateway::ui_url(&gateway))
            .map_err(|_| Problem::Unreachable)?;
    }
    Ok(())
}

/// The gateway the app is connected to, for prefilling the setup page.
#[tauri::command]
fn current_gateway(settings: State<'_, SettingsFile>) -> Option<String> {
    settings.load().gateway_url
}

/// Links that want a new tab go to the browser, for the app has only one window, and mail
/// addresses to the mail program.
fn open_outside(app: &AppHandle, url: &Url) {
    if matches!(url.scheme(), "http" | "https" | "mailto") {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

/// Where the system keeps downloads; Linux does not always say.
fn downloads_folder(app: &AppHandle) -> tauri::Result<PathBuf> {
    app.path().download_dir().or_else(|_| app.path().home_dir())
}

/// The path itself, or with a number when the file is already there: `keys (1).csv`.
fn free_path(wanted: &Path) -> PathBuf {
    let stem = wanted.file_stem().unwrap_or_default().to_string_lossy();
    let extension = wanted
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    std::iter::once(wanted.to_path_buf())
        .chain((1..).map(|number| wanted.with_file_name(format!("{stem} ({number}){extension}"))))
        .find(|path| !path.exists())
        .expect("there is always a next number")
}

fn create_main_window(app: &AppHandle, start_minimized: bool) -> tauri::Result<WebviewWindow> {
    let saved = app.state::<SettingsFile>().load().gateway_url;
    let start = saved
        .and_then(|url| gateway::normalize_gateway_url(&url).ok())
        .map(|gateway| WebviewUrl::External(gateway::ui_url(&gateway)))
        .unwrap_or_else(|| WebviewUrl::App("index.html".into()));

    let (links, mails) = (app.clone(), app.clone());
    let window = WebviewWindowBuilder::new(app, MAIN_WINDOW, start)
        .title(NAME)
        .inner_size(1280.0, 820.0)
        .min_inner_size(420.0, 560.0)
        .visible(!start_minimized)
        .on_new_window(move |url, _features| {
            open_outside(&links, &url);
            NewWindowResponse::Deny
        })
        .on_navigation(move |url| {
            let mail = url.scheme() == "mailto";
            if mail {
                open_outside(&mails, url);
            }
            !mail
        })
        // Exports like the device keys: without a handler nothing is saved on every system.
        .on_download(|webview, event| {
            if let DownloadEvent::Requested { destination, .. } = event
                && let (Ok(folder), Some(name)) = (
                    downloads_folder(webview.app_handle()),
                    destination.file_name(),
                )
            {
                *destination = free_path(&folder.join(name));
            }
            true
        })
        .build()?;

    // Closing keeps the app in the tray; "Quit" ends it.
    let handle = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            let _ = handle.hide();
        }
    });
    Ok(window)
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let texts = texts::texts();
    let autostart_enabled = app.autolaunch().is_enabled().unwrap_or(false);
    let open = MenuItemBuilder::with_id("open", texts.open).build(app)?;
    let change_gateway =
        MenuItemBuilder::with_id("change-gateway", texts.change_gateway).build(app)?;
    let autostart: CheckMenuItem<_> = CheckMenuItemBuilder::with_id("autostart", texts.autostart)
        .checked(autostart_enabled)
        .build(app)?;
    let quit = MenuItemBuilder::with_id("quit", texts.quit).build(app)?;
    let menu = MenuBuilder::new(app)
        .item(&open)
        .item(&change_gateway)
        .separator()
        .item(&autostart)
        .separator()
        .item(&quit)
        .build()?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip(NAME)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => show_main_window(app),
            "change-gateway" => {
                if let Some(window) = main_window(app) {
                    let _ = window.navigate(setup_page());
                }
                show_main_window(app);
            }
            "autostart" => {
                let launcher = app.autolaunch();
                let enable = !launcher.is_enabled().unwrap_or(false);
                let _ = if enable {
                    launcher.enable()
                } else {
                    launcher.disable()
                };
                let _ = autostart.set_checked(launcher.is_enabled().unwrap_or(enable));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Offers the download page once at startup when GitHub has a newer release.
fn offer_update(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(latest) = update::check_for_update(env!("CARGO_PKG_VERSION")).await else {
            return;
        };
        let texts = texts::texts();
        let opener = app.clone();
        app.dialog()
            .message(
                texts
                    .update_message
                    .replace("{latest}", &latest.to_string())
                    .replace("{current}", env!("CARGO_PKG_VERSION")),
            )
            .title(texts.update_title)
            .buttons(MessageDialogButtons::OkCancelCustom(
                texts.download.into(),
                texts.later.into(),
            ))
            .show(move |download| {
                if download {
                    let _ = opener
                        .opener()
                        .open_url(update::RELEASES_PAGE, None::<&str>);
                }
            });
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // First: a second start only brings the running app to the front.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app)
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_FLAG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            // Its script would catch the clicks on links, but the gateway's pages may not call the
            // app; the window's own handlers see to them.
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![connect, current_gateway])
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            app.manage(SettingsFile::new(config_dir.join("settings.json")));

            let start_minimized = std::env::args().any(|arg| arg == MINIMIZED_FLAG);
            create_main_window(app.handle(), start_minimized)?;
            create_tray(app.handle())?;
            offer_update(app.handle());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running the desktop app");
}

#[cfg(test)]
mod tests {
    use super::free_path;

    #[test]
    fn a_download_never_replaces_a_file() {
        let folder = std::env::temp_dir().join(format!("livisi-downloads-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let wanted = folder.join("device-keys.csv");
        assert_eq!(free_path(&wanted), wanted);
        std::fs::write(&wanted, "").unwrap();
        assert_eq!(free_path(&wanted), folder.join("device-keys (1).csv"));
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
