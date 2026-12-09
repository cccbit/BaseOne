use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentInstallGuide {
    pub recommended_version: String,
    pub official_url: String,
    pub install_source: String,
    pub platform_note: String,
    pub suggested_command: Option<String>,
    pub requires_admin: bool,
    pub auto_install_supported: bool,
    pub operation_plan: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentInfo {
    pub id: String,
    pub name: String,
    pub category: String,
    pub phase: u8,
    pub installed: bool,
    pub version: Option<String>,
    pub executable_path: Option<String>,
    pub healthy: bool,
    pub multiple_versions: bool,
    pub detected_paths: Vec<String>,
    pub path_configured: bool,
    pub details: String,
    pub checked_at: String,
    pub install_guide: EnvironmentInstallGuide,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEnvCheckItem {
    pub runtime: String,
    pub required: Option<String>,
    pub installed_version: Option<String>,
    pub source: String,
    /// satisfied | missing | incompatible | unknown
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEnvCompatibility {
    pub project_id: String,
    pub project_name: String,
    /// satisfied | missing | incompatible | unknown
    pub overall_status: String,
    pub checks: Vec<ProjectEnvCheckItem>,
}
