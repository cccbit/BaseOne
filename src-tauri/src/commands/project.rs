use std::path::PathBuf;
use tauri::State;

use crate::core::project::{
    create_project_validated, inspect_directory, relocate_project_validated,
    scan_directory_for_projects, update_project_validated,
};
use crate::models::{DetectedProjectConfig, Project, ProjectInput, ScannedProjectCandidate};
use crate::platform;
use crate::AppState;

#[tauri::command]
pub fn list_projects(state: State<'_, AppState>) -> Result<Vec<Project>, String> {
    state.db.list_projects()
}

#[tauri::command]
pub fn get_project(state: State<'_, AppState>, project_id: String) -> Result<Project, String> {
    state.db.get_project(&project_id)
}

#[tauri::command]
pub fn detect_project_directory(path: String) -> Result<DetectedProjectConfig, String> {
    inspect_directory(&path)
}

#[tauri::command]
pub fn scan_projects_in_directory(
    state: State<'_, AppState>,
    root_path: String,
    max_depth: Option<usize>,
) -> Result<Vec<ScannedProjectCandidate>, String> {
    let settings = state.db.get_settings().unwrap_or_default();
    let depth = max_depth.unwrap_or(settings.scan_depth as usize);
    scan_directory_for_projects(&state.db, &root_path, depth)
}

#[tauri::command]
pub fn create_project(state: State<'_, AppState>, input: ProjectInput) -> Result<Project, String> {
    create_project_validated(&state.db, &input)
}

#[tauri::command]
pub fn update_project(
    state: State<'_, AppState>,
    project_id: String,
    input: ProjectInput,
) -> Result<Project, String> {
    update_project_validated(&state.db, &project_id, &input)
}

#[tauri::command]
pub fn delete_project(state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    // 仅删除 BaseOne 数据库记录，绝不删除真实项目文件
    state.db.delete_project(&project_id)
}

#[tauri::command]
pub fn toggle_project_favorite(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Project, String> {
    state.db.toggle_project_favorite(&project_id)
}

#[tauri::command]
pub fn relocate_project(
    state: State<'_, AppState>,
    project_id: String,
    new_path: String,
) -> Result<Project, String> {
    relocate_project_validated(&state.db, &project_id, &new_path)
}

#[tauri::command]
pub fn open_project_directory(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<(), String> {
    let project = state.db.get_project(&project_id)?;
    let path = PathBuf::from(&project.path);
    if !path.exists() {
        return Err(format!("项目目录不存在: {}", project.path));
    }
    let _ = state.db.touch_project_last_opened(&project_id);
    platform::open_in_file_manager(&path)
}

#[tauri::command]
pub fn open_project_in_editor(
    state: State<'_, AppState>,
    project_id: String,
    editor_override: Option<String>,
) -> Result<(), String> {
    let project = state.db.get_project(&project_id)?;
    let path = PathBuf::from(&project.path);
    if !path.exists() {
        return Err(format!("项目目录不存在: {}", project.path));
    }
    let settings = state.db.get_settings().unwrap_or_default();
    let editor = editor_override
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            if !project.default_editor.trim().is_empty() {
                Some(project.default_editor.clone())
            } else {
                None
            }
        })
        .unwrap_or(settings.default_editor);
    let _ = state.db.touch_project_last_opened(&project_id);
    platform::open_in_editor(&editor, &path)
}

#[tauri::command]
pub fn open_local_url(
    state: State<'_, AppState>,
    url: String,
    project_id: Option<String>,
) -> Result<(), String> {
    let settings = state.db.get_settings().unwrap_or_default();
    let browser = if let Some(pid) = project_id {
        state
            .db
            .get_project(&pid)
            .ok()
            .and_then(|p| {
                if !p.default_browser.trim().is_empty() {
                    Some(p.default_browser)
                } else {
                    None
                }
            })
            .or_else(|| {
                if !settings.default_browser.trim().is_empty() {
                    Some(settings.default_browser)
                } else {
                    None
                }
            })
    } else if !settings.default_browser.trim().is_empty() {
        Some(settings.default_browser)
    } else {
        None
    };

    platform::open_url_in_browser(&url, browser.as_deref())
}

#[tauri::command]
pub fn open_directory_path(path: String) -> Result<(), String> {
    let dir = PathBuf::from(path.trim());
    if !dir.exists() {
        return Err(format!("目录不存在: {}", path));
    }
    platform::open_in_file_manager(&dir)
}
