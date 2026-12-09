use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildOutputStats {
    pub output_dir: String,
    pub resolved_path: String,
    pub exists: bool,
    pub file_count: u64,
    pub total_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildRecord {
    pub id: String,
    pub project_id: String,
    pub project_name: String,
    pub command: String,
    pub work_dir: String,
    pub output_dir: String,
    pub resolved_output_path: String,
    /// running | success | failed | cancelled
    pub status: String,
    pub exit_code: Option<i32>,
    pub duration_ms: Option<i64>,
    pub output_exists: bool,
    pub output_file_count: u64,
    pub output_size_bytes: u64,
    pub log_file_path: String,
    pub started_at: String,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartBuildRequest {
    pub project_id: String,
    pub command_override: Option<String>,
    pub work_dir_override: Option<String>,
    pub output_dir_override: Option<String>,
    pub env_overrides: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildLogEvent {
    pub build_id: String,
    pub project_id: String,
    pub seq: u64,
    pub timestamp: String,
    pub stream: String,
    pub line: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildStatusEvent {
    pub record: BuildRecord,
}
