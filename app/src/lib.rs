mod bridge;
mod commands;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(feature = "selftest")]
mod selftest;
mod shell;
mod store;

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::ui_state,
            commands::ui_add_instance,
            commands::ui_remove_instance,
            commands::ui_open_tab,
            commands::ui_activate_tab,
            commands::ui_close_tab,
            commands::ui_show_home,
            bridge::bridge_notify,
            bridge::bridge_open,
            bridge::bridge_print,
        ])
        .setup(|app| {
            shell::start(app.handle())?;
            #[cfg(feature = "selftest")]
            selftest::start(app.handle().clone());
            Ok(())
        });
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(macos::menu)
        .on_menu_event(|app, event| macos::on_menu(app, event.id().as_ref()));

    builder
        .run(tauri::generate_context!())
        .expect("the app could not start");
}
