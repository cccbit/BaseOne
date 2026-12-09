use std::collections::HashSet;
use std::path::Path;

use walkdir::WalkDir;

use crate::adapters::project::detect_project_config;
use crate::core::database::Database;
use crate::models::{DetectedProjectConfig, Project, ProjectInput, ScannedProjectCandidate};
use crate::utils::security::validate_existing_directory;

const IGNORED_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    ".next",
    ".nuxt",
    "dist",
    "build",
    "out",
    "target",
    ".venv",
    "venv",
    "__pycache__",
    ".idea",
    ".vscode",
    ".turbo",
    ".cache",
];

fn is_project_root(dir: &Path) -> bool {
    dir.join("package.json").exists()
        || dir.join("pyproject.toml").exists()
        || dir.join("requirements.txt").exists()
        || dir.join("Cargo.toml").exists()
        || dir.join("index.html").exists()
}

pub fn inspect_directory(path: &str) -> Result<DetectedProjectConfig, String> {
    let dir = validate_existing_directory(path)?;
    Ok(detect_project_config(&dir))
}

/// 扫描指定目录中的本地项目（受最大深度限制，跳过重型依赖目录，且绝不执行项目内脚本）
pub fn scan_directory_for_projects(
    db: &Database,
    root_path: &str,
    max_depth: usize,
) -> Result<Vec<ScannedProjectCandidate>, String> {
    let root = validate_existing_directory(root_path)?;
    let existing_projects = db.list_projects()?;
    let existing_paths: HashSet<String> = existing_projects
        .into_iter()
        .map(|p| normalize_compare_path(&p.path))
        .collect();

    let mut candidates = Vec::new();
    let mut visited_roots: Vec<std::path::PathBuf> = Vec::new();
    let depth = max_depth.clamp(1, 4);

    let mut walker = WalkDir::new(&root).max_depth(depth).into_iter();
    while let Some(entry_res) = walker.next() {
        let Ok(entry) = entry_res else {
            continue;
        };
        if !entry.file_type().is_dir() {
            continue;
        }
        let path = entry.path();
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if IGNORED_DIRS.contains(&name) || (name.starts_with('.') && path != root) {
                walker.skip_current_dir();
                continue;
            }
        }

        // 如果已经在已发现的项目根目录下，跳过子目录避免重复扫描
        if visited_roots.iter().any(|r| path.starts_with(r) && path != r) {
            walker.skip_current_dir();
            continue;
        }

        if is_project_root(path) {
            let detected = detect_project_config(path);
            let norm = normalize_compare_path(&detected.path);
            candidates.push(ScannedProjectCandidate {
                name: detected.name,
                path: detected.path,
                project_type: detected.project_type,
                tech_stack: detected.tech_stack,
                package_manager: detected.package_manager,
                already_added: existing_paths.contains(&norm),
            });
            visited_roots.push(path.to_path_buf());
            walker.skip_current_dir();
        }
    }

    Ok(candidates)
}

fn normalize_compare_path(p: &str) -> String {
    let normalized = p.replace('\\', "/").trim_end_matches('/').to_string();
    if cfg!(target_os = "windows") {
        normalized.to_ascii_lowercase()
    } else {
        normalized
    }
}

pub fn create_project_validated(db: &Database, input: &ProjectInput) -> Result<Project, String> {
    if input.name.trim().is_empty() {
        return Err("项目名称不能为空".to_string());
    }
    validate_existing_directory(&input.path)?;
    db.create_project(input)
}

pub fn update_project_validated(
    db: &Database,
    project_id: &str,
    input: &ProjectInput,
) -> Result<Project, String> {
    if input.name.trim().is_empty() {
        return Err("项目名称不能为空".to_string());
    }
    validate_existing_directory(&input.path)?;
    db.update_project(project_id, input)
}

pub fn relocate_project_validated(
    db: &Database,
    project_id: &str,
    new_path: &str,
) -> Result<Project, String> {
    validate_existing_directory(new_path)?;
    db.relocate_project(project_id, new_path)
}
