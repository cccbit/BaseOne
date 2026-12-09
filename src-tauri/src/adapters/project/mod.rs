use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::models::{
    CommandPreset, DetectedProjectConfig, ProjectEnvRequirement, ProjectTaskInput,
};
use crate::utils::security::parse_env_file;

fn has_dep(pkg: &Value, name: &str) -> bool {
    pkg.get("dependencies")
        .and_then(|d| d.get(name))
        .is_some()
        || pkg
            .get("devDependencies")
            .and_then(|d| d.get(name))
            .is_some()
}

fn detect_package_manager(root: &Path, pkg: Option<&Value>) -> Option<String> {
    if root.join("pnpm-lock.yaml").exists() {
        return Some("pnpm".to_string());
    }
    if root.join("bun.lock").exists() || root.join("bun.lockb").exists() {
        return Some("bun".to_string());
    }
    if root.join("yarn.lock").exists() {
        return Some("yarn".to_string());
    }
    if root.join("package-lock.json").exists() {
        return Some("npm".to_string());
    }
    if let Some(pm) = pkg
        .and_then(|p| p.get("packageManager"))
        .and_then(|v| v.as_str())
    {
        let name = pm.split('@').next().unwrap_or("").trim();
        if matches!(name, "pnpm" | "yarn" | "bun" | "npm") {
            return Some(name.to_string());
        }
    }
    if pkg.is_some() {
        return Some("npm".to_string());
    }
    None
}

fn format_script_command(pm: &str, script_name: &str) -> String {
    match pm {
        "pnpm" => format!("pnpm {}", script_name),
        "yarn" => format!("yarn {}", script_name),
        "bun" => format!("bun run {}", script_name),
        _ => format!("npm run {}", script_name),
    }
}

fn detect_env_file(root: &Path) -> String {
    for candidate in [".env.local", ".env.development.local", ".env.development", ".env"] {
        if root.join(candidate).exists() {
            return candidate.to_string();
        }
    }
    String::new()
}

fn parse_valid_port(raw: &str) -> Option<u16> {
    let digits: String = raw
        .trim()
        .trim_matches(|c| matches!(c, '"' | '\'' | ',' | ';' | ')' | '}'))
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return None;
    }
    let port = digits.parse::<u16>().ok()?;
    if port >= 80 {
        Some(port)
    } else {
        None
    }
}

/// 从命令行脚本字符串中提取显式端口（支持 --port 3001 / --port=3001 / -p 3001 / PORT=3001 / runserver 8080 / wrangler）
fn extract_port_from_command(cmd: &str) -> Option<u16> {
    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    for (i, token) in tokens.iter().enumerate() {
        if let Some(val) = token.strip_prefix("--port=") {
            if let Some(p) = parse_valid_port(val) {
                return Some(p);
            }
        }
        if let Some(val) = token.strip_prefix("-p=") {
            if let Some(p) = parse_valid_port(val) {
                return Some(p);
            }
        }
        if let Some(val) = token
            .strip_prefix("PORT=")
            .or_else(|| token.strip_prefix("VITE_PORT="))
        {
            if let Some(p) = parse_valid_port(val) {
                return Some(p);
            }
        }
        if matches!(*token, "--port" | "-p" | "-l" | "--listen") {
            if let Some(next) = tokens.get(i + 1) {
                if let Some(p) = parse_valid_port(next) {
                    return Some(p);
                }
            }
        }
        if *token == "runserver" {
            if let Some(next) = tokens.get(i + 1) {
                let port_part = next.rsplit(':').next().unwrap_or(next);
                if let Some(p) = parse_valid_port(port_part) {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// 从脚本中推断内置默认端口（如 wrangler dev -> 8787, wrangler pages dev -> 8788, vite -> 5173 等）
fn infer_port_from_script_tool(cmd: &str) -> Option<(u16, String)> {
    let lower = cmd.to_ascii_lowercase();
    if lower.contains("wrangler") {
        if lower.contains("pages") && lower.contains("dev") {
            return Some((8788, "wrangler pages dev".to_string()));
        }
        if lower.contains("dev") {
            return Some((8787, "wrangler dev".to_string()));
        }
    }
    if lower.contains("astro") && lower.contains("dev") {
        return Some((4321, "astro dev".to_string()));
    }
    if lower.contains("ng serve") {
        return Some((4200, "ng serve".to_string()));
    }
    if lower.contains("vite") && !lower.contains("preview") && !lower.contains("build") {
        return Some((5173, "vite".to_string()));
    }
    if lower.contains("flask") && lower.contains("run") {
        return Some((5000, "flask run".to_string()));
    }
    None
}

/// 识别脚本中引用的子目录（例如 `cd admin && ...`、`--prefix admin`、`-C admin`、`--cwd admin`）
fn extract_subdir_from_command(cmd: &str) -> Option<String> {
    let tokens: Vec<&str> = cmd.split_whitespace().collect();
    for (i, token) in tokens.iter().enumerate() {
        if matches!(*token, "cd" | "--prefix" | "-C" | "--cwd" | "--dir") {
            if let Some(next) = tokens.get(i + 1) {
                let cleaned = next.trim_matches(|c| matches!(c, '"' | '\'' | ';' | '&'));
                if !cleaned.is_empty() && !cleaned.starts_with('-') && !cleaned.contains("..") {
                    return Some(cleaned.to_string());
                }
            }
        }
        if let Some(val) = token
            .strip_prefix("--prefix=")
            .or_else(|| token.strip_prefix("--cwd="))
        {
            let cleaned = val.trim_matches(|c| matches!(c, '"' | '\''));
            if !cleaned.is_empty() && !cleaned.contains("..") {
                return Some(cleaned.to_string());
            }
        }
    }
    None
}

/// 在 JS/TS 配置文件中提取指定对象块（如 `server` / `devServer` / `dev`）或顶层的 `port: 1234`
fn extract_port_from_js_config(content: &str, block_keys: &[&str]) -> Option<u16> {
    for key in block_keys {
        let mut search_from = 0;
        while let Some(pos) = content[search_from..].find(key) {
            let abs_pos = search_from + pos;
            let after_key = &content[abs_pos + key.len()..];
            let trimmed = after_key.trim_start();
            if trimmed.starts_with(':') {
                let after_colon = trimmed[1..].trim_start();
                if after_colon.starts_with('{') {
                    let window_end = after_colon
                        .char_indices()
                        .nth(600)
                        .map(|(idx, _)| idx)
                        .unwrap_or(after_colon.len());
                    let snippet = &after_colon[..window_end];
                    if let Some(p) = extract_port_literal(snippet) {
                        return Some(p);
                    }
                }
            }
            search_from = abs_pos + key.len();
        }
    }

    extract_port_literal(content)
}

/// 从 wrangler.toml 的 `[dev]` 段提取 `port = 8787`
fn extract_port_from_wrangler_toml(content: &str) -> Option<u16> {
    let mut in_dev_section = false;
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            in_dev_section = line.eq_ignore_ascii_case("[dev]");
            continue;
        }
        if in_dev_section {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim().eq_ignore_ascii_case("port") {
                    if let Some(p) = parse_valid_port(v) {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

fn extract_port_literal(snippet: &str) -> Option<u16> {
    for raw_line in snippet.lines() {
        let line = raw_line.trim();
        if line.starts_with("//") || line.starts_with('*') || line.starts_with('#') {
            continue;
        }
        for marker in ["port:", "\"port\":", "'port':", "port ="] {
            if let Some(pos) = line.find(marker) {
                let rhs = line[pos + marker.len()..].trim();
                if let Some(p) = parse_valid_port(rhs) {
                    return Some(p);
                }
                if let Some((_, fallback)) = rhs.split_once("||").or_else(|| rhs.split_once("??")) {
                    if let Some(p) = parse_valid_port(fallback) {
                        return Some(p);
                    }
                }
            }
        }
    }
    None
}

fn extract_port_from_url(url: &str) -> Option<u16> {
    let without_proto = url
        .trim()
        .strip_prefix("http://")
        .or_else(|| url.trim().strip_prefix("https://"))
        .unwrap_or(url.trim());
    let host_port = without_proto.split('/').next().unwrap_or("");
    let (_, port_str) = host_port.rsplit_once(':')?;
    parse_valid_port(port_str)
}

/// 综合静态扫描项目中的各类配置文件，按可靠优先级识别真实开发端口
fn detect_port_from_configs(
    root: &Path,
    pkg: Option<&Value>,
    primary_script_raw: Option<&str>,
) -> Option<(u16, String)> {
    // 1. 最高优先级：主启动脚本中的显式端口参数
    if let Some(raw_script) = primary_script_raw {
        if let Some(port) = extract_port_from_command(raw_script) {
            return Some((port, "package.json (scripts)".to_string()));
        }
        // 如果主脚本切换了子目录，先尝试检测子目录中的配置文件
        if let Some(subdir) = extract_subdir_from_command(raw_script) {
            let sub_path = root.join(&subdir);
            if sub_path.is_dir() {
                if let Some((port, src)) = detect_port_from_configs(&sub_path, None, None) {
                    return Some((port, format!("{}/{}", subdir, src)));
                }
            }
        }
    }

    // 2. Wrangler / Cloudflare Workers 配置（wrangler.toml / wrangler.jsonc / wrangler.json）
    let wrangler_toml = root.join("wrangler.toml");
    if let Ok(content) = fs::read_to_string(&wrangler_toml) {
        if let Some(port) = extract_port_from_wrangler_toml(&content) {
            return Some((port, "wrangler.toml".to_string()));
        }
    }
    for cfg in ["wrangler.jsonc", "wrangler.json"] {
        let p = root.join(cfg);
        if let Ok(content) = fs::read_to_string(&p) {
            if let Some(port) = extract_port_from_js_config(&content, &["\"dev\"", "dev"]) {
                return Some((port, cfg.to_string()));
            }
        }
    }

    // 3. 前端框架配置文件（vite / nuxt / astro / vue / webpack / rsbuild / tauri / angular）
    for cfg in [
        "vite.config.ts",
        "vite.config.mts",
        "vite.config.js",
        "vite.config.mjs",
        "vite.config.cjs",
    ] {
        let p = root.join(cfg);
        if let Ok(content) = fs::read_to_string(&p) {
            if let Some(port) = extract_port_from_js_config(&content, &["server"]) {
                return Some((port, cfg.to_string()));
            }
        }
    }

    for cfg in ["nuxt.config.ts", "nuxt.config.js", "nuxt.config.mjs"] {
        let p = root.join(cfg);
        if let Ok(content) = fs::read_to_string(&p) {
            if let Some(port) = extract_port_from_js_config(&content, &["devServer", "server"]) {
                return Some((port, cfg.to_string()));
            }
        }
    }

    for cfg in [
        "astro.config.mjs",
        "astro.config.ts",
        "astro.config.js",
        "vue.config.js",
        "vue.config.cjs",
        "vue.config.mjs",
        "webpack.config.js",
        "webpack.config.cjs",
        "rsbuild.config.ts",
        "rsbuild.config.mjs",
        "rsbuild.config.js",
    ] {
        let p = root.join(cfg);
        if let Ok(content) = fs::read_to_string(&p) {
            if let Some(port) = extract_port_from_js_config(&content, &["server", "devServer"]) {
                return Some((port, cfg.to_string()));
            }
        }
    }

    let tauri_conf = root.join("src-tauri").join("tauri.conf.json");
    if let Ok(content) = fs::read_to_string(&tauri_conf) {
        if let Ok(val) = serde_json::from_str::<Value>(&content) {
            if let Some(dev_url) = val
                .get("build")
                .and_then(|b| b.get("devUrl").or_else(|| b.get("devPath")))
                .and_then(|v| v.as_str())
            {
                if let Some(port) = extract_port_from_url(dev_url) {
                    return Some((port, "src-tauri/tauri.conf.json".to_string()));
                }
            }
        }
    }

    let angular_json = root.join("angular.json");
    if let Ok(content) = fs::read_to_string(&angular_json) {
        if let Some(port) = extract_port_literal(&content) {
            return Some((port, "angular.json".to_string()));
        }
    }

    // 4. 环境变量文件
    for env_name in [
        ".env.local",
        ".env.development.local",
        ".env.development",
        ".env",
    ] {
        let env_path = root.join(env_name);
        if env_path.exists() {
            let map = parse_env_file(&env_path);
            for key in [
                "PORT",
                "VITE_PORT",
                "DEV_PORT",
                "APP_PORT",
                "SERVER_PORT",
                "NUXT_PORT",
            ] {
                if let Some(val) = map.get(key) {
                    if let Some(port) = parse_valid_port(val) {
                        return Some((port, format!("{} ({})", env_name, key)));
                    }
                }
            }
        }
    }

    // 5. 若存在 wrangler 配置或脚本调用了 wrangler，优先识别其内置端口 8787/8788
    if let Some(raw_script) = primary_script_raw {
        if let Some((port, src)) = infer_port_from_script_tool(raw_script) {
            return Some((port, src));
        }
    }
    if wrangler_toml.exists()
        || root.join("wrangler.jsonc").exists()
        || root.join("wrangler.json").exists()
    {
        return Some((8787, "wrangler (默认端口)".to_string()));
    }

    // 6. package.json 其他脚本（包含自定义脚本名如 admin/server/web/api）
    if let Some(scripts) = pkg.and_then(|p| p.get("scripts")).and_then(|s| s.as_object()) {
        for key in ["dev", "start", "serve", "admin", "web", "server", "api"] {
            if let Some(raw) = scripts.get(key).and_then(|v| v.as_str()) {
                if let Some(port) = extract_port_from_command(raw) {
                    return Some((port, format!("package.json (scripts.{})", key)));
                }
                if let Some((port, tool)) = infer_port_from_script_tool(raw) {
                    return Some((port, format!("scripts.{} ({})", key, tool)));
                }
            }
        }
    }

    // 7. Python 常见入口脚本
    for py_file in ["main.py", "app.py", "server.py", "run.py"] {
        let p = root.join(py_file);
        if let Ok(content) = fs::read_to_string(&p) {
            if let Some(port) = extract_port_literal(&content) {
                return Some((port, py_file.to_string()));
            }
        }
    }

    None
}

/// 判断 package.json 脚本是否属于非启动类辅助脚本（构建/测试/格式化/发布等）
fn is_non_start_script(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "build"
            | "generate"
            | "export"
            | "test"
            | "test:unit"
            | "test:e2e"
            | "lint"
            | "format"
            | "fmt"
            | "check"
            | "typecheck"
            | "type-check"
            | "tsc"
            | "clean"
            | "prepare"
            | "preinstall"
            | "postinstall"
            | "prebuild"
            | "postbuild"
            | "release"
            | "publish"
            | "deploy"
            | "tauri:build"
    ) || lower.starts_with("build:")
        || lower.starts_with("lint:")
        || lower.starts_with("test:")
}

fn is_build_script(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "build" | "generate" | "export" | "tauri:build" | "compile"
    ) || lower.starts_with("build:")
}

/// 单独估算某条 package.json 脚本对应的端口（用于前端下拉切换脚本时自动联动端口）
fn infer_port_for_script(root: &Path, raw_script: &str, project_default_port: Option<u16>) -> Option<u16> {
    if let Some(p) = extract_port_from_command(raw_script) {
        return Some(p);
    }
    if let Some(subdir) = extract_subdir_from_command(raw_script) {
        let sub_path = root.join(&subdir);
        if sub_path.is_dir() {
            if let Some((p, _)) = detect_port_from_configs(&sub_path, None, None) {
                return Some(p);
            }
        }
    }
    if let Some((p, _)) = infer_port_from_script_tool(raw_script) {
        return Some(p);
    }
    project_default_port
}

fn parse_node_version_files(root: &Path, pkg: Option<&Value>) -> Vec<ProjectEnvRequirement> {
    let mut reqs = Vec::new();
    let mut has_node_req = false;

    for file in [".nvmrc", ".node-version"] {
        let path = root.join(file);
        if let Ok(content) = fs::read_to_string(&path) {
            let trimmed = content.trim();
            if !trimmed.is_empty() {
                reqs.push(ProjectEnvRequirement {
                    runtime: "node".to_string(),
                    version_constraint: Some(trimmed.to_string()),
                    source: file.to_string(),
                });
                has_node_req = true;
                break;
            }
        }
    }

    if let Some(engines) = pkg.and_then(|p| p.get("engines")).and_then(|e| e.as_object()) {
        for (rt, val) in engines {
            if let Some(constraint) = val.as_str() {
                let normalized_rt = rt.to_ascii_lowercase();
                if normalized_rt == "node" && has_node_req {
                    continue;
                }
                if matches!(normalized_rt.as_str(), "node" | "npm" | "pnpm" | "yarn" | "bun") {
                    reqs.push(ProjectEnvRequirement {
                        runtime: normalized_rt.clone(),
                        version_constraint: Some(constraint.trim().to_string()),
                        source: "package.json (engines)".to_string(),
                    });
                    if normalized_rt == "node" {
                        has_node_req = true;
                    }
                }
            }
        }
    }

    if !has_node_req && pkg.is_some() {
        reqs.push(ProjectEnvRequirement {
            runtime: "node".to_string(),
            version_constraint: None,
            source: "package.json".to_string(),
        });
    }

    reqs
}

fn parse_pyproject_python_req(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("requires-python") {
            if let Some((_, rhs)) = trimmed.split_once('=') {
                let cleaned = rhs.trim().trim_matches(|c| c == '"' || c == '\'');
                if !cleaned.is_empty() {
                    return Some(cleaned.to_string());
                }
            }
        }
    }
    None
}

fn push_unique_preset(
    list: &mut Vec<CommandPreset>,
    label: String,
    command: String,
    source: &str,
    port: Option<u16>,
) {
    if command.trim().is_empty() {
        return;
    }
    if !list.iter().any(|p| p.command == command) {
        list.push(CommandPreset {
            label,
            command,
            source: source.to_string(),
            port,
        });
    }
}

/// 静态分析本地项目文件夹，优先读取配置文件中的真实端口与脚本，返回开箱即用的初始建议
pub fn detect_project_config(root: &Path) -> DetectedProjectConfig {
    let dir_name = root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled Project")
        .to_string();

    let mut detected_files = Vec::new();
    for marker in [
        "package.json",
        "pnpm-lock.yaml",
        "package-lock.json",
        "yarn.lock",
        "bun.lock",
        "bun.lockb",
        "wrangler.toml",
        "wrangler.jsonc",
        "wrangler.json",
        "vite.config.ts",
        "vite.config.js",
        "vite.config.mjs",
        "next.config.mjs",
        "next.config.ts",
        "next.config.js",
        "nuxt.config.ts",
        "astro.config.mjs",
        "src-tauri/tauri.conf.json",
        ".nvmrc",
        ".node-version",
        ".env.local",
        ".env.development",
        ".env",
        "tsconfig.json",
        "pyproject.toml",
        "requirements.txt",
        "Cargo.toml",
        "index.html",
    ] {
        if root.join(marker).exists() {
            detected_files.push(marker.to_string());
        }
    }

    let env_file = detect_env_file(root);
    let pkg_path = root.join("package.json");
    if pkg_path.exists() {
        let pkg_val: Option<Value> = fs::read_to_string(&pkg_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());

        let name = pkg_val
            .as_ref()
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string())
            .unwrap_or_else(|| dir_name.clone());

        let pm = detect_package_manager(root, pkg_val.as_ref());
        let pm_ref = pm.as_deref().unwrap_or("npm");

        let mut tech_stack = Vec::new();
        let mut project_type = "node".to_string();
        let mut fallback_port: Option<u16> = Some(3000);
        let mut build_output_dir = "dist".to_string();

        if let Some(pkg) = pkg_val.as_ref() {
            let has_wrangler = has_dep(pkg, "wrangler")
                || root.join("wrangler.toml").exists()
                || root.join("wrangler.jsonc").exists()
                || root.join("wrangler.json").exists();

            if has_dep(pkg, "next") {
                project_type = "nextjs".to_string();
                tech_stack.push("Next.js".to_string());
                tech_stack.push("React".to_string());
                fallback_port = Some(3000);
                build_output_dir = ".next".to_string();
            } else if has_dep(pkg, "nuxt") {
                project_type = "nuxt".to_string();
                tech_stack.push("Nuxt".to_string());
                tech_stack.push("Vue".to_string());
                fallback_port = Some(3000);
                build_output_dir = ".output/public".to_string();
            } else if has_dep(pkg, "astro") {
                project_type = "vite".to_string();
                tech_stack.push("Astro".to_string());
                fallback_port = Some(4321);
                build_output_dir = "dist".to_string();
            } else if has_dep(pkg, "@sveltejs/kit") {
                project_type = "vite".to_string();
                tech_stack.push("SvelteKit".to_string());
                fallback_port = Some(5173);
                build_output_dir = "build".to_string();
            } else if has_dep(pkg, "@angular/core") {
                project_type = "typescript".to_string();
                tech_stack.push("Angular".to_string());
                fallback_port = Some(4200);
                build_output_dir = "dist".to_string();
            } else if has_dep(pkg, "vite") {
                project_type = if has_dep(pkg, "react") {
                    "react".to_string()
                } else if has_dep(pkg, "vue") {
                    "vue".to_string()
                } else {
                    "vite".to_string()
                };
                tech_stack.push("Vite".to_string());
                if has_dep(pkg, "react") {
                    tech_stack.push("React".to_string());
                }
                if has_dep(pkg, "vue") {
                    tech_stack.push("Vue".to_string());
                }
                fallback_port = Some(5173);
                build_output_dir = "dist".to_string();
            } else if has_wrangler {
                project_type = "node".to_string();
                tech_stack.push("Cloudflare Workers".to_string());
                fallback_port = Some(8787);
                build_output_dir = "dist".to_string();
            } else if has_dep(pkg, "react") {
                project_type = "react".to_string();
                tech_stack.push("React".to_string());
                fallback_port = Some(3000);
                build_output_dir = "build".to_string();
            } else if has_dep(pkg, "vue") {
                project_type = "vue".to_string();
                tech_stack.push("Vue".to_string());
                fallback_port = Some(8080);
                build_output_dir = "dist".to_string();
            } else if pm_ref == "bun" {
                project_type = "bun".to_string();
                tech_stack.push("Bun".to_string());
                fallback_port = Some(3000);
            } else {
                tech_stack.push("Node.js".to_string());
            }

            if has_wrangler && !tech_stack.iter().any(|t| t == "Cloudflare Workers") {
                tech_stack.push("Cloudflare Workers".to_string());
            }
            if root.join("src-tauri").join("tauri.conf.json").exists() {
                tech_stack.push("Tauri".to_string());
            }
            if has_dep(pkg, "typescript") || root.join("tsconfig.json").exists() {
                tech_stack.push("TypeScript".to_string());
                if project_type == "node" && tech_stack.len() == 2 {
                    project_type = "typescript".to_string();
                }
            }
            if has_dep(pkg, "tailwindcss") {
                tech_stack.push("Tailwind CSS".to_string());
            }
        }

        let scripts = pkg_val
            .as_ref()
            .and_then(|p| p.get("scripts"))
            .and_then(|s| s.as_object());

        // 优先匹配常见启动脚本；若均不存在，则回退匹配第一个非构建/测试类的自定义脚本（例如 `admin` / `web` / `server`）
        let primary_script_key: Option<String> = scripts.and_then(|s| {
            ["dev", "start", "serve", "tauri:dev", "admin", "web", "server", "api"]
                .into_iter()
                .find(|k| s.contains_key(*k))
                .map(|k| k.to_string())
                .or_else(|| {
                    s.keys()
                        .find(|k| !is_non_start_script(k))
                        .cloned()
                })
        });

        let primary_script_raw = primary_script_key
            .as_deref()
            .and_then(|k| scripts.and_then(|s| s.get(k)))
            .and_then(|v| v.as_str());

        let start_command = primary_script_key
            .as_deref()
            .map(|k| format_script_command(pm_ref, k))
            .unwrap_or_default();

        let build_command = scripts
            .and_then(|s| {
                ["build", "generate", "export", "tauri:build"]
                    .into_iter()
                    .find(|k| s.contains_key(*k))
                    .map(|k| format_script_command(pm_ref, k))
            })
            .unwrap_or_default();

        let (default_port, port_source) =
            match detect_port_from_configs(root, pkg_val.as_ref(), primary_script_raw) {
                Some((p, src)) => (Some(p), Some(src)),
                None => (fallback_port, Some("框架默认端口".to_string())),
            };

        let mut suggested_start_commands = Vec::new();
        let mut suggested_build_commands = Vec::new();

        // 将 package.json 中所有启动类与自定义脚本全部列入预设（包括 admin / web / server 等任意命名）
        if let Some(s) = scripts {
            // 先按常见优先序排入
            for k in ["dev", "start", "serve", "admin", "web", "server", "api", "preview", "tauri:dev"] {
                if let Some(raw) = s.get(k).and_then(|v| v.as_str()) {
                    let inferred = infer_port_for_script(root, raw, default_port);
                    push_unique_preset(
                        &mut suggested_start_commands,
                        format!("{} (package.json)", k),
                        format_script_command(pm_ref, k),
                        "package.json",
                        inferred,
                    );
                }
            }
            // 再将剩余的所有非构建/检查类脚本全部纳入，彻底避免遗漏自定义脚本名
            for (k, v) in s {
                if let Some(raw) = v.as_str() {
                    if is_build_script(k) {
                        push_unique_preset(
                            &mut suggested_build_commands,
                            format!("{} (package.json)", k),
                            format_script_command(pm_ref, k),
                            "package.json",
                            None,
                        );
                    } else if !is_non_start_script(k) {
                        let inferred = infer_port_for_script(root, raw, default_port);
                        push_unique_preset(
                            &mut suggested_start_commands,
                            format!("{} (package.json)", k),
                            format_script_command(pm_ref, k),
                            "package.json",
                            inferred,
                        );
                    }
                }
            }
        }

        push_unique_preset(
            &mut suggested_start_commands,
            format!("{} dev", pm_ref),
            format_script_command(pm_ref, "dev"),
            "preset",
            default_port,
        );
        push_unique_preset(
            &mut suggested_start_commands,
            format!("{} start", pm_ref),
            format_script_command(pm_ref, "start"),
            "preset",
            default_port,
        );

        let mut suggested_tasks = Vec::new();
        if !start_command.is_empty() {
            suggested_tasks.push(ProjectTaskInput {
                id: None,
                name: primary_script_key
                    .as_deref()
                    .filter(|k| *k != "dev")
                    .map(|k| k.to_string())
                    .unwrap_or_else(|| "Development".to_string()),
                task_type: "dev".to_string(),
                command: start_command.clone(),
                work_dir: Some(String::new()),
                port: default_port,
                env_vars: Some(BTreeMap::new()),
                env_file: Some(env_file.clone()),
                auto_open_browser: Some(false),
                sort_order: Some(0),
            });
        }
        if let Some(s) = scripts {
            if s.contains_key("preview") {
                suggested_tasks.push(ProjectTaskInput {
                    id: None,
                    name: "Production Preview".to_string(),
                    task_type: "preview".to_string(),
                    command: format_script_command(pm_ref, "preview"),
                    work_dir: Some(String::new()),
                    port: Some(4173),
                    env_vars: Some(BTreeMap::new()),
                    env_file: Some(env_file.clone()),
                    auto_open_browser: Some(false),
                    sort_order: Some(1),
                });
            } else if s.contains_key("start") && !start_command.ends_with("start") {
                suggested_tasks.push(ProjectTaskInput {
                    id: None,
                    name: "Production Start".to_string(),
                    task_type: "preview".to_string(),
                    command: format_script_command(pm_ref, "start"),
                    work_dir: Some(String::new()),
                    port: default_port,
                    env_vars: Some(BTreeMap::new()),
                    env_file: Some(env_file.clone()),
                    auto_open_browser: Some(false),
                    sort_order: Some(1),
                });
            }
        }

        let mut required_runtimes = parse_node_version_files(root, pkg_val.as_ref());
        if let Some(ref detected_pm) = pm {
            if !required_runtimes.iter().any(|r| &r.runtime == detected_pm) {
                required_runtimes.push(ProjectEnvRequirement {
                    runtime: detected_pm.clone(),
                    version_constraint: None,
                    source: "lockfile / package.json".to_string(),
                });
            }
        }

        let local_url = default_port
            .map(|p| format!("http://localhost:{}", p))
            .unwrap_or_default();

        let confidence_note = match (&default_port, &port_source) {
            (Some(p), Some(src)) => format!("已自动识别项目配置，端口 :{} 来源：{}。", p, src),
            _ => "已通过 package.json 与锁文件自动识别初始配置，可随时调整。".to_string(),
        };

        return DetectedProjectConfig {
            name,
            path: root.to_string_lossy().to_string(),
            project_type,
            tech_stack,
            package_manager: pm,
            start_command,
            build_command,
            build_output_dir,
            default_port,
            port_source,
            local_url,
            env_file,
            required_runtimes,
            suggested_tasks,
            suggested_start_commands,
            suggested_build_commands,
            detected_files,
            confidence_note,
        };
    }

    // Python 项目识别
    let pyproject = root.join("pyproject.toml");
    let requirements = root.join("requirements.txt");
    if pyproject.exists() || requirements.exists() {
        let pyproject_text = fs::read_to_string(&pyproject).unwrap_or_default();
        let req_text = fs::read_to_string(&requirements).unwrap_or_default();
        let combined = format!("{}\n{}", pyproject_text, req_text).to_ascii_lowercase();

        let mut reqs = Vec::new();
        let py_ver = parse_pyproject_python_req(&pyproject_text);
        reqs.push(ProjectEnvRequirement {
            runtime: "python".to_string(),
            version_constraint: py_ver,
            source: if pyproject.exists() {
                "pyproject.toml".to_string()
            } else {
                "requirements.txt".to_string()
            },
        });

        let mut tech_stack = vec!["Python".to_string()];
        let (detected_port, port_source) = match detect_port_from_configs(root, None, None) {
            Some((p, src)) => (Some(p), Some(src)),
            None => {
                if combined.contains("flask") {
                    (Some(5000), Some("Flask 默认端口".to_string()))
                } else {
                    (Some(8000), Some("Python 默认端口".to_string()))
                }
            }
        };
        let port_num = detected_port.unwrap_or(8000);

        let start_cmd = if root.join("manage.py").exists() || combined.contains("django") {
            tech_stack.push("Django".to_string());
            format!("python manage.py runserver {}", port_num)
        } else if combined.contains("fastapi") || combined.contains("uvicorn") {
            tech_stack.push("FastAPI".to_string());
            format!("uvicorn main:app --reload --port {}", port_num)
        } else if combined.contains("flask") {
            tech_stack.push("Flask".to_string());
            format!("flask run --port {}", port_num)
        } else if root.join("app.py").exists() {
            "python app.py".to_string()
        } else if root.join("main.py").exists() {
            "python main.py".to_string()
        } else {
            format!("python -m http.server {}", port_num)
        };

        let mut suggested_start_commands = Vec::new();
        push_unique_preset(
            &mut suggested_start_commands,
            "推荐启动命令".to_string(),
            start_cmd.clone(),
            "detected",
            Some(port_num),
        );
        push_unique_preset(
            &mut suggested_start_commands,
            "FastAPI (uvicorn)".to_string(),
            format!("uvicorn main:app --reload --port {}", port_num),
            "preset",
            Some(port_num),
        );
        push_unique_preset(
            &mut suggested_start_commands,
            "Django runserver".to_string(),
            format!("python manage.py runserver {}", port_num),
            "preset",
            Some(port_num),
        );
        push_unique_preset(
            &mut suggested_start_commands,
            "Python HTTP Server".to_string(),
            format!("python -m http.server {}", port_num),
            "preset",
            Some(port_num),
        );

        let local_url = format!("http://localhost:{}", port_num);
        return DetectedProjectConfig {
            name: dir_name,
            path: root.to_string_lossy().to_string(),
            project_type: "python".to_string(),
            tech_stack,
            package_manager: Some(if root.join("uv.lock").exists() {
                "uv".to_string()
            } else {
                "pip".to_string()
            }),
            start_command: start_cmd.clone(),
            build_command: String::new(),
            build_output_dir: "dist".to_string(),
            default_port: Some(port_num),
            port_source: port_source.clone(),
            local_url,
            env_file,
            required_runtimes: reqs,
            suggested_tasks: vec![ProjectTaskInput {
                id: None,
                name: "Development".to_string(),
                task_type: "dev".to_string(),
                command: start_cmd,
                work_dir: Some(String::new()),
                port: Some(port_num),
                env_vars: Some(BTreeMap::new()),
                env_file: Some(String::new()),
                auto_open_browser: Some(false),
                sort_order: Some(0),
            }],
            suggested_start_commands,
            suggested_build_commands: Vec::new(),
            detected_files,
            confidence_note: format!(
                "已识别为 Python 项目，端口 :{} 来源：{}。",
                port_num,
                port_source.unwrap_or_else(|| "默认".to_string())
            ),
        };
    }

    // 静态 HTML 项目识别
    if root.join("index.html").exists() {
        let (port_num, port_source) = match detect_port_from_configs(root, None, None) {
            Some((p, src)) => (p, Some(src)),
            None => (4173, Some("静态服务默认端口".to_string())),
        };
        let start_cmd = format!("npx --yes serve -l {} .", port_num);
        let mut suggested_start_commands = Vec::new();
        push_unique_preset(
            &mut suggested_start_commands,
            "Node serve (静态服务)".to_string(),
            start_cmd.clone(),
            "preset",
            Some(port_num),
        );
        push_unique_preset(
            &mut suggested_start_commands,
            "Python http.server".to_string(),
            format!("python -m http.server {}", port_num),
            "preset",
            Some(port_num),
        );

        return DetectedProjectConfig {
            name: dir_name,
            path: root.to_string_lossy().to_string(),
            project_type: "static".to_string(),
            tech_stack: vec!["HTML".to_string(), "Static".to_string()],
            package_manager: None,
            start_command: start_cmd.clone(),
            build_command: String::new(),
            build_output_dir: ".".to_string(),
            default_port: Some(port_num),
            port_source,
            local_url: format!("http://localhost:{}", port_num),
            env_file,
            required_runtimes: Vec::new(),
            suggested_tasks: vec![ProjectTaskInput {
                id: None,
                name: "Static Preview".to_string(),
                task_type: "preview".to_string(),
                command: start_cmd,
                work_dir: Some(String::new()),
                port: Some(port_num),
                env_vars: Some(BTreeMap::new()),
                env_file: Some(String::new()),
                auto_open_browser: Some(true),
                sort_order: Some(0),
            }],
            suggested_start_commands,
            suggested_build_commands: Vec::new(),
            detected_files,
            confidence_note: "已识别为静态 HTML 站点，内置多种通用静态服务启动预设。".to_string(),
        };
    }

    // 其他自定义项目
    let mut tech_stack = Vec::new();
    let mut start_command = String::new();
    let mut build_command = String::new();
    let mut build_output_dir = "dist".to_string();
    let (default_port, port_source) = match detect_port_from_configs(root, None, None) {
        Some((p, src)) => (Some(p), Some(src)),
        None => (None, None),
    };
    if root.join("Cargo.toml").exists() {
        tech_stack.push("Rust".to_string());
        start_command = "cargo run".to_string();
        build_command = "cargo build --release".to_string();
        build_output_dir = "target/release".to_string();
    }

    DetectedProjectConfig {
        name: dir_name,
        path: root.to_string_lossy().to_string(),
        project_type: "custom".to_string(),
        tech_stack,
        package_manager: None,
        start_command,
        build_command,
        build_output_dir,
        default_port,
        port_source,
        local_url: default_port
            .map(|p| format!("http://localhost:{}", p))
            .unwrap_or_default(),
        env_file,
        required_runtimes: Vec::new(),
        suggested_tasks: Vec::new(),
        suggested_start_commands: Vec::new(),
        suggested_build_commands: Vec::new(),
        detected_files,
        confidence_note: "未检测到常见 Web 配置文件，可从通用命令预设中快速选择或自定义命令。".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_port_from_vite_config() {
        let cfg = r#"
        export default defineConfig({
          server: {
            host: true,
            port: 1420,
            strictPort: true,
          },
          preview: {
            port: 4173
          }
        });
        "#;
        assert_eq!(extract_port_from_js_config(cfg, &["server"]), Some(1420));
    }

    #[test]
    fn test_extract_port_from_scripts() {
        assert_eq!(extract_port_from_command("next dev -p 3008"), Some(3008));
        assert_eq!(extract_port_from_command("vite --port=5188 --host"), Some(5188));
        assert_eq!(extract_port_from_command("PORT=4040 node index.js"), Some(4040));
        assert_eq!(extract_port_from_command("python manage.py runserver 0.0.0.0:8088"), Some(8088));
    }

    #[test]
    fn test_extract_wrangler_port() {
        let toml = "[dev]\nport = 8787\n";
        assert_eq!(extract_port_from_wrangler_toml(toml), Some(8787));
        assert_eq!(
            infer_port_from_script_tool("wrangler dev --local").map(|x| x.0),
            Some(8787)
        );
    }
}
