use std::collections::HashMap;

use semver::{Version, VersionReq};

use crate::adapters::environment::{detect_all_environments, get_install_guide};
use crate::core::database::Database;
use crate::models::{
    EnvironmentInfo, Project, ProjectEnvCheckItem, ProjectEnvCompatibility, ProjectEnvRequirement,
};

/// 执行按需环境检测并将快照持久化到 SQLite
pub fn refresh_environments(db: &Database) -> Result<Vec<EnvironmentInfo>, String> {
    let detected = detect_all_environments();
    db.upsert_environments(&detected)?;
    Ok(detected)
}

/// 获取环境信息：若已有缓存则返回缓存，首次为空时自动检测一次
pub fn get_or_detect_environments(db: &Database) -> Result<Vec<EnvironmentInfo>, String> {
    let cached = db.load_cached_environments(get_install_guide)?;
    if cached.is_empty() {
        refresh_environments(db)
    } else {
        Ok(cached)
    }
}

fn parse_loose_semver(raw: &str) -> Option<Version> {
    let cleaned = raw
        .trim()
        .trim_start_matches('v')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .split('-')
        .next()
        .unwrap_or("");
    let parts: Vec<&str> = cleaned.split('.').collect();
    let normalized = match parts.len() {
        1 => format!("{}.0.0", parts[0]),
        2 => format!("{}.{}.0", parts[0], parts[1]),
        _ => format!("{}.{}.{}", parts[0], parts[1], parts[2]),
    };
    Version::parse(&normalized).ok()
}

fn normalize_constraint(raw: &str) -> Option<VersionReq> {
    let trimmed = raw.trim().trim_start_matches('v');
    if trimmed.is_empty() || trimmed == "*" || trimmed.eq_ignore_ascii_case("lts/*") {
        return VersionReq::parse("*").ok();
    }
    // 处理形如 "20" 或 "22"（常见于 .nvmrc）
    if trimmed.chars().all(|c| c.is_ascii_digit()) {
        return VersionReq::parse(&format!("^{}.0.0", trimmed)).ok();
    }
    // 处理空格分隔的多条件如 ">=18.0.0 <23.0.0" -> ">=18.0.0, <23.0.0"
    let comma_joined = if trimmed.contains(' ') && !trimmed.contains(',') && !trimmed.contains("||") {
        trimmed.split_whitespace().collect::<Vec<_>>().join(", ")
    } else {
        trimmed.to_string()
    };
    VersionReq::parse(&comma_joined).ok()
}

fn evaluate_single_requirement(
    req: &ProjectEnvRequirement,
    env_map: &HashMap<String, &EnvironmentInfo>,
) -> ProjectEnvCheckItem {
    let runtime_key = req.runtime.to_ascii_lowercase();
    let Some(env) = env_map.get(&runtime_key) else {
        return ProjectEnvCheckItem {
            runtime: req.runtime.clone(),
            required: req.version_constraint.clone(),
            installed_version: None,
            source: req.source.clone(),
            status: "unknown".to_string(),
            message: format!("暂不支持自动校验运行环境 {}", req.runtime),
        };
    };

    if !env.installed || !env.healthy {
        return ProjectEnvCheckItem {
            runtime: env.name.clone(),
            required: req.version_constraint.clone(),
            installed_version: env.version.clone(),
            source: req.source.clone(),
            status: "missing".to_string(),
            message: format!("缺少运行环境 {} 或环境状态异常", env.name),
        };
    }

    let Some(ref constraint_raw) = req.version_constraint else {
        return ProjectEnvCheckItem {
            runtime: env.name.clone(),
            required: None,
            installed_version: env.version.clone(),
            source: req.source.clone(),
            status: "satisfied".to_string(),
            message: format!(
                "{} 已安装 ({})",
                env.name,
                env.version.as_deref().unwrap_or("未知版本")
            ),
        };
    };

    let Some(installed_ver) = env.version.as_deref().and_then(parse_loose_semver) else {
        return ProjectEnvCheckItem {
            runtime: env.name.clone(),
            required: Some(constraint_raw.clone()),
            installed_version: env.version.clone(),
            source: req.source.clone(),
            status: "unknown".to_string(),
            message: format!("无法解析当前已安装的 {} 版本格式", env.name),
        };
    };

    // 支持 "||" 多版本分支，例如 ">=18 <19 || >=20"
    let branches: Vec<&str> = constraint_raw.split("||").collect();
    let mut parsed_any = false;
    let mut matched = false;
    for branch in branches {
        if let Some(vreq) = normalize_constraint(branch) {
            parsed_any = true;
            if vreq.matches(&installed_ver) {
                matched = true;
                break;
            }
        }
    }

    if !parsed_any {
        return ProjectEnvCheckItem {
            runtime: env.name.clone(),
            required: Some(constraint_raw.clone()),
            installed_version: env.version.clone(),
            source: req.source.clone(),
            status: "unknown".to_string(),
            message: format!("无法解析版本约束「{}」", constraint_raw),
        };
    }

    if matched {
        ProjectEnvCheckItem {
            runtime: env.name.clone(),
            required: Some(constraint_raw.clone()),
            installed_version: env.version.clone(),
            source: req.source.clone(),
            status: "satisfied".to_string(),
            message: format!(
                "当前 {} {} 满足要求 {}",
                env.name,
                env.version.as_deref().unwrap_or(""),
                constraint_raw
            ),
        }
    } else {
        ProjectEnvCheckItem {
            runtime: env.name.clone(),
            required: Some(constraint_raw.clone()),
            installed_version: env.version.clone(),
            source: req.source.clone(),
            status: "incompatible".to_string(),
            message: format!(
                "版本不兼容：项目要求 {} {}，当前已安装 {}",
                env.name,
                constraint_raw,
                env.version.as_deref().unwrap_or("未知")
            ),
        }
    }
}

pub fn check_project_compatibility(
    project: &Project,
    envs: &[EnvironmentInfo],
) -> ProjectEnvCompatibility {
    let env_map: HashMap<String, &EnvironmentInfo> = envs
        .iter()
        .map(|e| (e.id.to_ascii_lowercase(), e))
        .collect();

    let mut reqs = project.required_runtimes.clone();
    if reqs.is_empty() {
        if let Some(ref pm) = project.package_manager {
            reqs.push(ProjectEnvRequirement {
                runtime: pm.clone(),
                version_constraint: None,
                source: "项目包管理器配置".to_string(),
            });
        }
        if matches!(
            project.project_type.as_str(),
            "node" | "react" | "vue" | "vite" | "nextjs" | "nuxt" | "typescript"
        ) {
            reqs.push(ProjectEnvRequirement {
                runtime: "node".to_string(),
                version_constraint: None,
                source: "项目类型推断".to_string(),
            });
        } else if project.project_type == "python" {
            reqs.push(ProjectEnvRequirement {
                runtime: "python".to_string(),
                version_constraint: None,
                source: "项目类型推断".to_string(),
            });
        } else if project.project_type == "bun" {
            reqs.push(ProjectEnvRequirement {
                runtime: "bun".to_string(),
                version_constraint: None,
                source: "项目类型推断".to_string(),
            });
        }
    }

    if reqs.is_empty() {
        return ProjectEnvCompatibility {
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            overall_status: "unknown".to_string(),
            checks: Vec::new(),
        };
    }

    let checks: Vec<ProjectEnvCheckItem> = reqs
        .iter()
        .map(|r| evaluate_single_requirement(r, &env_map))
        .collect();

    let overall_status = if checks.iter().any(|c| c.status == "missing") {
        "missing"
    } else if checks.iter().any(|c| c.status == "incompatible") {
        "incompatible"
    } else if checks.iter().all(|c| c.status == "satisfied") {
        "satisfied"
    } else {
        "unknown"
    };

    ProjectEnvCompatibility {
        project_id: project.id.clone(),
        project_name: project.name.clone(),
        overall_status: overall_status.to_string(),
        checks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_matching() {
        let req = normalize_constraint("20").unwrap();
        let v20 = parse_loose_semver("v20.11.1").unwrap();
        let v22 = parse_loose_semver("v22.2.0").unwrap();
        assert!(req.matches(&v20));
        assert!(!req.matches(&v22));

        let range = normalize_constraint(">=20.0.0").unwrap();
        assert!(range.matches(&v22));
    }
}
