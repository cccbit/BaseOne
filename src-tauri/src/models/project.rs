use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEnvRequirement {
    pub runtime: String,
    pub version_constraint: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTask {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub task_type: String,
    pub command: String,
    pub work_dir: String,
    pub port: Option<u16>,
    pub env_vars: BTreeMap<String, String>,
    pub env_file: String,
    pub auto_open_browser: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectTaskInput {
    pub id: Option<String>,
    pub name: String,
    pub task_type: String,
    pub command: String,
    pub work_dir: Option<String>,
    pub port: Option<u16>,
    pub env_vars: Option<BTreeMap<String, String>>,
    pub env_file: Option<String>,
    pub auto_open_browser: Option<bool>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub path: String,
    pub project_type: String,
    pub tech_stack: Vec<String>,
    pub package_manager: Option<String>,
    pub category: String,
    pub tags: Vec<String>,
    pub is_favorite: bool,
    pub start_command: String,
    pub work_dir: String,
    pub default_port: Option<u16>,
    pub env_vars: BTreeMap<String, String>,
    pub env_file: String,
    pub local_url: String,
    pub build_command: String,
    pub build_work_dir: String,
    pub build_output_dir: String,
    pub build_env_vars: BTreeMap<String, String>,
    pub default_editor: String,
    pub default_browser: String,
    pub editor_open_mode: String,
    pub required_runtimes: Vec<ProjectEnvRequirement>,
    pub tasks: Vec<ProjectTask>,
    pub path_exists: bool,
    pub last_opened_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInput {
    pub name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub path: String,
    pub project_type: String,
    pub tech_stack: Option<Vec<String>>,
    pub package_manager: Option<String>,
    pub category: Option<String>,
    pub tags: Option<Vec<String>>,
    pub is_favorite: Option<bool>,
    pub start_command: Option<String>,
    pub work_dir: Option<String>,
    pub default_port: Option<u16>,
    pub env_vars: Option<BTreeMap<String, String>>,
    pub env_file: Option<String>,
    pub local_url: Option<String>,
    pub build_command: Option<String>,
    pub build_work_dir: Option<String>,
    pub build_output_dir: Option<String>,
    pub build_env_vars: Option<BTreeMap<String, String>>,
    pub default_editor: Option<String>,
    pub default_browser: Option<String>,
    pub editor_open_mode: Option<String>,
    pub required_runtimes: Option<Vec<ProjectEnvRequirement>>,
    pub tasks: Option<Vec<ProjectTaskInput>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandPreset {
    pub label: String,
    pub command: String,
    pub source: String,
    pub port: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedProjectConfig {
    pub name: String,
    pub path: String,
    pub project_type: String,
    pub tech_stack: Vec<String>,
    pub package_manager: Option<String>,
    pub start_command: String,
    pub build_command: String,
    pub build_output_dir: String,
    pub default_port: Option<u16>,
    pub port_source: Option<String>,
    pub local_url: String,
    pub env_file: String,
    pub required_runtimes: Vec<ProjectEnvRequirement>,
    pub suggested_tasks: Vec<ProjectTaskInput>,
    pub suggested_start_commands: Vec<CommandPreset>,
    pub suggested_build_commands: Vec<CommandPreset>,
    pub detected_files: Vec<String>,
    pub confidence_note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedProjectCandidate {
    pub name: String,
    pub path: String,
    pub project_type: String,
    pub tech_stack: Vec<String>,
    pub package_manager: Option<String>,
    pub already_added: bool,
}
