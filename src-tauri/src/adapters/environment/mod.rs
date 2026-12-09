use crate::models::{EnvironmentInfo, EnvironmentInstallGuide};
use crate::platform;

struct EnvSpec {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    phase: u8,
    executables: &'static [&'static str],
    version_args: &'static [&'static str],
}

const ENV_SPECS: &[EnvSpec] = &[
    EnvSpec {
        id: "node",
        name: "Node.js",
        category: "runtime",
        phase: 1,
        executables: &["node"],
        version_args: &["--version"],
    },
    EnvSpec {
        id: "npm",
        name: "npm",
        category: "package-manager",
        phase: 1,
        executables: &["npm"],
        version_args: &["--version"],
    },
    EnvSpec {
        id: "pnpm",
        name: "pnpm",
        category: "package-manager",
        phase: 1,
        executables: &["pnpm"],
        version_args: &["--version"],
    },
    EnvSpec {
        id: "yarn",
        name: "Yarn",
        category: "package-manager",
        phase: 1,
        executables: &["yarn"],
        version_args: &["--version"],
    },
    EnvSpec {
        id: "bun",
        name: "Bun",
        category: "runtime",
        phase: 1,
        executables: &["bun"],
        version_args: &["--version"],
    },
    EnvSpec {
        id: "git",
        name: "Git",
        category: "tool",
        phase: 1,
        executables: &["git"],
        version_args: &["--version"],
    },
    EnvSpec {
        id: "python",
        name: "Python",
        category: "runtime",
        phase: 2,
        executables: &["python3", "python"],
        version_args: &["--version"],
    },
    EnvSpec {
        id: "java",
        name: "Java JDK",
        category: "runtime",
        phase: 2,
        executables: &["java"],
        version_args: &["-version"],
    },
];

pub fn get_install_guide(env_id: &str) -> EnvironmentInstallGuide {
    let os = std::env::consts::OS;
    match env_id {
        "node" => EnvironmentInstallGuide {
            recommended_version: "v22 LTS (或 v20 LTS)".to_string(),
            official_url: "https://nodejs.org/en/download".to_string(),
            install_source: "Node.js 官方网站 / nvm / fnm".to_string(),
            platform_note: match os {
                "windows" => "推荐使用官方 MSI 安装包或 winget / fnm 进行多版本管理，可自定义安装目录。".to_string(),
                "macos" => "推荐使用官方 pkg 安装包或 Homebrew / fnm 安装，原生支持 Apple Silicon 与 Intel。".to_string(),
                _ => "推荐使用 fnm / nvm 或发行版官方仓库安装，避免直接覆写系统 Node。".to_string(),
            },
            suggested_command: match os {
                "windows" => Some("winget install OpenJS.NodeJS.LTS".to_string()),
                "macos" => Some("brew install node@22".to_string()),
                _ => Some("curl -fsSL https://fnm.vercel.app/install | bash && fnm install --lts".to_string()),
            },
            requires_admin: os == "windows",
            auto_install_supported: false,
            operation_plan: vec![
                "打开官方下载页或使用包管理器下载 Node.js LTS 安装程序".to_string(),
                "保持现有环境不被静默覆盖，由用户确认安装目录".to_string(),
                "安装完成后点击 BaseOne 的「重新检测」刷新版本与 PATH 状态".to_string(),
            ],
        },
        "npm" => EnvironmentInstallGuide {
            recommended_version: "随 Node.js LTS 内置 (npm 10/11)".to_string(),
            official_url: "https://docs.npmjs.com/downloading-and-installing-node-js-and-npm".to_string(),
            install_source: "随 Node.js 官方发行版附带".to_string(),
            platform_note: "npm 随 Node.js 自动安装，无需单独下载。".to_string(),
            suggested_command: Some("npm install -g npm@latest".to_string()),
            requires_admin: false,
            auto_install_supported: false,
            operation_plan: vec![
                "先确认 Node.js 已正确安装并在 PATH 中可见".to_string(),
                "如需升级 npm，可在终端确认后执行 npm install -g npm@latest".to_string(),
            ],
        },
        "pnpm" => EnvironmentInstallGuide {
            recommended_version: "v10.x".to_string(),
            official_url: "https://pnpm.io/installation".to_string(),
            install_source: "pnpm 官方 / Corepack".to_string(),
            platform_note: "可通过 Corepack 或官方脚本安装，不会修改系统已有 Node.js。".to_string(),
            suggested_command: Some("corepack enable && corepack prepare pnpm@latest --activate".to_string()),
            requires_admin: false,
            auto_install_supported: false,
            operation_plan: vec![
                "确认已安装 Node.js（内置 Corepack）".to_string(),
                "启用 Corepack 并激活 pnpm 最新稳定版".to_string(),
                "回到 BaseOne 点击「重新检测」验证可执行路径".to_string(),
            ],
        },
        "yarn" => EnvironmentInstallGuide {
            recommended_version: "v4.x (或 v1.22 Classic)".to_string(),
            official_url: "https://yarnpkg.com/getting-started/install".to_string(),
            install_source: "Yarn 官方 / Corepack".to_string(),
            platform_note: "Yarn 官方推荐使用 Node.js 内置的 Corepack 启用。".to_string(),
            suggested_command: Some("corepack enable && corepack prepare yarn@stable --activate".to_string()),
            requires_admin: false,
            auto_install_supported: false,
            operation_plan: vec![
                "确认已安装 Node.js".to_string(),
                "通过 Corepack 激活 Yarn".to_string(),
                "在 BaseOne 中重新检测环境状态".to_string(),
            ],
        },
        "bun" => EnvironmentInstallGuide {
            recommended_version: "v1.2+".to_string(),
            official_url: "https://bun.sh/docs/installation".to_string(),
            install_source: "Bun 官方网站".to_string(),
            platform_note: match os {
                "windows" => "Windows 10/11 可通过官方 PowerShell 脚本安装至用户目录，无需管理员权限。".to_string(),
                _ => "macOS/Linux 可通过官方安装脚本或 Homebrew 安装至用户目录。".to_string(),
            },
            suggested_command: match os {
                "windows" => Some("powershell -c \"irm bun.sh/install.ps1 | iex\"".to_string()),
                _ => Some("curl -fsSL https://bun.sh/install | bash".to_string()),
            },
            requires_admin: false,
            auto_install_supported: false,
            operation_plan: vec![
                "从 bun.sh 官方源下载对应架构的二进制文件".to_string(),
                "仅安装至用户主目录 ~/.bun，不修改系统级文件".to_string(),
                "完成后在 BaseOne 中重新检测".to_string(),
            ],
        },
        "git" => EnvironmentInstallGuide {
            recommended_version: "v2.45+".to_string(),
            official_url: "https://git-scm.com/downloads".to_string(),
            install_source: "Git 官方网站".to_string(),
            platform_note: match os {
                "windows" => "推荐使用 Git for Windows 官方安装程序或 winget。".to_string(),
                "macos" => "可运行 xcode-select --install 或通过 Homebrew 安装。".to_string(),
                _ => "使用系统包管理器（apt/dnf/pacman）安装 git。".to_string(),
            },
            suggested_command: match os {
                "windows" => Some("winget install --id Git.Git -e --source winget".to_string()),
                "macos" => Some("xcode-select --install".to_string()),
                _ => Some("sudo apt install git".to_string()),
            },
            requires_admin: os != "macos",
            auto_install_supported: false,
            operation_plan: vec![
                "从 git-scm.com 下载官方安装包或使用系统包管理器".to_string(),
                "安装时确认勾选将 Git 添加到 PATH".to_string(),
                "完成后重新检测 Git 状态".to_string(),
            ],
        },
        "python" => EnvironmentInstallGuide {
            recommended_version: "Python 3.12 / 3.13".to_string(),
            official_url: "https://www.python.org/downloads/".to_string(),
            install_source: "Python.org 官方网站 / uv".to_string(),
            platform_note: "推荐使用 Python 官方安装程序或 uv 管理独立版本，避免污染系统 Python。".to_string(),
            suggested_command: match os {
                "windows" => Some("winget install Python.Python.3.12".to_string()),
                "macos" => Some("brew install python@3.12".to_string()),
                _ => Some("sudo apt install python3 python3-venv".to_string()),
            },
            requires_admin: os == "linux",
            auto_install_supported: false,
            operation_plan: vec![
                "从 python.org 下载对应平台安装包".to_string(),
                "Windows 安装时注意勾选 Add python.exe to PATH".to_string(),
                "回到 BaseOne 点击重新检测".to_string(),
            ],
        },
        "java" => EnvironmentInstallGuide {
            recommended_version: "Eclipse Temurin JDK 21 LTS".to_string(),
            official_url: "https://adoptium.net/temurin/releases/".to_string(),
            install_source: "Eclipse Adoptium (Temurin) 官方".to_string(),
            platform_note: "建议安装 LTS 版本（JDK 17 或 21）并正确配置 JAVA_HOME。".to_string(),
            suggested_command: match os {
                "windows" => Some("winget install EclipseAdoptium.Temurin.21.JDK".to_string()),
                "macos" => Some("brew install --cask temurin@21".to_string()),
                _ => Some("sudo apt install temurin-21-jdk".to_string()),
            },
            requires_admin: true,
            auto_install_supported: false,
            operation_plan: vec![
                "前往 Adoptium 官网下载适合系统的 Temurin JDK LTS".to_string(),
                "按需设置 JAVA_HOME 环境变量并保留既有版本".to_string(),
                "重新检测验证 java -version 输出".to_string(),
            ],
        },
        _ => EnvironmentInstallGuide {
            recommended_version: "最新稳定版".to_string(),
            official_url: "https://github.com".to_string(),
            install_source: "官方发行渠道".to_string(),
            platform_note: "请参考官方文档完成安装。".to_string(),
            suggested_command: None,
            requires_admin: false,
            auto_install_supported: false,
            operation_plan: vec!["请前往官方网站下载安装后重新检测。".to_string()],
        },
    }
}

/// 从版本命令输出中提取规范化版本号字符串
fn parse_version_output(env_id: &str, raw: &str) -> String {
    let first_line = raw.lines().next().unwrap_or(raw).trim();
    match env_id {
        "node" | "bun" => first_line.trim_start_matches('v').to_string(),
        "git" => first_line
            .strip_prefix("git version ")
            .unwrap_or(first_line)
            .split_whitespace()
            .next()
            .unwrap_or(first_line)
            .to_string(),
        "python" => first_line
            .strip_prefix("Python ")
            .unwrap_or(first_line)
            .trim()
            .to_string(),
        "java" => {
            if let Some(start) = first_line.find('"') {
                let rest = &first_line[start + 1..];
                if let Some(end) = rest.find('"') {
                    return rest[..end].to_string();
                }
            }
            first_line.to_string()
        }
        _ => first_line.trim_start_matches('v').to_string(),
    }
}

fn detect_single_environment(spec: &EnvSpec) -> EnvironmentInfo {
    let checked_at = chrono::Utc::now().to_rfc3339();
    let mut detected_paths = Vec::new();
    let mut chosen_exec: Option<String> = None;

    for exe in spec.executables {
        let found = platform::find_executables(exe);
        for p in found {
            // 过滤 Windows 上 Microsoft Store 的空 python.exe 占位符
            if spec.id == "python" && p.to_ascii_lowercase().contains("windowsapps") {
                continue;
            }
            if !detected_paths
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(&p))
            {
                detected_paths.push(p);
            }
        }
        if chosen_exec.is_none() && !detected_paths.is_empty() {
            chosen_exec = Some(detected_paths[0].clone());
        }
    }

    let path_configured = !detected_paths.is_empty();
    let multiple_versions = detected_paths.len() > 1;

    let (installed, healthy, version, details) = if let Some(ref exe_path) = chosen_exec {
        match platform::run_probe_command(exe_path, spec.version_args) {
            Ok(out) => {
                let ver = parse_version_output(spec.id, &out);
                let detail = if multiple_versions {
                    format!(
                        "运行正常，检测到 {} 个可执行路径（默认使用第一个）",
                        detected_paths.len()
                    )
                } else {
                    "运行正常，PATH 配置正确".to_string()
                };
                (true, true, Some(ver), detail)
            }
            Err(err) => (
                true,
                false,
                None,
                format!("已找到可执行文件，但版本检测异常: {}", err),
            ),
        }
    } else {
        (
            false,
            false,
            None,
            "未在系统 PATH 中检测到该环境".to_string(),
        )
    };

    EnvironmentInfo {
        id: spec.id.to_string(),
        name: spec.name.to_string(),
        category: spec.category.to_string(),
        phase: spec.phase,
        installed,
        version,
        executable_path: chosen_exec,
        healthy,
        multiple_versions,
        detected_paths,
        path_configured,
        details,
        checked_at,
        install_guide: get_install_guide(spec.id),
    }
}

/// 并发检测所有支持的本地开发环境（按需调用，不常驻轮询）
pub fn detect_all_environments() -> Vec<EnvironmentInfo> {
    let handles: Vec<_> = ENV_SPECS
        .iter()
        .map(|spec| std::thread::spawn(move || detect_single_environment(spec)))
        .collect();

    handles
        .into_iter()
        .filter_map(|h| h.join().ok())
        .collect()
}
