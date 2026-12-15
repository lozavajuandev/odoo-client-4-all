mod bridge;
mod commands;
mod downloads;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(feature = "selftest")]
mod selftest;
mod shell;
mod store;

use tauri::{Manager, RunEvent};

pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        // By default it catches clicks on new-window links in every page and sends
        // them to a command that pages may not call, so the link does nothing.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::ui_state,
            commands::ui_add_instance,
            commands::ui_remove_instance,
            commands::ui_open_tab,
            commands::ui_activate_tab,
            commands::ui_close_tab,
            commands::ui_move_tab,
            commands::ui_show,
            commands::ui_show_download,
            commands::ui_set_preferences,
            commands::ui_reveal_tabs,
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
        .on_menu_event(|app, event| macos::on_menu(app, event.id().0.clone()));

    builder
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|app, event| {
            if matches!(event, RunEvent::Exit) {
                app.state::<shell::Shell>().save_session();
            }
        });
}
