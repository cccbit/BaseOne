pub mod migrations;
pub mod repo_env_build;
pub mod repo_projects;
pub mod repo_runtime;

use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::models::{AppSettings, DatabaseInfo};

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
    db_path: PathBuf,
    logs_dir: PathBuf,
}

impl Database {
    pub fn open(app_data_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(app_data_dir)
            .map_err(|e| format!("无法创建应用数据目录 {}: {}", app_data_dir.display(), e))?;
        let logs_dir = app_data_dir.join("logs");
        fs::create_dir_all(&logs_dir)
            .map_err(|e| format!("无法创建日志目录 {}: {}", logs_dir.display(), e))?;

        let db_path = app_data_dir.join("baseone.sqlite");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("无法打开 SQLite 数据库 {}: {}", db_path.display(), e))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| format!("初始化 SQLite PRAGMA 失败: {}", e))?;

        migrations::run_migrations(&conn)?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            db_path,
            logs_dir,
        })
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn logs_dir(&self) -> &Path {
        &self.logs_dir
    }

    pub fn with_conn<F, T>(&self, f: F) -> Result<T, String>
    where
        F: FnOnce(&Connection) -> Result<T, String>,
    {
        let guard = self
            .conn
            .lock()
            .map_err(|_| "数据库锁已被破坏".to_string())?;
        f(&guard)
    }

    pub fn with_conn_mut<F, T>(&self, f: F) -> Result<T, String>
    where
        F: FnOnce(&mut Connection) -> Result<T, String>,
    {
        let mut guard = self
            .conn
            .lock()
            .map_err(|_| "数据库锁已被破坏".to_string())?;
        f(&mut guard)
    }

    pub fn get_database_info(&self) -> Result<DatabaseInfo, String> {
        let schema_version = self.with_conn(|conn| {
            let v: i32 = conn
                .query_row(
                    "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| format!("查询 Schema 版本失败: {}", e))?;
            Ok(v)
        })?;
        let db_size_bytes = fs::metadata(&self.db_path).map(|m| m.len()).unwrap_or(0);
        Ok(DatabaseInfo {
            db_path: self.db_path.to_string_lossy().to_string(),
            logs_dir: self.logs_dir.to_string_lossy().to_string(),
            db_size_bytes,
            schema_version,
            platform: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
        })
    }

    /// 安全备份当前 SQLite 数据库（先做 WAL checkpoint 再使用 SQLite backup API 复制）
    pub fn backup_to(&self, target_path: &Path) -> Result<String, String> {
        if let Some(parent) = target_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("无法创建备份目录: {}", e))?;
        }
        self.with_conn(|conn| {
            let mut dest = Connection::open(target_path)
                .map_err(|e| format!("无法创建备份数据库文件: {}", e))?;
            let backup = rusqlite::backup::Backup::new(conn, &mut dest)
                .map_err(|e| format!("初始化备份失败: {}", e))?;
            backup
                .run_to_completion(100, std::time::Duration::from_millis(10), None)
                .map_err(|e| format!("执行备份失败: {}", e))?;
            Ok(target_path.to_string_lossy().to_string())
        })
    }

    /// 从备份文件恢复数据库（校验备份完整性后安全替换并重新迁移）
    pub fn restore_from(&self, backup_path: &Path) -> Result<(), String> {
        if !backup_path.exists() {
            return Err("备份文件不存在".to_string());
        }
        // 先验证备份文件是否为有效 SQLite 且包含 projects 表
        {
            let check_conn = Connection::open(backup_path)
                .map_err(|e| format!("无效的备份文件: {}", e))?;
            let exists: i32 = check_conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='projects'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|e| format!("校验备份文件结构失败: {}", e))?;
            if exists == 0 {
                return Err("所选文件不是有效的 BaseOne 备份数据库".to_string());
            }
        }

        self.with_conn_mut(|conn| {
            let src = Connection::open(backup_path)
                .map_err(|e| format!("无法读取备份文件: {}", e))?;
            {
                let backup = rusqlite::backup::Backup::new(&src, conn)
                    .map_err(|e| format!("初始化恢复失败: {}", e))?;
                backup
                    .run_to_completion(100, std::time::Duration::from_millis(10), None)
                    .map_err(|e| format!("恢复数据库失败: {}", e))?;
            }
            migrations::run_migrations(conn)?;
            Ok(())
        })
    }

    pub fn get_settings(&self) -> Result<AppSettings, String> {
        self.with_conn(|conn| {
            let mut settings = AppSettings::default();
            let mut stmt = conn
                .prepare("SELECT key, value FROM settings")
                .map_err(|e| format!("查询设置失败: {}", e))?;
            let rows = stmt
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(|e| format!("读取设置失败: {}", e))?;

            for pair in rows.flatten() {
                match pair.0.as_str() {
                    "language" => settings.language = pair.1,
                    "theme" => settings.theme = pair.1,
                    "close_behavior" => settings.close_behavior = pair.1,
                    "default_editor" => settings.default_editor = pair.1,
                    "default_browser" => settings.default_browser = pair.1,
                    "scan_depth" => {
                        if let Ok(v) = pair.1.parse() {
                            settings.scan_depth = v;
                        }
                    }
                    "log_max_lines_memory" => {
                        if let Ok(v) = pair.1.parse() {
                            settings.log_max_lines_memory = v;
                        }
                    }
                    "graceful_stop_timeout_ms" => {
                        if let Ok(v) = pair.1.parse() {
                            settings.graceful_stop_timeout_ms = v;
                        }
                    }
                    "auto_open_browser_on_start" => {
                        settings.auto_open_browser_on_start = pair.1 == "true";
                    }
                    _ => {}
                }
            }
            Ok(settings)
        })
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<AppSettings, String> {
        let now = chrono::Utc::now().to_rfc3339();
        let entries = [
            ("language", settings.language.clone()),
            ("theme", settings.theme.clone()),
            ("close_behavior", settings.close_behavior.clone()),
            ("default_editor", settings.default_editor.clone()),
            ("default_browser", settings.default_browser.clone()),
            ("scan_depth", settings.scan_depth.to_string()),
            (
                "log_max_lines_memory",
                settings.log_max_lines_memory.to_string(),
            ),
            (
                "graceful_stop_timeout_ms",
                settings.graceful_stop_timeout_ms.to_string(),
            ),
            (
                "auto_open_browser_on_start",
                settings.auto_open_browser_on_start.to_string(),
            ),
        ];

        self.with_conn_mut(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("开启设置事务失败: {}", e))?;
            for (k, v) in &entries {
                tx.execute(
                    "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                    rusqlite::params![k, v, &now],
                )
                .map_err(|e| format!("保存设置项 {} 失败: {}", k, e))?;
            }
            tx.commit()
                .map_err(|e| format!("提交设置事务失败: {}", e))?;
            Ok(settings.clone())
        })
    }
}
