#[cfg(target_os = "windows")]
pub mod windows;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "linux")]
pub mod linux;

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use tokio::process::Child;

use crate::models::PortStatus;

#[cfg(target_os = "windows")]
pub use windows::PlatformProcessGuard;
#[cfg(target_os = "macos")]
pub use macos::PlatformProcessGuard;
#[cfg(target_os = "linux")]
pub use linux::PlatformProcessGuard;

pub struct SpawnedProcess {
    pub child: Child,
    pub pid: u32,
    pub guard: PlatformProcessGuard,
}

pub fn spawn_command(
    command: &str,
    work_dir: &Path,
    env_vars: &BTreeMap<String, String>,
) -> Result<SpawnedProcess, String> {
    #[cfg(target_os = "windows")]
    {
        windows::spawn_command(command, work_dir, env_vars)
    }
    #[cfg(target_os = "macos")]
    {
        macos::spawn_command(command, work_dir, env_vars)
    }
    #[cfg(target_os = "linux")]
    {
        linux::spawn_command(command, work_dir, env_vars)
    }
}

pub async fn terminate_process_tree(
    guard: &PlatformProcessGuard,
    graceful_timeout_ms: u64,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows::terminate_process_tree(guard, graceful_timeout_ms).await
    }
    #[cfg(target_os = "macos")]
    {
        macos::terminate_process_tree(guard, graceful_timeout_ms).await
    }
    #[cfg(target_os = "linux")]
    {
        linux::terminate_process_tree(guard, graceful_timeout_ms).await
    }
}

pub fn is_process_alive(pid: u32) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_process_alive(pid)
    }
    #[cfg(target_os = "macos")]
    {
        macos::is_process_alive(pid)
    }
    #[cfg(target_os = "linux")]
    {
        linux::is_process_alive(pid)
    }
}

pub fn inspect_port(port: u16, managed_pids: &HashSet<u32>) -> PortStatus {
    #[cfg(target_os = "windows")]
    {
        windows::inspect_port(port, managed_pids)
    }
    #[cfg(target_os = "macos")]
    {
        macos::inspect_port(port, managed_pids)
    }
    #[cfg(target_os = "linux")]
    {
        linux::inspect_port(port, managed_pids)
    }
}

pub fn find_executables(name: &str) -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        windows::find_executables(name)
    }
    #[cfg(target_os = "macos")]
    {
        macos::find_executables(name)
    }
    #[cfg(target_os = "linux")]
    {
        linux::find_executables(name)
    }
}

pub fn run_probe_command(executable: &str, args: &[&str]) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        windows::run_probe_command(executable, args)
    }
    #[cfg(target_os = "macos")]
    {
        macos::run_probe_command(executable, args)
    }
    #[cfg(target_os = "linux")]
    {
        linux::run_probe_command(executable, args)
    }
}

pub fn open_in_file_manager(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows::open_in_file_manager(path)
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_in_file_manager(path)
    }
    #[cfg(target_os = "linux")]
    {
        linux::open_in_file_manager(path)
    }
}

pub fn open_in_editor(editor: &str, path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows::open_in_editor(editor, path)
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_in_editor(editor, path)
    }
    #[cfg(target_os = "linux")]
    {
        linux::open_in_editor(editor, path)
    }
}

pub fn open_url_in_browser(url: &str, browser_override: Option<&str>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        windows::open_url_in_browser(url, browser_override)
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_url_in_browser(url, browser_override)
    }
    #[cfg(target_os = "linux")]
    {
        linux::open_url_in_browser(url, browser_override)
    }
}
