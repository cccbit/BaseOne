use tauri::State;

use crate::core::environment::{
    check_project_compatibility, get_or_detect_environments, refresh_environments,
};
use crate::models::{EnvironmentInfo, ProjectEnvCompatibility};
use crate::AppState;

#[tauri::command]
pub async fn get_environments(state: State<'_, AppState>) -> Result<Vec<EnvironmentInfo>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || get_or_detect_environments(&db))
        .await
        .map_err(|e| format!("环境读取任务失败: {}", e))?
}

#[tauri::command]
pub async fn refresh_all_environments(
    state: State<'_, AppState>,
) -> Result<Vec<EnvironmentInfo>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || refresh_environments(&db))
        .await
        .map_err(|e| format!("环境检测任务失败: {}", e))?
}

#[tauri::command]
pub async fn check_all_projects_compatibility(
    state: State<'_, AppState>,
) -> Result<Vec<ProjectEnvCompatibility>, String> {
    let db = state.db.clone();
    tokio::task::spawn_blocking(move || {
        let envs = get_or_detect_environments(&db)?;
        let projects = db.list_projects()?;
        let results = projects
            .iter()
            .map(|p| check_project_compatibility(p, &envs))
            .collect();
        Ok(results)
    })
    .await
    .map_err(|e| format!("兼容性检测失败: {}", e))?
}
