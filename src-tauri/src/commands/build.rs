use std::path::PathBuf;
use tauri::{AppHandle, State};

use crate::core::builder::BuildManager;
use crate::models::{BuildOutputStats, BuildRecord, RuntimeLogLine, StartBuildRequest};
use crate::utils::security::validate_existing_directory;
use crate::AppState;

#[tauri::command]
pub async fn start_project_build(
    app: AppHandle,
    state: State<'_, AppState>,
    req: StartBuildRequest,
) -> Result<BuildRecord, String> {
    state.builder.start_build(Some(app), req).await
}

#[tauri::command]
pub async fn cancel_project_build(
    state: State<'_, AppState>,
    build_id: String,
) -> Result<(), String> {
    state.builder.cancel_build(&build_id).await
}

#[tauri::command]
pub fn list_build_history(
    state: State<'_, AppState>,
    project_id: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<BuildRecord>, String> {
    state
        .builder
        .list_builds(project_id.as_deref(), limit.unwrap_or(50))
}

#[tauri::command]
pub fn get_build_logs(
    state: State<'_, AppState>,
    build_id: String,
    max_lines: Option<usize>,
) -> Result<Vec<RuntimeLogLine>, String> {
    state
        .builder
        .get_build_logs(&build_id, max_lines.unwrap_or(1000))
}

#[tauri::command]
pub fn export_build_logs(
    state: State<'_, AppState>,
    build_id: String,
    dest_path: String,
) -> Result<usize, String> {
    state.builder.export_build_logs(&build_id, &dest_path)
}

#[tauri::command]
pub fn inspect_project_build_output(
    state: State<'_, AppState>,
    project_id: String,
    output_dir_override: Option<String>,
) -> Result<BuildOutputStats, String> {
    let project = state.db.get_project(&project_id)?;
    let root = validate_existing_directory(&project.path)?;
    let base = if !project.build_work_dir.trim().is_empty() {
        root.join(&project.build_work_dir)
    } else if !project.work_dir.trim().is_empty() {
        root.join(&project.work_dir)
    } else {
        root
    };
    let output_dir = output_dir_override
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(project.build_output_dir);
    BuildManager::inspect_build_output(&PathBuf::from(base), &output_dir)
}
