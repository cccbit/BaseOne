use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::process::{Command as StdCommand, Stdio};
use std::time::{Duration, Instant};

use tokio::process::Command as TokioCommand;

use super::SpawnedProcess;
use crate::models::{PortProcessInfo, PortStatus};

#[derive(Clone)]
pub struct PlatformProcessGuard {
    pub pid: u32,
    pub pgid: i32,
}

pub fn spawn_command(
    command: &str,
    work_dir: &Path,
    env_vars: &BTreeMap<String, String>,
) -> Result<SpawnedProcess, String> {
    let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".to_string());
    let mut cmd = TokioCommand::new(&shell);
    cmd.args(["-lc", command])
        .current_dir(work_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    for (k, v) in env_vars {
        cmd.env(k, v);
    }

    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("macOS 启动进程失败: {}", e))?;
    let pid = child.id().ok_or_else(|| "无法获取子进程 PID".to_string())?;

    Ok(SpawnedProcess {
        child,
        pid,
        guard: PlatformProcessGuard {
            pid,
            pgid: pid as i32,
        },
    })
}

pub async fn terminate_process_tree(
    guard: &PlatformProcessGuard,
    graceful_timeout_ms: u64,
) -> Result<(), String> {
    let pgid = guard.pgid;
    unsafe {
        libc::kill(-pgid, libc::SIGTERM);
    }

    let deadline = Instant::now() + Duration::from_millis(graceful_timeout_ms.clamp(200, 3000));
    while Instant::now() < deadline {
        if !is_process_alive(guard.pid) {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }

    unsafe {
        libc::kill(-pgid, libc::SIGKILL);
    }
    Ok(())
}

pub fn is_process_alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

pub fn inspect_port(port: u16, managed_pids: &HashSet<u32>) -> PortStatus {
    let mut processes = Vec::new();
    let mut seen_pids = HashSet::new();

    if let Ok(out) = StdCommand::new("lsof")
        .args(["-nP", &format!("-iTCP:{}", port), "-sTCP:LISTEN"])
        .output()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        for line in stdout.lines().skip(1) {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 9 {
                if let Ok(pid) = cols[1].parse::<u32>() {
                    if seen_pids.insert(pid) {
                        processes.push(PortProcessInfo {
                            pid,
                            process_name: cols[0].to_string(),
                            address: cols[8].to_string(),
                            managed_by_baseone: managed_pids.contains(&pid),
                        });
                    }
                }
            }
        }
    }

    PortStatus {
        port,
        in_use: !processes.is_empty(),
        processes,
    }
}

pub fn find_executables(name: &str) -> Vec<String> {
    let mut paths = Vec::new();
    if let Ok(out) = StdCommand::new("which").args(["-a", name]).output() {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let p = line.trim();
                if !p.is_empty() && !paths.contains(&p.to_string()) {
                    paths.push(p.to_string());
                }
            }
        }
    }
    paths
}

pub fn run_probe_command(executable: &str, args: &[&str]) -> Result<String, String> {
    let out = StdCommand::new(executable)
        .args(args)
        .output()
        .map_err(|e| format!("执行检测命令失败: {}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(if stdout.is_empty() { stderr } else { stdout })
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub fn open_in_file_manager(path: &Path) -> Result<(), String> {
    StdCommand::new("open")
        .arg(path)
        .spawn()
        .map_err(|e| format!("打开 Finder 失败: {}", e))?;
    Ok(())
}

pub fn open_in_editor(editor: &str, path: &Path) -> Result<(), String> {
    let ed = if editor.trim().is_empty() {
        "code"
    } else {
        editor.trim()
    };
    if StdCommand::new(ed).arg(path).spawn().is_ok() {
        return Ok(());
    }
    StdCommand::new("open")
        .args(["-a", ed])
        .arg(path)
        .spawn()
        .map_err(|e| format!("启动编辑器 {} 失败: {}", ed, e))?;
    Ok(())
}

pub fn open_url_in_browser(url: &str, browser_override: Option<&str>) -> Result<(), String> {
    let trimmed_url = url.trim();
    if !(trimmed_url.starts_with("http://") || trimmed_url.starts_with("https://")) {
        return Err("仅允许打开 http:// 或 https:// 本地链接".to_string());
    }
    if let Some(browser) = browser_override.filter(|b| !b.trim().is_empty()) {
        StdCommand::new("open")
            .args(["-a", browser.trim(), trimmed_url])
            .spawn()
            .map_err(|e| format!("使用浏览器 {} 打开失败: {}", browser, e))?;
    } else {
        StdCommand::new("open")
            .arg(trimmed_url)
            .spawn()
            .map_err(|e| format!("打开默认浏览器失败: {}", e))?;
    }
    Ok(())
}
