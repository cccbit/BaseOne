use tauri::{AppHandle, State};

use crate::models::{
    PortStatus, PreFlightCheckResult, RuntimeLogLine, RuntimeSession, SessionMetrics,
    StartProjectRequest,
};
use crate::AppState;

#[tauri::command]
pub async fn preflight_start_project(
    state: State<'_, AppState>,
    req: StartProjectRequest,
) -> Result<PreFlightCheckResult, String> {
    let runtime = state.runtime.clone();
    tokio::task::spawn_blocking(move || runtime.preflight_check(&req))
        .await
        .map_err(|e| format!("启动前检查失败: {}", e))?
}

#[tauri::command]
pub async fn start_project_session(
    app: AppHandle,
    state: State<'_, AppState>,
    req: StartProjectRequest,
) -> Result<RuntimeSession, String> {
    state.runtime.start_project(Some(app), req).await
}

#[tauri::command]
pub async fn stop_project_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<RuntimeSession, String> {
    state.runtime.stop_session(Some(app), &session_id).await
}

#[tauri::command]
pub async fn restart_project_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<RuntimeSession, String> {
    state.runtime.restart_session(Some(app), &session_id).await
}

#[tauri::command]
pub fn list_runtime_sessions(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<RuntimeSession>, String> {
    state.runtime.list_all_sessions(limit.unwrap_or(50))
}

#[tauri::command]
pub fn get_runtime_logs(
    state: State<'_, AppState>,
    session_id: String,
    max_lines: Option<usize>,
) -> Result<Vec<RuntimeLogLine>, String> {
    state
        .runtime
        .get_session_logs(&session_id, max_lines.unwrap_or(1000))
}

#[tauri::command]
pub fn clear_runtime_logs(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), String> {
    state.runtime.clear_session_logs(&session_id)
}

#[tauri::command]
pub fn export_runtime_logs(
    state: State<'_, AppState>,
    session_id: String,
    dest_path: String,
) -> Result<usize, String> {
    state.runtime.export_session_logs(&session_id, &dest_path)
}

#[tauri::command]
pub async fn inspect_port_usage(
    state: State<'_, AppState>,
    port: u16,
) -> Result<PortStatus, String> {
    let runtime = state.runtime.clone();
    tokio::task::spawn_blocking(move || runtime.inspect_port(port))
        .await
        .map_err(|e| format!("端口检测失败: {}", e))
}

#[tauri::command]
pub async fn get_runtime_metrics(
    state: State<'_, AppState>,
) -> Result<Vec<SessionMetrics>, String> {
    let runtime = state.runtime.clone();
    tokio::task::spawn_blocking(move || runtime.collect_active_metrics())
        .await
        .map_err(|e| format!("采集运行指标失败: {}", e))
}

#[tauri::command]
pub fn clear_runtime_history(state: State<'_, AppState>) -> Result<usize, String> {
    state.runtime.clear_stopped_history()
}

#[tauri::command]
pub fn delete_runtime_session(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), String> {
    state.runtime.delete_session_record(&session_id)
}
