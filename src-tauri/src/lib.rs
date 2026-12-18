pub mod commands;
pub mod credentials;
pub mod pms;
pub mod settings;
pub mod state;
pub mod sun;

use tauri::Manager;

pub fn run() {
	tauri::Builder::default()
		// 单实例必须最先注册：第二次启动只会唤起已有窗口，不会出现两个价牌
		.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
			if let Some(window) = app.get_webview_window("main") {
				let _ = window.unminimize();
				let _ = window.show();
				let _ = window.set_focus();
			}
		}))
		.plugin(tauri_plugin_store::Builder::new().build())
		.plugin(tauri_plugin_autostart::init(
			tauri_plugin_autostart::MacosLauncher::LaunchAgent,
			None,
		))
		.manage(state::AppState::default())
		.manage(pms::PmsService::new())
		.invoke_handler(tauri::generate_handler![
			commands::window::get_monitors,
			commands::window::get_window_state,
			commands::window::set_fullscreen,
			commands::window::set_always_on_top,
			commands::window::move_to_monitor,
			commands::window::get_settings,
			commands::window::save_settings,
			commands::window::quit_app,
			commands::get_sun_times,
			commands::pms::pms_credential_status,
			commands::pms::pms_save_credentials,
			commands::pms::pms_clear_credentials,
			commands::pms::pms_test_connection,
			commands::pms::pms_fetch_board,
		])
		.setup(|app| {
			let handle = app.handle().clone();
			let settings = settings::load_settings(&handle);
			commands::window::startup(&handle, settings);
			commands::window::spawn_monitor_watchdog(handle.clone());
			Ok(())
		})
		.run(tauri::generate_context!())
		.expect("error while running Kamra price board");
}
