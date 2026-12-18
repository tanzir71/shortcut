mod found;
mod icons;
mod keys;
mod mouse;
mod placement;
mod send;
mod settings;
mod startup;
mod store;
mod surface;
mod target;

type Shared = std::sync::Arc<std::sync::Mutex<store::Store>>;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn run() {
    if std::env::args().any(|v| v == "--selftest") {
        std::process::exit(if send::selftest() { 0 } else { 1 })
    }
    let state = Shared::new(store::Store::load().into());
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            settings::show(app, serde_json::json!({}))
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(state.clone())
        .manage(settings::Route::default())
        .invoke_handler(tauri::generate_handler![
            settings::snapshot,
            settings::navigation,
            settings::installed,
            settings::configure,
            settings::files,
            settings::add_options,
            mouse::mouse_page,
            settings::startup,
            settings::done,
            settings::change_app
        ])
        .on_window_event(|w, event| {
            if w.label() == "settings"
                && matches!(
                    event,
                    tauri::WindowEvent::Destroyed | tauri::WindowEvent::Focused(false)
                )
            {
                mouse::watch(false)
            }
        })
        .setup(move |app| {
            let first = !state.lock().unwrap().settings.onboarded;
            startup::repair();
            surface::start(app.handle().clone(), state);
            if std::env::args().any(|a| a == "--settings") {
                settings::show(app.handle(), serde_json::json!({}));
            } else if first && !std::env::args().any(|a| a == "--autostart") {
                settings::show(app.handle(), serde_json::json!({"page":"first"}));
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Shortcut could not start")
        .run(|_, event| {
            if let tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } = event
            {
                api.prevent_exit()
            }
        });
}
