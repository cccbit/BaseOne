pub mod adapters;
pub mod commands;
pub mod core;
pub mod models;
pub mod platform;
pub mod utils;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent, WindowEvent};

use crate::core::builder::BuildManager;
use crate::core::database::Database;
use crate::core::runtime::RuntimeManager;

pub struct AppState {
    pub db: Database,
    pub runtime: RuntimeManager,
    pub builder: BuildManager,
}

fn show_and_focus_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("无法获取应用数据目录: {}", e))?;

            let db = Database::open(&app_data_dir)?;
            let _ = db.mark_stale_sessions_on_boot();
            let _ = db.mark_stale_builds_on_boot();

            let runtime = RuntimeManager::new(db.clone());
            let builder = BuildManager::new(db.clone());

            app.manage(AppState {
                db,
                runtime,
                builder,
            });

            // 构建原生系统托盘图标与右键菜单（支持后台稳定运行）
            let show_item = MenuItem::with_id(app, "show", "显示主窗口 / Show BaseOne", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "完全退出 / Quit BaseOne", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::with_id("baseone-tray")
                .tooltip("BaseOne")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show_and_focus_main_window(app),
                    "quit" => {
                        if let Some(state) = app.try_state::<AppState>() {
                            state.runtime.stop_all_sync();
                            state.builder.stop_all_sync();
                        }
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    }
                    | TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        show_and_focus_main_window(tray.app_handle());
                    }
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            tray_builder.build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let minimize_to_tray = window
                    .app_handle()
                    .try_state::<AppState>()
                    .and_then(|state| state.db.get_settings().ok())
                    .map(|s| s.close_behavior == "minimize_to_tray")
                    .unwrap_or(true);

                if minimize_to_tray {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            // Projects
            commands::project::list_projects,
            commands::project::get_project,
            commands::project::detect_project_directory,
            commands::project::scan_projects_in_directory,
            commands::project::create_project,
            commands::project::update_project,
            commands::project::delete_project,
            commands::project::toggle_project_favorite,
            commands::project::relocate_project,
            commands::project::open_project_directory,
            commands::project::open_project_in_editor,
            commands::project::open_local_url,
            commands::project::open_directory_path,
            // Environments
            commands::environment::get_environments,
            commands::environment::refresh_all_environments,
            commands::environment::check_all_projects_compatibility,
            // Runtime
            commands::runtime::preflight_start_project,
            commands::runtime::start_project_session,
            commands::runtime::stop_project_session,
            commands::runtime::restart_project_session,
            commands::runtime::list_runtime_sessions,
            commands::runtime::get_runtime_logs,
            commands::runtime::clear_runtime_logs,
            commands::runtime::export_runtime_logs,
            commands::runtime::inspect_port_usage,
            commands::runtime::get_runtime_metrics,
            commands::runtime::clear_runtime_history,
            commands::runtime::delete_runtime_session,
            // Build
            commands::build::start_project_build,
            commands::build::cancel_project_build,
            commands::build::list_build_history,
            commands::build::get_build_logs,
            commands::build::export_build_logs,
            commands::build::inspect_project_build_output,
            // Settings & Dashboard
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::detect_installed_editors,
            commands::settings::get_database_info,
            commands::settings::backup_database,
            commands::settings::restore_database,
            commands::settings::get_dashboard_summary,
        ])
        .build(tauri::generate_context!())
        .expect("构建 BaseOne Tauri 应用失败");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                state.runtime.stop_all_sync();
                state.builder.stop_all_sync();
            }
        }
    });
}
