use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeSession {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub task_id: Option<String>,
    pub task_name: String,
    pub command: String,
    pub work_dir: String,
    pub pid: Option<u32>,
    pub port: Option<u16>,
    pub detected_url: Option<String>,
    /// starting | running | stopping | stopped | failed | stale
    pub status: String,
    pub exit_code: Option<i32>,
    pub log_file_path: String,
    pub started_at: String,
    pub stopped_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartProjectRequest {
    pub project_id: String,
    pub task_id: Option<String>,
    pub command_override: Option<String>,
    pub work_dir_override: Option<String>,
    pub port_override: Option<u16>,
    pub env_overrides: Option<BTreeMap<String, String>>,
    pub auto_open_browser: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortProcessInfo {
    pub pid: u32,
    pub process_name: String,
    pub address: String,
    pub managed_by_baseone: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortStatus {
    pub port: u16,
    pub in_use: bool,
    pub processes: Vec<PortProcessInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeLogLine {
    pub seq: u64,
    pub timestamp: String,
    /// stdout | stderr | system
    pub stream: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeLogEvent {
    pub session_id: String,
    pub project_id: String,
    pub entry: RuntimeLogLine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatusEvent {
    pub session: RuntimeSession,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreFlightCheckResult {
    pub ok: bool,
    pub port_status: Option<PortStatus>,
    pub env_warnings: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMetrics {
    pub session_id: String,
    pub pid: u32,
    pub process_count: usize,
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}
