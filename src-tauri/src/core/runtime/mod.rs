use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use uuid::Uuid;

use crate::core::database::Database;
use crate::core::environment::{check_project_compatibility, get_or_detect_environments};
use crate::core::process::{build_effective_env, resolve_work_dir, spawn_managed_process};
use crate::models::{
    PortStatus, PreFlightCheckResult, RuntimeLogEvent, RuntimeLogLine, RuntimeSession,
    RuntimeStatusEvent, SessionMetrics, StartProjectRequest,
};
use crate::platform::{self, PlatformProcessGuard};
use crate::utils::log_store::{append_log_entry, export_log_as_text, prepare_log_file, read_tail_logs};
use crate::utils::security::{redact_sensitive_values, validate_existing_directory};
use crate::utils::url_detect::{detect_local_url, extract_port_from_detected_url};

struct ActiveRuntimeEntry {
    session: RuntimeSession,
    guard: PlatformProcessGuard,
    stop_requested: Arc<AtomicBool>,
    logs: Arc<Mutex<VecDeque<RuntimeLogLine>>>,
}

#[derive(Clone)]
pub struct RuntimeManager {
    db: Database,
    active: Arc<Mutex<HashMap<String, ActiveRuntimeEntry>>>,
    metrics_sys: Arc<Mutex<System>>,
}

impl RuntimeManager {
    pub fn new(db: Database) -> Self {
        Self {
            db,
            active: Arc::new(Mutex::new(HashMap::new())),
            metrics_sys: Arc::new(Mutex::new(System::new())),
        }
    }

    /// 按需采集所有活跃会话的整棵进程树（父进程 + 全部后代子进程）的真实 CPU% 与物理内存占用
    pub fn collect_active_metrics(&self) -> Vec<SessionMetrics> {
        let active_roots: Vec<(String, u32)> = {
            let Ok(map) = self.active.lock() else {
                return Vec::new();
            };
            map.values()
                .filter(|e| matches!(e.session.status.as_str(), "starting" | "running"))
                .filter_map(|e| e.session.pid.map(|pid| (e.session.id.clone(), pid)))
                .collect()
        };

        if active_roots.is_empty() {
            return Vec::new();
        }

        let Ok(mut sys) = self.metrics_sys.lock() else {
            return Vec::new();
        };

        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );

        let logical_cpus = std::thread::available_parallelism()
            .map(|n| n.get() as f32)
            .unwrap_or(1.0)
            .max(1.0);

        // 构建 parent_pid -> children 映射，快速定位整棵进程树
        let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
        for (pid, proc_info) in sys.processes() {
            if let Some(parent) = proc_info.parent() {
                children_map
                    .entry(parent.as_u32())
                    .or_default()
                    .push(pid.as_u32());
            }
        }

        let mut results = Vec::with_capacity(active_roots.len());
        for (session_id, root_pid) in active_roots {
            let mut stack = vec![root_pid];
            let mut visited = HashSet::new();
            let mut total_cpu = 0.0f32;
            let mut total_mem = 0u64;
            let mut proc_count = 0usize;

            while let Some(pid_u32) = stack.pop() {
                if !visited.insert(pid_u32) {
                    continue;
                }
                if let Some(proc_info) = sys.process(Pid::from_u32(pid_u32)) {
                    total_cpu += proc_info.cpu_usage();
                    total_mem = total_mem.saturating_add(proc_info.memory());
                    proc_count += 1;
                }
                if let Some(kids) = children_map.get(&pid_u32) {
                    for &kid in kids {
                        if !visited.contains(&kid) {
                            stack.push(kid);
                        }
                    }
                }
            }

            // 归一化为 0~100% 整机 CPU 使用率，保留一位小数
            let normalized_cpu = ((total_cpu / logical_cpus) * 10.0).round() / 10.0;
            results.push(SessionMetrics {
                session_id,
                pid: root_pid,
                process_count: proc_count,
                cpu_percent: normalized_cpu.clamp(0.0, 100.0),
                memory_bytes: total_mem,
            });
        }

        results
    }

    /// 清除所有已停止/失败/失效的运行历史记录及对应磁盘日志文件
    pub fn clear_stopped_history(&self) -> Result<usize, String> {
        let (count, log_paths) = self.db.clear_stopped_runtime_sessions()?;
        if let Ok(mut map) = self.active.lock() {
            map.retain(|_, entry| {
                matches!(
                    entry.session.status.as_str(),
                    "starting" | "running" | "stopping"
                )
            });
        }
        for path in log_paths {
            let _ = std::fs::remove_file(path);
        }
        Ok(count)
    }

    /// 删除单条非活跃运行记录
    pub fn delete_session_record(&self, session_id: &str) -> Result<(), String> {
        if let Ok(map) = self.active.lock() {
            if let Some(entry) = map.get(session_id) {
                if matches!(
                    entry.session.status.as_str(),
                    "starting" | "running" | "stopping"
                ) {
                    return Err("无法删除正在运行中的会话，请先停止该进程".to_string());
                }
            }
        }
        let log_path = self.db.delete_runtime_session(session_id)?;
        if let Ok(mut map) = self.active.lock() {
            map.remove(session_id);
        }
        if let Some(p) = log_path {
            let _ = std::fs::remove_file(p);
        }
        Ok(())
    }

    pub fn managed_pids(&self) -> HashSet<u32> {
        let mut set = HashSet::new();
        if let Ok(map) = self.active.lock() {
            for entry in map.values() {
                if matches!(entry.session.status.as_str(), "starting" | "running" | "stopping") {
                    if let Some(pid) = entry.session.pid {
                        set.insert(pid);
                    }
                }
            }
        }
        set
    }

    pub fn list_active_sessions(&self) -> Vec<RuntimeSession> {
        let Ok(map) = self.active.lock() else {
            return Vec::new();
        };
        let mut list: Vec<RuntimeSession> = map
            .values()
            .filter(|e| matches!(e.session.status.as_str(), "starting" | "running" | "stopping"))
            .map(|e| e.session.clone())
            .collect();
        list.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        list
    }

    pub fn list_all_sessions(&self, limit: usize) -> Result<Vec<RuntimeSession>, String> {
        let mut db_list = self.db.list_runtime_sessions(limit)?;
        if let Ok(map) = self.active.lock() {
            for item in &mut db_list {
                if let Some(live) = map.get(&item.id) {
                    *item = live.session.clone();
                }
            }
        }
        Ok(db_list)
    }

    pub fn inspect_port(&self, port: u16) -> PortStatus {
        let pids = self.managed_pids();
        platform::inspect_port(port, &pids)
    }

    pub fn preflight_check(&self, req: &StartProjectRequest) -> Result<PreFlightCheckResult, String> {
        let project = self.db.get_project(&req.project_id)?;
        let mut errors = Vec::new();
        let mut env_warnings = Vec::new();

        if let Err(err) = validate_existing_directory(&project.path) {
            errors.push(err);
        }

        let selected_task = req
            .task_id
            .as_deref()
            .and_then(|tid| project.tasks.iter().find(|t| t.id == tid));

        let command = req
            .command_override
            .clone()
            .or_else(|| selected_task.map(|t| t.command.clone()))
            .unwrap_or_else(|| project.start_command.clone());

        if command.trim().is_empty() {
            errors.push("未配置启动命令，请先在项目配置中填写启动命令".to_string());
        }

        let target_port = req
            .port_override
            .or_else(|| selected_task.and_then(|t| t.port))
            .or(project.default_port);

        let port_status = target_port.map(|p| self.inspect_port(p));
        if let Some(ref ps) = port_status {
            if ps.in_use {
                let proc_desc: Vec<String> = ps
                    .processes
                    .iter()
                    .map(|p| format!("{} (PID {})", p.process_name, p.pid))
                    .collect();
                env_warnings.push(format!(
                    "端口 {} 已被占用：{}",
                    ps.port,
                    proc_desc.join(", ")
                ));
            }
        }

        if let Ok(envs) = get_or_detect_environments(&self.db) {
            let compat = check_project_compatibility(&project, &envs);
            for item in compat.checks {
                if item.status == "missing" || item.status == "incompatible" {
                    env_warnings.push(item.message);
                }
            }
        }

        Ok(PreFlightCheckResult {
            ok: errors.is_empty(),
            port_status,
            env_warnings,
            errors,
        })
    }

    pub async fn start_project(
        &self,
        app: Option<AppHandle>,
        req: StartProjectRequest,
    ) -> Result<RuntimeSession, String> {
        let project = self.db.get_project(&req.project_id)?;
        let project_root = validate_existing_directory(&project.path)?;
        let settings = self.db.get_settings().unwrap_or_default();

        let selected_task = req
            .task_id
            .as_deref()
            .and_then(|tid| project.tasks.iter().find(|t| t.id == tid));

        let task_id = selected_task.map(|t| t.id.clone());
        let task_name = selected_task
            .map(|t| t.name.clone())
            .unwrap_or_else(|| "Default".to_string());

        // 检查同一项目 + 同一任务是否已在运行
        {
            let map = self.active.lock().map_err(|_| "运行状态锁异常".to_string())?;
            for entry in map.values() {
                if entry.session.project_id == project.id
                    && entry.session.task_id == task_id
                    && matches!(entry.session.status.as_str(), "starting" | "running")
                {
                    return Err(format!(
                        "项目「{}」的任务「{}」已在运行中 (PID: {:?})",
                        project.name, task_name, entry.session.pid
                    ));
                }
            }
        }

        let command = req
            .command_override
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| selected_task.map(|t| t.command.clone()))
            .unwrap_or_else(|| project.start_command.clone());

        if command.trim().is_empty() {
            return Err("未配置启动命令，请先编辑项目配置".to_string());
        }

        let raw_work_dir = req
            .work_dir_override
            .clone()
            .or_else(|| selected_task.map(|t| t.work_dir.clone()))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| project.work_dir.clone());
        let resolved_work_dir = resolve_work_dir(&project_root, &raw_work_dir)?;

        let port = req
            .port_override
            .or_else(|| selected_task.and_then(|t| t.port))
            .or(project.default_port);

        let env_file = selected_task
            .map(|t| t.env_file.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| project.env_file.clone());

        let mut merged_base = project.env_vars.clone();
        if let Some(task) = selected_task {
            merged_base.extend(task.env_vars.clone());
        }
        let effective_env = build_effective_env(
            &project_root,
            &env_file,
            &merged_base,
            req.env_overrides.as_ref(),
            port,
        );

        let auto_open = req
            .auto_open_browser
            .or_else(|| selected_task.map(|t| t.auto_open_browser))
            .unwrap_or(settings.auto_open_browser_on_start);

        let session_id = Uuid::new_v4().to_string();
        let log_file = prepare_log_file(self.db.logs_dir(), "runtime", &session_id)?;
        let started_at = chrono::Utc::now().to_rfc3339();

        let spawned = spawn_managed_process(&command, &resolved_work_dir, &effective_env)?;
        let pid = spawned.pid;
        let guard = spawned.guard.clone();
        let mut child = spawned.child;

        let initial_url = if !project.local_url.trim().is_empty() {
            Some(project.local_url.clone())
        } else {
            port.map(|p| format!("http://localhost:{}", p))
        };

        let session = RuntimeSession {
            id: session_id.clone(),
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            task_id,
            task_name,
            command: command.clone(),
            work_dir: resolved_work_dir.to_string_lossy().to_string(),
            pid: Some(pid),
            port,
            detected_url: initial_url,
            status: "running".to_string(),
            exit_code: None,
            log_file_path: log_file.to_string_lossy().to_string(),
            started_at,
            stopped_at: None,
        };

        self.db.insert_runtime_session(&session)?;
        let _ = self.db.touch_project_last_opened(&project.id);

        let logs_buf = Arc::new(Mutex::new(VecDeque::with_capacity(256)));
        let stop_requested = Arc::new(AtomicBool::new(false));
        let max_mem_lines = settings.log_max_lines_memory.clamp(500, 10000);

        {
            let mut map = self.active.lock().map_err(|_| "运行状态锁异常".to_string())?;
            map.insert(
                session_id.clone(),
                ActiveRuntimeEntry {
                    session: session.clone(),
                    guard,
                    stop_requested: stop_requested.clone(),
                    logs: logs_buf.clone(),
                },
            );
        }

        // 记录一条系统启动日志
        let seq_counter = Arc::new(AtomicU64::new(1));
        Self::push_log_line(
            &app,
            &session_id,
            &project.id,
            &log_file,
            &logs_buf,
            max_mem_lines,
            seq_counter.fetch_add(1, Ordering::Relaxed),
            "system",
            format!(
                "BaseOne 已启动进程 (PID: {}) | 工作目录: {} | 命令: {}",
                pid,
                resolved_work_dir.display(),
                command
            ),
        );

        if let Some(ref handle) = app {
            let _ = handle.emit(
                "runtime:status",
                RuntimeStatusEvent {
                    session: session.clone(),
                },
            );
        }

        let browser_opened = Arc::new(AtomicBool::new(false));
        let browser_pref = if !project.default_browser.trim().is_empty() {
            Some(project.default_browser.clone())
        } else if !settings.default_browser.trim().is_empty() {
            Some(settings.default_browser.clone())
        } else {
            None
        };

        // 流式消费 stdout
        if let Some(stdout) = child.stdout.take() {
            let manager = self.clone();
            let app_clone = app.clone();
            let sid = session_id.clone();
            let pid_str = project.id.clone();
            let lf = log_file.clone();
            let lb = logs_buf.clone();
            let seq = seq_counter.clone();
            let env_for_redact = effective_env.clone();
            let opened_flag = browser_opened.clone();
            let browser_override = browser_pref.clone();

            tokio::spawn(async move {
                let mut reader = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let safe_line = redact_sensitive_values(&line, &env_for_redact);
                    if let Some(url) = detect_local_url(&safe_line) {
                        manager.update_detected_url(&app_clone, &sid, &url);
                        if auto_open && !opened_flag.swap(true, Ordering::SeqCst) {
                            let _ = platform::open_url_in_browser(&url, browser_override.as_deref());
                        }
                    }
                    Self::push_log_line(
                        &app_clone,
                        &sid,
                        &pid_str,
                        &lf,
                        &lb,
                        max_mem_lines,
                        seq.fetch_add(1, Ordering::Relaxed),
                        "stdout",
                        safe_line,
                    );
                }
            });
        }

        // 流式消费 stderr
        if let Some(stderr) = child.stderr.take() {
            let manager = self.clone();
            let app_clone = app.clone();
            let sid = session_id.clone();
            let pid_str = project.id.clone();
            let lf = log_file.clone();
            let lb = logs_buf.clone();
            let seq = seq_counter.clone();
            let env_for_redact = effective_env.clone();
            let opened_flag = browser_opened.clone();
            let browser_override = browser_pref.clone();

            tokio::spawn(async move {
                let mut reader = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let safe_line = redact_sensitive_values(&line, &env_for_redact);
                    if let Some(url) = detect_local_url(&safe_line) {
                        manager.update_detected_url(&app_clone, &sid, &url);
                        if auto_open && !opened_flag.swap(true, Ordering::SeqCst) {
                            let _ = platform::open_url_in_browser(&url, browser_override.as_deref());
                        }
                    }
                    Self::push_log_line(
                        &app_clone,
                        &sid,
                        &pid_str,
                        &lf,
                        &lb,
                        max_mem_lines,
                        seq.fetch_add(1, Ordering::Relaxed),
                        "stderr",
                        safe_line,
                    );
                }
            });
        }

        // 进程退出监听任务
        {
            let manager = self.clone();
            let app_clone = app.clone();
            let sid = session_id.clone();
            let pid_str = project.id.clone();
            let lf = log_file.clone();
            let lb = logs_buf.clone();
            let seq = seq_counter.clone();
            let stop_flag = stop_requested.clone();

            tokio::spawn(async move {
                let wait_res = child.wait().await;
                let exit_code = match wait_res {
                    Ok(status) => status.code(),
                    Err(_) => None,
                };
                let was_stopped = stop_flag.load(Ordering::SeqCst);
                let final_status = if was_stopped || exit_code == Some(0) {
                    "stopped"
                } else {
                    "failed"
                };

                Self::push_log_line(
                    &app_clone,
                    &sid,
                    &pid_str,
                    &lf,
                    &lb,
                    max_mem_lines,
                    seq.fetch_add(1, Ordering::Relaxed),
                    "system",
                    format!(
                        "进程已退出 | 状态: {} | 退出码: {}",
                        final_status,
                        exit_code
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "N/A".to_string())
                    ),
                );

                manager.finalize_session(&app_clone, &sid, final_status, exit_code);
            });
        }

        Ok(session)
    }

    fn update_detected_url(&self, app: &Option<AppHandle>, session_id: &str, url: &str) {
        let real_port = extract_port_from_detected_url(url);
        let updated = {
            let Ok(mut map) = self.active.lock() else {
                return;
            };
            if let Some(entry) = map.get_mut(session_id) {
                let url_same = entry.session.detected_url.as_deref() == Some(url);
                let port_same = real_port.is_none() || entry.session.port == real_port;
                if url_same && port_same {
                    return;
                }
                entry.session.detected_url = Some(url.to_string());
                if let Some(p) = real_port {
                    entry.session.port = Some(p);
                }
                Some(entry.session.clone())
            } else {
                None
            }
        };

        if let Some(sess) = updated {
            let _ = self.db.update_runtime_session(&sess);
            if let Some(p) = real_port {
                if let Ok(true) = self.db.sync_project_detected_port(
                    &sess.project_id,
                    sess.task_id.as_deref(),
                    p,
                    url,
                ) {
                    if let Some(ref handle) = app {
                        let _ = handle.emit("project:updated", sess.project_id.clone());
                    }
                }
            }
            if let Some(ref handle) = app {
                let _ = handle.emit("runtime:status", RuntimeStatusEvent { session: sess });
            }
        }
    }

    fn finalize_session(
        &self,
        app: &Option<AppHandle>,
        session_id: &str,
        status: &str,
        exit_code: Option<i32>,
    ) {
        let now = chrono::Utc::now().to_rfc3339();
        let updated = {
            let Ok(mut map) = self.active.lock() else {
                return;
            };
            if let Some(entry) = map.get_mut(session_id) {
                entry.session.status = status.to_string();
                entry.session.exit_code = exit_code;
                entry.session.stopped_at = Some(now);
                Some(entry.session.clone())
            } else {
                None
            }
        };

        if let Some(sess) = updated {
            let _ = self.db.update_runtime_session(&sess);
            if let Some(ref handle) = app {
                let _ = handle.emit("runtime:status", RuntimeStatusEvent { session: sess });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_log_line(
        app: &Option<AppHandle>,
        session_id: &str,
        project_id: &str,
        log_file: &PathBuf,
        logs_buf: &Arc<Mutex<VecDeque<RuntimeLogLine>>>,
        max_mem_lines: usize,
        seq: u64,
        stream: &str,
        line: String,
    ) {
        let entry = RuntimeLogLine {
            seq,
            timestamp: chrono::Utc::now().to_rfc3339(),
            stream: stream.to_string(),
            line,
        };
        append_log_entry(log_file, &entry);

        if let Ok(mut buf) = logs_buf.lock() {
            if buf.len() >= max_mem_lines {
                buf.pop_front();
            }
            buf.push_back(entry.clone());
        }

        if let Some(ref handle) = app {
            let _ = handle.emit(
                "runtime:log",
                RuntimeLogEvent {
                    session_id: session_id.to_string(),
                    project_id: project_id.to_string(),
                    entry,
                },
            );
        }
    }

    pub async fn stop_session(
        &self,
        app: Option<AppHandle>,
        session_id: &str,
    ) -> Result<RuntimeSession, String> {
        let settings = self.db.get_settings().unwrap_or_default();
        let (guard, session_snapshot) = {
            let mut map = self.active.lock().map_err(|_| "运行状态锁异常".to_string())?;
            let entry = map
                .get_mut(session_id)
                .ok_or_else(|| format!("运行会话不存在或未在当前实例中运行: {}", session_id))?;
            entry.stop_requested.store(true, Ordering::SeqCst);
            if matches!(entry.session.status.as_str(), "starting" | "running") {
                entry.session.status = "stopping".to_string();
            }
            (entry.guard.clone(), entry.session.clone())
        };

        let _ = self.db.update_runtime_session(&session_snapshot);
        if let Some(ref handle) = app {
            let _ = handle.emit(
                "runtime:status",
                RuntimeStatusEvent {
                    session: session_snapshot.clone(),
                },
            );
        }

        platform::terminate_process_tree(&guard, settings.graceful_stop_timeout_ms).await?;

        self.finalize_session(&app, session_id, "stopped", Some(0));

        let map = self.active.lock().map_err(|_| "运行状态锁异常".to_string())?;
        Ok(map
            .get(session_id)
            .map(|e| e.session.clone())
            .unwrap_or(session_snapshot))
    }

    pub async fn restart_session(
        &self,
        app: Option<AppHandle>,
        session_id: &str,
    ) -> Result<RuntimeSession, String> {
        let prev = {
            let map = self.active.lock().map_err(|_| "运行状态锁异常".to_string())?;
            map.get(session_id).map(|e| e.session.clone())
        };
        let target = match prev {
            Some(s) => s,
            None => self
                .db
                .list_runtime_sessions(100)?
                .into_iter()
                .find(|s| s.id == session_id)
                .ok_or_else(|| "找不到要重启的运行会话".to_string())?,
        };

        if matches!(target.status.as_str(), "starting" | "running" | "stopping") {
            let _ = self.stop_session(app.clone(), session_id).await;
        }

        self.start_project(
            app,
            StartProjectRequest {
                project_id: target.project_id,
                task_id: target.task_id,
                command_override: Some(target.command),
                work_dir_override: None,
                port_override: target.port,
                env_overrides: None,
                auto_open_browser: Some(false),
            },
        )
        .await
    }

    pub fn get_session_logs(&self, session_id: &str, max_lines: usize) -> Result<Vec<RuntimeLogLine>, String> {
        let limit = max_lines.clamp(50, 5000);
        if let Ok(map) = self.active.lock() {
            if let Some(entry) = map.get(session_id) {
                if let Ok(buf) = entry.logs.lock() {
                    let len = buf.len();
                    let skip = len.saturating_sub(limit);
                    return Ok(buf.iter().skip(skip).cloned().collect());
                }
            }
        }
        let sessions = self.db.list_runtime_sessions(200)?;
        if let Some(sess) = sessions.into_iter().find(|s| s.id == session_id) {
            return Ok(read_tail_logs(&PathBuf::from(sess.log_file_path), limit));
        }
        Ok(Vec::new())
    }

    pub fn clear_session_logs(&self, session_id: &str) -> Result<(), String> {
        if let Ok(map) = self.active.lock() {
            if let Some(entry) = map.get(session_id) {
                if let Ok(mut buf) = entry.logs.lock() {
                    buf.clear();
                }
                let _ = std::fs::write(&entry.session.log_file_path, "");
                return Ok(());
            }
        }
        Ok(())
    }

    pub fn export_session_logs(&self, session_id: &str, dest_path: &str) -> Result<usize, String> {
        let log_path = {
            let active_path = self.active.lock().ok().and_then(|map| {
                map.get(session_id)
                    .map(|e| PathBuf::from(&e.session.log_file_path))
            });
            if let Some(p) = active_path {
                p
            } else {
                let sessions = self.db.list_runtime_sessions(200)?;
                sessions
                    .into_iter()
                    .find(|s| s.id == session_id)
                    .map(|s| PathBuf::from(s.log_file_path))
                    .ok_or_else(|| "找不到该会话的日志文件".to_string())?
            }
        };
        export_log_as_text(&log_path, &PathBuf::from(dest_path))
    }

    /// 停止所有由 BaseOne 启动的活跃进程（应用退出时同步触发）
    pub fn stop_all_sync(&self) {
        let guards: Vec<(String, PlatformProcessGuard)> = {
            let Ok(mut map) = self.active.lock() else {
                return;
            };
            map.iter_mut()
                .filter(|(_, e)| matches!(e.session.status.as_str(), "starting" | "running" | "stopping"))
                .map(|(id, e)| {
                    e.stop_requested.store(true, Ordering::SeqCst);
                    e.session.status = "stopped".to_string();
                    e.session.stopped_at = Some(chrono::Utc::now().to_rfc3339());
                    let _ = self.db.update_runtime_session(&e.session);
                    (id.clone(), e.guard.clone())
                })
                .collect()
        };

        for (_, guard) in guards {
            #[cfg(target_os = "windows")]
            {
                guard.terminate_job_immediately();
            }
            #[cfg(unix)]
            {
                unsafe {
                    libc::kill(-guard.pgid, libc::SIGTERM);
                }
            }
        }
    }
}
