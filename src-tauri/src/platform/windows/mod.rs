use std::collections::{BTreeMap, HashSet};
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command as StdCommand, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::process::Command as TokioCommand;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_ALL_ACCESS, PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::SpawnedProcess;
use crate::models::{PortProcessInfo, PortStatus};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct JobHandleInner {
    handle: isize,
}

impl Drop for JobHandleInner {
    fn drop(&mut self) {
        if self.handle != 0 {
            unsafe {
                let _ = CloseHandle(self.handle as HANDLE);
            }
            self.handle = 0;
        }
    }
}

/// Windows 平台进程树守护：持有 Win32 Job Object 句柄与主进程 PID
/// 当显式终止或对象释放时，确保整个进程树被彻底清理
#[derive(Clone)]
pub struct PlatformProcessGuard {
    pub pid: u32,
    job: Arc<Mutex<Option<JobHandleInner>>>,
}

impl PlatformProcessGuard {
    pub fn terminate_job_immediately(&self) {
        if let Ok(guard) = self.job.lock() {
            if let Some(inner) = guard.as_ref() {
                if inner.handle != 0 {
                    unsafe {
                        let _ = TerminateJobObject(inner.handle as HANDLE, 1);
                    }
                }
            }
        }
    }
}

fn create_and_assign_job(pid: u32) -> Option<JobHandleInner> {
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }

        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

        let ok = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if ok == 0 {
            let _ = CloseHandle(job);
            return None;
        }

        let proc_handle = OpenProcess(PROCESS_ALL_ACCESS, 0, pid);
        if proc_handle.is_null() {
            let _ = CloseHandle(job);
            return None;
        }

        let assigned = AssignProcessToJobObject(job, proc_handle);
        let _ = CloseHandle(proc_handle);
        if assigned == 0 {
            let _ = CloseHandle(job);
            return None;
        }

        Some(JobHandleInner {
            handle: job as isize,
        })
    }
}

pub fn spawn_command(
    command: &str,
    work_dir: &Path,
    env_vars: &BTreeMap<String, String>,
) -> Result<SpawnedProcess, String> {
    let mut cmd = TokioCommand::new("cmd.exe");
    cmd.raw_arg("/C")
        .raw_arg(command)
        .current_dir(work_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);

    for (k, v) in env_vars {
        cmd.env(k, v);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("Windows 启动进程失败: {}", e))?;

    let pid = child.id().ok_or_else(|| "无法获取子进程 PID".to_string())?;
    let job = create_and_assign_job(pid);

    Ok(SpawnedProcess {
        child,
        pid,
        guard: PlatformProcessGuard {
            pid,
            job: Arc::new(Mutex::new(job)),
        },
    })
}

pub async fn terminate_process_tree(
    guard: &PlatformProcessGuard,
    _graceful_timeout_ms: u64,
) -> Result<(), String> {
    let pid = guard.pid;

    // 无窗口后台子进程树（CREATE_NO_WINDOW）无法响应不带 /F 的 WM_CLOSE，
    // 直接通过 Win32 Job Object 原子级终结整个进程树（毫秒级响应，不误杀无关进程）
    let terminated_by_job = {
        if let Ok(job_guard) = guard.job.lock() {
            if let Some(inner) = job_guard.as_ref() {
                if inner.handle != 0 {
                    unsafe { TerminateJobObject(inner.handle as HANDLE, 0) != 0 }
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            false
        }
    };

    if terminated_by_job {
        // 快速等待内核完成句柄回收（通常 < 15ms）
        let deadline = Instant::now() + Duration::from_millis(300);
        while Instant::now() < deadline {
            if !is_process_alive(pid) {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    }

    // 兜底：若系统嵌套限制导致未绑定 Job 或仍有残留进程，使用异步 taskkill /F /T 清理
    if is_process_alive(pid) {
        let _ = tokio::task::spawn_blocking(move || {
            StdCommand::new("taskkill")
                .args(["/F", "/PID", &pid.to_string(), "/T"])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
        })
        .await;
    }

    Ok(())
}

pub fn is_process_alive(pid: u32) -> bool {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut exit_code: u32 = 0;
        let ok = GetExitCodeProcess(handle, &mut exit_code);
        let _ = CloseHandle(handle);
        ok != 0 && exit_code == STILL_ACTIVE as u32
    }
}

fn get_process_name_by_pid(pid: u32) -> String {
    let output = StdCommand::new("tasklist")
        .args(["/FI", &format!("PID eq {}", pid), "/FO", "CSV", "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    if let Ok(out) = output {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('"') {
                if let Some(first_col) = trimmed.split("\",\"").next() {
                    return first_col.trim_matches('"').to_string();
                }
            }
        }
    }
    "unknown".to_string()
}

pub fn inspect_port(port: u16, managed_pids: &HashSet<u32>) -> PortStatus {
    let mut processes = Vec::new();
    let mut seen_pids = HashSet::new();

    if let Ok(out) = StdCommand::new("netstat")
        .args(["-ano", "-p", "TCP"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let port_suffix = format!(":{}", port);
        for line in stdout.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 5 && cols[0].eq_ignore_ascii_case("TCP") {
                let local_addr = cols[1];
                let state = cols[3];
                if state.eq_ignore_ascii_case("LISTENING") && local_addr.ends_with(&port_suffix) {
                    if let Ok(pid) = cols[4].parse::<u32>() {
                        if seen_pids.insert(pid) {
                            processes.push(PortProcessInfo {
                                pid,
                                process_name: get_process_name_by_pid(pid),
                                address: local_addr.to_string(),
                                managed_by_baseone: managed_pids.contains(&pid),
                            });
                        }
                    }
                }
            }
        }
    }

    // 同时检查 IPv6 监听
    if let Ok(out) = StdCommand::new("netstat")
        .args(["-ano", "-p", "TCPv6"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let port_suffix = format!(":{}", port);
        for line in stdout.lines() {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 5 && cols[0].eq_ignore_ascii_case("TCP") {
                let local_addr = cols[1];
                let state = cols[3];
                if state.eq_ignore_ascii_case("LISTENING") && local_addr.ends_with(&port_suffix) {
                    if let Ok(pid) = cols[4].parse::<u32>() {
                        if seen_pids.insert(pid) {
                            processes.push(PortProcessInfo {
                                pid,
                                process_name: get_process_name_by_pid(pid),
                                address: local_addr.to_string(),
                                managed_by_baseone: managed_pids.contains(&pid),
                            });
                        }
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

fn windows_exec_priority(path: &str) -> Option<u8> {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".exe") {
        Some(0)
    } else if lower.ends_with(".cmd") {
        Some(1)
    } else if lower.ends_with(".bat") {
        Some(2)
    } else if lower.ends_with(".com") {
        Some(3)
    } else {
        // 忽略 Windows 上无扩展名的 POSIX shell shim（例如 nodejs\npm、pnpm）
        None
    }
}

pub fn find_executables(name: &str) -> Vec<String> {
    let output = StdCommand::new("where.exe")
        .arg(name)
        .creation_flags(CREATE_NO_WINDOW)
        .output();

    let mut ranked: Vec<(u8, String)> = Vec::new();
    let mut seen_dirs: HashSet<String> = HashSet::new();

    if let Ok(out) = output {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                let p = line.trim();
                if p.is_empty() {
                    continue;
                }
                if let Some(prio) = windows_exec_priority(p) {
                    ranked.push((prio, p.to_string()));
                }
            }
        }
    }

    ranked.sort_by_key(|(prio, _)| *prio);

    let mut paths = Vec::new();
    for (_, p) in ranked {
        // 同一目录下若有多个包装器（如 foo.cmd + foo.exe），去重以避免误报多版本
        let parent_key = Path::new(&p)
            .parent()
            .map(|d| d.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if seen_dirs.insert(parent_key) {
            paths.push(p);
        }
    }
    paths
}

pub fn run_probe_command(executable: &str, args: &[&str]) -> Result<String, String> {
    // Windows 上 .cmd/.bat 需要经由 cmd /C 执行，.exe 可直接运行
    let lower = executable.to_ascii_lowercase();
    let output = if lower.ends_with(".cmd") || lower.ends_with(".bat") || !executable.contains('\\') {
        let mut cmd = StdCommand::new("cmd.exe");
        cmd.arg("/C").arg(executable).args(args);
        cmd.creation_flags(CREATE_NO_WINDOW).output()
    } else {
        StdCommand::new(executable)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
    };

    let out = output.map_err(|e| format!("执行检测命令失败: {}", e))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(if stdout.is_empty() { stderr } else { stdout })
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub fn open_in_file_manager(path: &Path) -> Result<(), String> {
    StdCommand::new("explorer.exe")
        .arg(path)
        .spawn()
        .map_err(|e| format!("打开资源管理器失败: {}", e))?;
    Ok(())
}

pub fn open_in_editor(editor: &str, path: &Path) -> Result<(), String> {
    let ed = if editor.trim().is_empty() {
        "code"
    } else {
        editor.trim()
    };
    let ed_path = Path::new(ed);
    if ed_path.is_file() && ed.to_ascii_lowercase().ends_with(".exe") {
        StdCommand::new(ed_path)
            .arg(path)
            .spawn()
            .map_err(|e| format!("启动编辑器 {} 失败: {}", ed, e))?;
        return Ok(());
    }
    let path_str = path.to_string_lossy().to_string();
    StdCommand::new("cmd.exe")
        .args(["/C", "start", "", ed, &path_str])
        .creation_flags(CREATE_NO_WINDOW)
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
        StdCommand::new("cmd.exe")
            .args(["/C", "start", "", browser.trim(), trimmed_url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("使用浏览器 {} 打开失败: {}", browser, e))?;
    } else {
        StdCommand::new("cmd.exe")
            .args(["/C", "start", "", trimmed_url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("打开默认浏览器失败: {}", e))?;
    }
    Ok(())
}
