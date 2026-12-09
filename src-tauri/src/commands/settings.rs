use std::collections::HashSet;
use std::path::PathBuf;
use tauri::State;

use crate::core::environment::{check_project_compatibility, get_or_detect_environments};
use crate::models::{AppSettings, DashboardSummary, DatabaseInfo, DetectedEditor};
use crate::platform;
use crate::AppState;

struct EditorSpec {
    id: &'static str,
    name: &'static str,
    commands: &'static [&'static str],
    #[cfg(target_os = "windows")]
    win_rel_paths: &'static [&'static str],
    #[cfg(target_os = "macos")]
    mac_apps: &'static [&'static str],
}

const EDITOR_SPECS: &[EditorSpec] = &[
    EditorSpec {
        id: "vscode",
        name: "VS Code",
        commands: &["code"],
        #[cfg(target_os = "windows")]
        win_rel_paths: &[
            "Programs\\Microsoft VS Code\\bin\\code.cmd",
            "Programs\\Microsoft VS Code\\Code.exe",
        ],
        #[cfg(target_os = "macos")]
        mac_apps: &["/Applications/Visual Studio Code.app"],
    },
    EditorSpec {
        id: "trae",
        name: "Trae",
        commands: &["trae"],
        #[cfg(target_os = "windows")]
        win_rel_paths: &[
            "Programs\\Trae\\bin\\trae.cmd",
            "Programs\\Trae\\Trae.exe",
            "Programs\\Trae CN\\bin\\trae.cmd",
            "Programs\\Trae CN\\Trae CN.exe",
        ],
        #[cfg(target_os = "macos")]
        mac_apps: &["/Applications/Trae.app"],
    },
    EditorSpec {
        id: "cursor",
        name: "Cursor",
        commands: &["cursor"],
        #[cfg(target_os = "windows")]
        win_rel_paths: &[
            "Programs\\cursor\\resources\\app\\bin\\cursor.cmd",
            "Programs\\cursor\\Cursor.exe",
        ],
        #[cfg(target_os = "macos")]
        mac_apps: &["/Applications/Cursor.app"],
    },
    EditorSpec {
        id: "windsurf",
        name: "Windsurf",
        commands: &["windsurf"],
        #[cfg(target_os = "windows")]
        win_rel_paths: &[
            "Programs\\Windsurf\\bin\\windsurf.cmd",
            "Programs\\Windsurf\\Windsurf.exe",
        ],
        #[cfg(target_os = "macos")]
        mac_apps: &["/Applications/Windsurf.app"],
    },
    EditorSpec {
        id: "zed",
        name: "Zed",
        commands: &["zed"],
        #[cfg(target_os = "windows")]
        win_rel_paths: &["Programs\\Zed\\Zed.exe"],
        #[cfg(target_os = "macos")]
        mac_apps: &["/Applications/Zed.app"],
    },
    EditorSpec {
        id: "webstorm",
        name: "WebStorm",
        commands: &["webstorm", "webstorm64"],
        #[cfg(target_os = "windows")]
        win_rel_paths: &[],
        #[cfg(target_os = "macos")]
        mac_apps: &["/Applications/WebStorm.app"],
    },
    EditorSpec {
        id: "sublime",
        name: "Sublime Text",
        commands: &["subl"],
        #[cfg(target_os = "windows")]
        win_rel_paths: &[],
        #[cfg(target_os = "macos")]
        mac_apps: &["/Applications/Sublime Text.app"],
    },
    EditorSpec {
        id: "antigravity",
        name: "Antigravity",
        commands: &["antigravity", "agy"],
        #[cfg(target_os = "windows")]
        win_rel_paths: &[
            "Programs\\Antigravity\\bin\\antigravity.cmd",
            "Programs\\Antigravity\\Antigravity.exe",
        ],
        #[cfg(target_os = "macos")]
        mac_apps: &["/Applications/Antigravity.app"],
    },
];

fn probe_single_editor(spec: &EditorSpec) -> DetectedEditor {
    for cmd in spec.commands {
        let found = platform::find_executables(cmd);
        if let Some(first) = found.into_iter().next() {
            return DetectedEditor {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                command: (*cmd).to_string(),
                installed: true,
                executable_path: Some(first),
            };
        }
    }

    #[cfg(target_os = "windows")]
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let base = PathBuf::from(local_app_data);
        for rel in spec.win_rel_paths {
            let full = base.join(rel);
            if full.exists() {
                let path_str = full.to_string_lossy().to_string();
                return DetectedEditor {
                    id: spec.id.to_string(),
                    name: spec.name.to_string(),
                    command: path_str.clone(),
                    installed: true,
                    executable_path: Some(path_str),
                };
            }
        }
    }

    #[cfg(target_os = "macos")]
    for app_path in spec.mac_apps {
        if PathBuf::from(app_path).exists() {
            return DetectedEditor {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                command: spec.name.to_string(),
                installed: true,
                executable_path: Some((*app_path).to_string()),
            };
        }
    }

    DetectedEditor {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        command: spec.commands[0].to_string(),
        installed: false,
        executable_path: None,
    }
}

#[tauri::command]
pub async fn detect_installed_editors() -> Result<Vec<DetectedEditor>, String> {
    tokio::task::spawn_blocking(|| {
        let mut list: Vec<DetectedEditor> = EDITOR_SPECS.iter().map(probe_single_editor).collect();
        // 已安装的排在前面，方便用户一眼看到并一键选中
        list.sort_by_key(|e| !e.installed);
        list
    })
    .await
    .map_err(|e| format!("检测已安装编辑器失败: {}", e))
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings()
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> Result<AppSettings, String> {
    state.db.save_settings(&settings)
}

#[tauri::command]
pub fn get_database_info(state: State<'_, AppState>) -> Result<DatabaseInfo, String> {
    state.db.get_database_info()
}

#[tauri::command]
pub fn backup_database(state: State<'_, AppState>, target_path: String) -> Result<String, String> {
    state.db.backup_to(&PathBuf::from(target_path.trim()))
}

#[tauri::command]
pub fn restore_database(state: State<'_, AppState>, backup_path: String) -> Result<(), String> {
    state.db.restore_from(&PathBuf::from(backup_path.trim()))
}

#[tauri::command]
pub async fn get_dashboard_summary(state: State<'_, AppState>) -> Result<DashboardSummary, String> {
    let db = state.db.clone();
    let runtime = state.runtime.clone();
    let builder = state.builder.clone();

    tokio::task::spawn_blocking(move || {
        let projects = db.list_projects()?;
        let active_sessions = runtime.list_active_sessions();
        let running_project_ids: HashSet<&str> = active_sessions
            .iter()
            .map(|s| s.project_id.as_str())
            .collect();

        let total_projects = projects.len();
        let running_projects = running_project_ids.len();
        let stopped_projects = total_projects.saturating_sub(running_projects);

        let envs = get_or_detect_environments(&db).unwrap_or_default();
        let missing_phase1 = envs
            .iter()
            .filter(|e| e.phase == 1 && (!e.installed || !e.healthy))
            .count();
        let incompatible_projects = projects
            .iter()
            .filter(|p| {
                let compat = check_project_compatibility(p, &envs);
                compat.overall_status == "missing" || compat.overall_status == "incompatible"
            })
            .count();

        let recent_projects = projects.into_iter().take(6).collect();
        let recent_builds = builder.list_builds(None, 6)?;

        Ok(DashboardSummary {
            total_projects,
            running_projects,
            stopped_projects,
            environment_issues: missing_phase1 + incompatible_projects,
            active_sessions,
            recent_projects,
            recent_builds,
        })
    })
    .await
    .map_err(|e| format!("汇总工作台数据失败: {}", e))?
}
