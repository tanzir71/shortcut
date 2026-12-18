use crate::{
    found,
    store::{self, App, Settings},
    Shared,
};
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

pub fn show(handle: &AppHandle, route: Value) {
    let app = handle.clone();
    tauri::async_runtime::spawn_blocking(move || {
        static MAKING: Mutex<()> = Mutex::new(());
        let _lock = MAKING.lock().unwrap();
        let first = route["page"] == "first";
        let label = if first { "first-run" } else { "settings" };
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.emit("navigate", route);
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        let url = if first {
            "index.html#first"
        } else {
            "index.html"
        };
        let mut builder = WebviewWindowBuilder::new(&app, label, WebviewUrl::App(url.into()))
            .title("Shortcut")
            .visible(false)
            .focused(false)
            .center();
        builder = if first {
            builder.inner_size(560., 406.).resizable(false)
        } else {
            builder.inner_size(880., 600.).min_inner_size(760., 520.)
        };
        app.state::<Route>()
            .0
            .lock()
            .unwrap()
            .insert(label.into(), route);
        match builder.build() {
            Ok(w) => {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(8));
                    if !w.is_visible().unwrap_or(true) {
                        let _ = w.show();
                    }
                });
            }
            Err(e) => eprintln!("Could not open Shortcut: {e}"),
        }
    });
}
#[derive(Default)]
pub struct Route(Mutex<std::collections::HashMap<String, Value>>);
#[tauri::command]
pub fn navigation(window: tauri::WebviewWindow, state: tauri::State<Route>) -> Value {
    state
        .0
        .lock()
        .unwrap()
        .remove(window.label())
        .unwrap_or_default()
}
pub fn changed(app: &AppHandle) {
    crate::surface::reload();
    let _ = app.emit("changed", ());
}
#[tauri::command]
pub fn snapshot(state: tauri::State<Shared>) -> Value {
    let s = state.lock().unwrap();
    json!({"startup":crate::startup::enabled(),"apps":s.apps,"settings":s.settings,"defaults":store::seed().iter().map(|a|&a.id).collect::<Vec<_>>()})
}
#[tauri::command]
pub async fn installed(handle: AppHandle) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let apps = handle.state::<Shared>().lock().unwrap().apps.clone();
        let found = found::discover();
        let mut icons = serde_json::Map::new();
        for app in apps {
            if let Some(path) = app.exe.iter().find_map(|e| found.get(&e.to_lowercase())) {
                icons.insert(app.id, json!(found::icon(path)));
            }
        }
        Value::Object(icons)
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn change_app(
    handle: AppHandle,
    state: tauri::State<Shared>,
    profile: App,
    reset: bool,
) -> Result<(), String> {
    state.lock().unwrap().update(&profile, reset)?;
    changed(&handle);
    Ok(())
}
#[tauri::command]
pub async fn configure(settings: Settings) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || crate::surface::configure(settings))
        .await
        .map_err(|e| e.to_string())?
}
#[tauri::command]
pub fn startup(handle: AppHandle, on: bool) -> Result<(), String> {
    crate::startup::set(on)?;
    changed(&handle);
    Ok(())
}
#[tauri::command]
pub fn done(
    handle: AppHandle,
    state: tauri::State<Shared>,
    position: String,
    on: bool,
) -> Result<(), String> {
    let mut data = state.lock().unwrap();
    let mut s = data.settings.clone();
    s.position = position;
    s.onboarded = true;
    if !s.valid() {
        return Err("Check the position".into());
    }
    crate::startup::set(on)?;
    data.configure(s)?;
    drop(data);
    changed(&handle);
    Ok(())
}
#[tauri::command]
pub async fn add_options(handle: AppHandle) -> Result<Vec<App>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let apps = handle.state::<Shared>().lock().unwrap().apps.clone();
        found::visible(&apps)
    })
    .await
    .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn files(handle: AppHandle, action: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || file_action(&handle, &action))
        .await
        .map_err(|e| e.to_string())?
}

fn file_action(handle: &AppHandle, action: &str) -> Result<Value, String> {
    use tauri_plugin_dialog::MessageDialogButtons;
    let data = handle.state::<Shared>();
    let dialog = handle.dialog();
    let json_picker = || dialog.file().add_filter("JSON", &["json"]);
    match action {
        "pick" | "open" => {
            let mut picker = dialog.file();
            if action == "pick" {
                picker = picker.add_filter("Application", &["exe"]);
            }
            if let Some(file) = picker.blocking_pick_file() {
                let path = file.to_string();
                return Ok(if action == "pick" {
                    json!(found::custom(&path))
                } else {
                    json!(path)
                });
            }
        }
        "folder" => {
            if let Some(p) = dialog.file().blocking_pick_folder() {
                return Ok(json!(p.to_string()));
            }
        }
        "data" => {
            if !crate::send::open(&store::dir().to_string_lossy()) {
                return Err("Could not open the folder".into());
            }
        }
        "export" => {
            if let Some(p) = json_picker()
                .set_file_name("shortcuts.json")
                .blocking_save_file()
            {
                data.lock()
                    .unwrap()
                    .export(&p.into_path().map_err(|e| e.to_string())?)?;
            }
        }
        "import" => {
            if let Some(p) = json_picker().blocking_pick_file() {
                let path = p.into_path().map_err(|e| e.to_string())?;
                let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
                let file = store::User::parse(&bytes).ok_or("Invalid shortcuts file")?;
                let n = file.opens();
                let message = format!(
                    "This file contains {n} shortcuts that open files, folders or links. Import only if you trust the source."
                );
                if n == 0
                    || dialog
                        .message(message)
                        .title("Import shortcuts")
                        .buttons(MessageDialogButtons::OkCancel)
                        .blocking_show()
                {
                    data.lock().unwrap().replace(file)?;
                    changed(handle);
                }
            }
        }
        _ => return Err("Unknown action".to_owned()),
    }
    Ok(Value::Null)
}
