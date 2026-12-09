use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::platform::{self, SpawnedProcess};
use crate::utils::security::{parse_env_file, resolve_project_subpath, validate_command_string};

/// 构造受控进程运行环境：合并 .env 文件、项目环境变量、任务/覆盖环境变量与端口变量
pub fn build_effective_env(
    project_root: &Path,
    env_file: &str,
    base_env: &BTreeMap<String, String>,
    extra_env: Option<&BTreeMap<String, String>>,
    port: Option<u16>,
) -> BTreeMap<String, String> {
    let mut merged = BTreeMap::new();

    if !env_file.trim().is_empty() {
        if let Ok(resolved_env_file) = resolve_project_subpath(project_root, env_file) {
            merged.extend(parse_env_file(&resolved_env_file));
        }
    }

    for (k, v) in base_env {
        if !k.trim().is_empty() {
            merged.insert(k.trim().to_string(), v.clone());
        }
    }

    if let Some(overrides) = extra_env {
        for (k, v) in overrides {
            if !k.trim().is_empty() {
                merged.insert(k.trim().to_string(), v.clone());
            }
        }
    }

    if let Some(p) = port {
        merged.entry("PORT".to_string()).or_insert_with(|| p.to_string());
    }

    merged
}

pub fn resolve_work_dir(project_root: &Path, work_dir: &str) -> Result<PathBuf, String> {
    let resolved = resolve_project_subpath(project_root, work_dir)?;
    if !resolved.exists() || !resolved.is_dir() {
        return Err(format!("工作目录不存在或不是有效目录: {}", resolved.display()));
    }
    Ok(resolved)
}

pub fn spawn_managed_process(
    command: &str,
    work_dir: &Path,
    env_vars: &BTreeMap<String, String>,
) -> Result<SpawnedProcess, String> {
    let validated_cmd = validate_command_string(command)?;
    platform::spawn_command(&validated_cmd, work_dir, env_vars)
}
