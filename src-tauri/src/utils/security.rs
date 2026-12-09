use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// 敏感环境变量关键词列表：任何包含这些词的 key 均在日志和输出中脱敏
const SENSITIVE_KEY_PATTERNS: &[&str] = &[
    "SECRET",
    "TOKEN",
    "PASSWORD",
    "PASSWD",
    "API_KEY",
    "APIKEY",
    "PRIVATE_KEY",
    "ACCESS_KEY",
    "AUTH_KEY",
    "CLIENT_SECRET",
    "DATABASE_URL",
    "DB_PASS",
    "CREDENTIAL",
    "JWT",
    "COOKIE",
    "SESSION_KEY",
];

pub fn is_sensitive_env_key(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    SENSITIVE_KEY_PATTERNS.iter().any(|p| upper.contains(p))
}

/// 脱敏单行日志中可能出现的敏感环境变量值（长度 >= 6 才替换，避免误伤短词）
pub fn redact_sensitive_values(line: &str, env_vars: &BTreeMap<String, String>) -> String {
    let mut output = line.to_string();
    for (k, v) in env_vars {
        if is_sensitive_env_key(k) && v.len() >= 6 && output.contains(v.as_str()) {
            output = output.replace(v.as_str(), "[REDACTED]");
        }
    }
    output
}

/// 校验并规范化项目或工作目录路径，阻止路径遍历及空路径
pub fn validate_existing_directory(raw_path: &str) -> Result<PathBuf, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err("目录路径不能为空".to_string());
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(format!("路径必须为绝对路径: {}", trimmed));
    }
    if !path.exists() {
        return Err(format!("目录不存在: {}", trimmed));
    }
    if !path.is_dir() {
        return Err(format!("指定路径不是有效文件夹: {}", trimmed));
    }
    Ok(path)
}

/// 基于项目根目录解析子目录（例如工作目录、构建输出目录），严格防止向上越界遍历（..）
pub fn resolve_project_subpath(project_root: &Path, sub: &str) -> Result<PathBuf, String> {
    let trimmed = sub.trim();
    if trimmed.is_empty() || trimmed == "." {
        return Ok(project_root.to_path_buf());
    }
    let candidate = Path::new(trimmed);
    if candidate.is_absolute() {
        let canonical_root = project_root
            .canonicalize()
            .unwrap_or_else(|_| project_root.to_path_buf());
        let canonical_cand = candidate
            .canonicalize()
            .unwrap_or_else(|_| candidate.to_path_buf());
        if !canonical_cand.starts_with(&canonical_root) {
            return Err(format!(
                "子路径不能超出项目目录范围: {}",
                candidate.display()
            ));
        }
        return Ok(candidate.to_path_buf());
    }

    for comp in candidate.components() {
        if matches!(comp, Component::ParentDir) {
            return Err(format!("不允许使用包含上级目录遍历 (..) 的路径: {}", trimmed));
        }
    }
    Ok(project_root.join(candidate))
}

/// 校验用户输入的命令字符串（禁止空命令、控制字符或明显危险的命令分隔注入）
pub fn validate_command_string(cmd: &str) -> Result<String, String> {
    let trimmed = cmd.trim();
    if trimmed.is_empty() {
        return Err("执行命令不能为空".to_string());
    }
    if trimmed.len() > 2048 {
        return Err("命令长度超过限制 (2048 字符)".to_string());
    }
    if trimmed.chars().any(|c| c == '\0' || c == '\r' || c == '\n') {
        return Err("命令中不能包含换行符或空字符".to_string());
    }
    Ok(trimmed.to_string())
}

/// 解析简单的 .env 文件（KEY=VALUE，支持引号和注释）
pub fn parse_env_file(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(content) = std::fs::read_to_string(path) else {
        return map;
    };
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            if key.is_empty()
                || !key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
            {
                continue;
            }
            let mut val = v.trim().to_string();
            if (val.starts_with('"') && val.ends_with('"') && val.len() >= 2)
                || (val.starts_with('\'') && val.ends_with('\'') && val.len() >= 2)
            {
                val = val[1..val.len() - 1].to_string();
            }
            map.insert(key.to_string(), val);
        }
    }
    map
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sensitive_redaction() {
        let mut env = BTreeMap::new();
        env.insert("OPENAI_API_KEY".to_string(), "sk-secret-12345678".to_string());
        env.insert("PORT".to_string(), "3000".to_string());

        let line = "Connected with key sk-secret-12345678 on port 3000";
        let redacted = redact_sensitive_values(line, &env);
        assert_eq!(redacted, "Connected with key [REDACTED] on port 3000");
    }

    #[test]
    fn test_prevent_path_traversal() {
        let root = Path::new("/workspace/demo");
        assert!(resolve_project_subpath(root, "../other").is_err());
        assert!(resolve_project_subpath(root, "apps/web").is_ok());
    }
}
