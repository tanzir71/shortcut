mod icons;
mod keys;
mod placement;
mod send;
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
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_dialog::init())
        .manage(state.clone())
        .setup(move |app| {
            surface::start(app.handle().clone(), state);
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
