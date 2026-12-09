use serde::{Deserialize, Serialize};

use super::{BuildRecord, Project, RuntimeSession};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    /// system | zh-CN | en-US
    #[serde(default = "default_language")]
    pub language: String,
    /// light | dark | system
    pub theme: String,
    /// minimize_to_tray | quit
    #[serde(default = "default_close_behavior")]
    pub close_behavior: String,
    pub default_editor: String,
    pub default_browser: String,
    pub scan_depth: u32,
    pub log_max_lines_memory: usize,
    pub graceful_stop_timeout_ms: u64,
    pub auto_open_browser_on_start: bool,
}

fn default_language() -> String {
    "system".to_string()
}

fn default_close_behavior() -> String {
    "minimize_to_tray".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: default_language(),
            theme: "light".to_string(),
            close_behavior: default_close_behavior(),
            default_editor: "code".to_string(),
            default_browser: String::new(),
            scan_depth: 3,
            log_max_lines_memory: 2000,
            graceful_stop_timeout_ms: 4000,
            auto_open_browser_on_start: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedEditor {
    pub id: String,
    pub name: String,
    pub command: String,
    pub installed: bool,
    pub executable_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseInfo {
    pub db_path: String,
    pub logs_dir: String,
    pub db_size_bytes: u64,
    pub schema_version: i32,
    pub platform: String,
    pub arch: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub total_projects: usize,
    pub running_projects: usize,
    pub stopped_projects: usize,
    pub environment_issues: usize,
    pub active_sessions: Vec<RuntimeSession>,
    pub recent_projects: Vec<Project>,
    pub recent_builds: Vec<BuildRecord>,
}
