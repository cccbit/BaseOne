use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::core::database::Database;
use crate::core::process::{build_effective_env, resolve_work_dir, spawn_managed_process};
use crate::models::{
    BuildLogEvent, BuildOutputStats, BuildRecord, BuildStatusEvent, RuntimeLogLine,
    StartBuildRequest,
};
use crate::platform::{self, PlatformProcessGuard};
use crate::utils::log_store::{append_log_entry, export_log_as_text, prepare_log_file, read_tail_logs};
use crate::utils::security::{
    redact_sensitive_values, resolve_project_subpath, validate_existing_directory,
};

struct ActiveBuildEntry {
    record: BuildRecord,
    guard: PlatformProcessGuard,
    cancel_requested: Arc<AtomicBool>,
    logs: Arc<Mutex<VecDeque<RuntimeLogLine>>>,
}

#[derive(Clone)]
pub struct BuildManager {
    db: Database,
    active: Arc<Mutex<HashMap<String, ActiveBuildEntry>>>,
}

impl BuildManager {
    pub fn new(db: Database) -> Self {
        Self {
            db,
            active: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn inspect_build_output(project_root: &Path, output_dir: &str) -> Result<BuildOutputStats, String> {
        let clean_dir = if output_dir.trim().is_empty() {
            "dist"
        } else {
            output_dir.trim()
        };
        let resolved = resolve_project_subpath(project_root, clean_dir)?;
        if !resolved.exists() {
            return Ok(BuildOutputStats {
                output_dir: clean_dir.to_string(),
                resolved_path: resolved.to_string_lossy().to_string(),
                exists: false,
                file_count: 0,
                total_size_bytes: 0,
            });
        }

        let mut file_count = 0u64;
        let mut total_size_bytes = 0u64;
        for entry in WalkDir::new(&resolved).into_iter().filter_map(Result::ok) {
            if entry.file_type().is_file() {
                file_count += 1;
                if let Ok(meta) = entry.metadata() {
                    total_size_bytes += meta.len();
                }
            }
        }

        Ok(BuildOutputStats {
            output_dir: clean_dir.to_string(),
            resolved_path: resolved.to_string_lossy().to_string(),
            exists: true,
            file_count,
            total_size_bytes,
        })
    }

    pub async fn start_build(
        &self,
        app: Option<AppHandle>,
        req: StartBuildRequest,
    ) -> Result<BuildRecord, String> {
        let project = self.db.get_project(&req.project_id)?;
        let project_root = validate_existing_directory(&project.path)?;

        let command = req
            .command_override
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| project.build_command.clone());

        if command.trim().is_empty() {
            return Err("未配置构建命令，请先在项目设置中填写构建命令".to_string());
        }

        let raw_work_dir = req
            .work_dir_override
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if !project.build_work_dir.trim().is_empty() {
                    project.build_work_dir.clone()
                } else {
                    project.work_dir.clone()
                }
            });
        let resolved_work_dir = resolve_work_dir(&project_root, &raw_work_dir)?;

        let output_dir = req
            .output_dir_override
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if project.build_output_dir.trim().is_empty() {
                    "dist".to_string()
                } else {
                    project.build_output_dir.clone()
                }
            });
        let resolved_output = resolve_project_subpath(&resolved_work_dir, &output_dir)?;

        let effective_env = build_effective_env(
            &project_root,
            &project.env_file,
            &project.build_env_vars,
            req.env_overrides.as_ref(),
            None,
        );

        let build_id = Uuid::new_v4().to_string();
        let log_file = prepare_log_file(self.db.logs_dir(), "build", &build_id)?;
        let started_at = chrono::Utc::now().to_rfc3339();
        let start_instant = Instant::now();

        let spawned = spawn_managed_process(&command, &resolved_work_dir, &effective_env)?;
        let guard = spawned.guard.clone();
        let mut child = spawned.child;

        let record = BuildRecord {
            id: build_id.clone(),
            project_id: project.id.clone(),
            project_name: project.name.clone(),
            command: command.clone(),
            work_dir: resolved_work_dir.to_string_lossy().to_string(),
            output_dir: output_dir.clone(),
            resolved_output_path: resolved_output.to_string_lossy().to_string(),
            status: "running".to_string(),
            exit_code: None,
            duration_ms: None,
            output_exists: false,
            output_file_count: 0,
            output_size_bytes: 0,
            log_file_path: log_file.to_string_lossy().to_string(),
            started_at,
            finished_at: None,
        };

        self.db.insert_build_record(&record)?;

        let logs_buf = Arc::new(Mutex::new(VecDeque::with_capacity(256)));
        let cancel_requested = Arc::new(AtomicBool::new(false));
        let seq_counter = Arc::new(AtomicU64::new(1));

        {
            let mut map = self.active.lock().map_err(|_| "构建锁异常".to_string())?;
            map.insert(
                build_id.clone(),
                ActiveBuildEntry {
                    record: record.clone(),
                    guard,
                    cancel_requested: cancel_requested.clone(),
                    logs: logs_buf.clone(),
                },
            );
        }

        Self::push_build_log(
            &app,
            &build_id,
            &project.id,
            &log_file,
            &logs_buf,
            seq_counter.fetch_add(1, Ordering::Relaxed),
            "system",
            format!(
                "开始构建「{}」| 目录: {} | 命令: {}",
                project.name,
                resolved_work_dir.display(),
                command
            ),
        );

        if let Some(ref handle) = app {
            let _ = handle.emit(
                "build:status",
                BuildStatusEvent {
                    record: record.clone(),
                },
            );
        }

        if let Some(stdout) = child.stdout.take() {
            let app_clone = app.clone();
            let bid = build_id.clone();
            let pid = project.id.clone();
            let lf = log_file.clone();
            let lb = logs_buf.clone();
            let seq = seq_counter.clone();
            let env_redact = effective_env.clone();

            tokio::spawn(async move {
                let mut reader = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let safe = redact_sensitive_values(&line, &env_redact);
                    Self::push_build_log(
                        &app_clone,
                        &bid,
                        &pid,
                        &lf,
                        &lb,
                        seq.fetch_add(1, Ordering::Relaxed),
                        "stdout",
                        safe,
                    );
                }
            });
        }

        if let Some(stderr) = child.stderr.take() {
            let app_clone = app.clone();
            let bid = build_id.clone();
            let pid = project.id.clone();
            let lf = log_file.clone();
            let lb = logs_buf.clone();
            let seq = seq_counter.clone();
            let env_redact = effective_env.clone();

            tokio::spawn(async move {
                let mut reader = BufReader::new(stderr).lines();
                while let Ok(Some(line)) = reader.next_line().await {
                    let safe = redact_sensitive_values(&line, &env_redact);
                    Self::push_build_log(
                        &app_clone,
                        &bid,
                        &pid,
                        &lf,
                        &lb,
                        seq.fetch_add(1, Ordering::Relaxed),
                        "stderr",
                        safe,
                    );
                }
            });
        }

        // 构建完成监听
        {
            let manager = self.clone();
            let app_clone = app.clone();
            let bid = build_id.clone();
            let pid = project.id.clone();
            let lf = log_file.clone();
            let lb = logs_buf.clone();
            let seq = seq_counter.clone();
            let cancel_flag = cancel_requested.clone();
            let work_dir_for_stats = resolved_work_dir.clone();
            let output_dir_for_stats = output_dir.clone();

            tokio::spawn(async move {
                let exit_code = match child.wait().await {
                    Ok(status) => status.code(),
                    Err(_) => None,
                };
                let duration_ms = start_instant.elapsed().as_millis() as i64;
                let was_cancelled = cancel_flag.load(Ordering::SeqCst);

                let status = if was_cancelled {
                    "cancelled"
                } else if exit_code == Some(0) {
                    "success"
                } else {
                    "failed"
                };

                let stats = Self::inspect_build_output(&work_dir_for_stats, &output_dir_for_stats)
                    .unwrap_or(BuildOutputStats {
                        output_dir: output_dir_for_stats.clone(),
                        resolved_path: work_dir_for_stats
                            .join(&output_dir_for_stats)
                            .to_string_lossy()
                            .to_string(),
                        exists: false,
                        file_count: 0,
                        total_size_bytes: 0,
                    });

                Self::push_build_log(
                    &app_clone,
                    &bid,
                    &pid,
                    &lf,
                    &lb,
                    seq.fetch_add(1, Ordering::Relaxed),
                    "system",
                    format!(
                        "构建结束 | 状态: {} | 耗时: {}ms | 输出目录存在: {} | 文件数: {} | 总大小: {} 字节",
                        status,
                        duration_ms,
                        stats.exists,
                        stats.file_count,
                        stats.total_size_bytes
                    ),
                );

                manager.finalize_build(&app_clone, &bid, status, exit_code, duration_ms, stats);
            });
        }

        Ok(record)
    }

    fn finalize_build(
        &self,
        app: &Option<AppHandle>,
        build_id: &str,
        status: &str,
        exit_code: Option<i32>,
        duration_ms: i64,
        stats: BuildOutputStats,
    ) {
        let now = chrono::Utc::now().to_rfc3339();
        let updated = {
            let Ok(mut map) = self.active.lock() else {
                return;
            };
            if let Some(entry) = map.get_mut(build_id) {
                entry.record.status = status.to_string();
                entry.record.exit_code = exit_code;
                entry.record.duration_ms = Some(duration_ms);
                entry.record.output_exists = stats.exists;
                entry.record.output_file_count = stats.file_count;
                entry.record.output_size_bytes = stats.total_size_bytes;
                entry.record.resolved_output_path = stats.resolved_path;
                entry.record.finished_at = Some(now);
                Some(entry.record.clone())
            } else {
                None
            }
        };

        if let Some(rec) = updated {
            let _ = self.db.update_build_record(&rec);
            if let Some(ref handle) = app {
                let _ = handle.emit("build:status", BuildStatusEvent { record: rec });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_build_log(
        app: &Option<AppHandle>,
        build_id: &str,
        project_id: &str,
        log_file: &PathBuf,
        logs_buf: &Arc<Mutex<VecDeque<RuntimeLogLine>>>,
        seq: u64,
        stream: &str,
        line: String,
    ) {
        let ts = chrono::Utc::now().to_rfc3339();
        let entry = RuntimeLogLine {
            seq,
            timestamp: ts.clone(),
            stream: stream.to_string(),
            line: line.clone(),
        };
        append_log_entry(log_file, &entry);

        if let Ok(mut buf) = logs_buf.lock() {
            if buf.len() >= 3000 {
                buf.pop_front();
            }
            buf.push_back(entry);
        }

        if let Some(ref handle) = app {
            let _ = handle.emit(
                "build:log",
                BuildLogEvent {
                    build_id: build_id.to_string(),
                    project_id: project_id.to_string(),
                    seq,
                    timestamp: ts,
                    stream: stream.to_string(),
                    line,
                },
            );
        }
    }

    pub async fn cancel_build(&self, build_id: &str) -> Result<(), String> {
        let guard = {
            let map = self.active.lock().map_err(|_| "构建锁异常".to_string())?;
            let entry = map
                .get(build_id)
                .ok_or_else(|| "找不到正在运行的构建任务".to_string())?;
            entry.cancel_requested.store(true, Ordering::SeqCst);
            entry.guard.clone()
        };
        platform::terminate_process_tree(&guard, 2000).await
    }

    pub fn list_builds(&self, project_id: Option<&str>, limit: usize) -> Result<Vec<BuildRecord>, String> {
        let mut records = self.db.list_build_history(project_id, limit)?;
        if let Ok(map) = self.active.lock() {
            for rec in &mut records {
                if let Some(live) = map.get(&rec.id) {
                    *rec = live.record.clone();
                }
            }
        }
        Ok(records)
    }

    pub fn get_build_logs(&self, build_id: &str, max_lines: usize) -> Result<Vec<RuntimeLogLine>, String> {
        let limit = max_lines.clamp(50, 5000);
        if let Ok(map) = self.active.lock() {
            if let Some(entry) = map.get(build_id) {
                if let Ok(buf) = entry.logs.lock() {
                    let skip = buf.len().saturating_sub(limit);
                    return Ok(buf.iter().skip(skip).cloned().collect());
                }
            }
        }
        let history = self.db.list_build_history(None, 200)?;
        if let Some(rec) = history.into_iter().find(|r| r.id == build_id) {
            return Ok(read_tail_logs(&PathBuf::from(rec.log_file_path), limit));
        }
        Ok(Vec::new())
    }

    pub fn export_build_logs(&self, build_id: &str, dest_path: &str) -> Result<usize, String> {
        let history = self.db.list_build_history(None, 200)?;
        let rec = history
            .into_iter()
            .find(|r| r.id == build_id)
            .ok_or_else(|| "找不到该构建记录".to_string())?;
        export_log_as_text(&PathBuf::from(rec.log_file_path), &PathBuf::from(dest_path))
    }

    pub fn stop_all_sync(&self) {
        let guards: Vec<PlatformProcessGuard> = {
            let Ok(mut map) = self.active.lock() else {
                return;
            };
            map.values_mut()
                .filter(|e| e.record.status == "running")
                .map(|e| {
                    e.cancel_requested.store(true, Ordering::SeqCst);
                    e.record.status = "cancelled".to_string();
                    e.record.finished_at = Some(chrono::Utc::now().to_rfc3339());
                    let _ = self.db.update_build_record(&e.record);
                    e.guard.clone()
                })
                .collect()
        };

        for guard in guards {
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
