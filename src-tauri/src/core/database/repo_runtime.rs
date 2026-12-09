use rusqlite::params;

use super::Database;
use crate::models::RuntimeSession;

impl Database {
    pub fn insert_runtime_session(&self, session: &RuntimeSession) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO runtime_sessions (
                    id, project_id, project_name, task_id, task_name, command, work_dir,
                    pid, port, detected_url, status, exit_code, log_file_path, started_at, stopped_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    &session.id,
                    &session.project_id,
                    &session.project_name,
                    &session.task_id,
                    &session.task_name,
                    &session.command,
                    &session.work_dir,
                    session.pid.map(|p| p as i64),
                    session.port.map(|p| p as i64),
                    &session.detected_url,
                    &session.status,
                    session.exit_code,
                    &session.log_file_path,
                    &session.started_at,
                    &session.stopped_at,
                ],
            )
            .map_err(|e| format!("保存运行会话失败: {}", e))?;
            Ok(())
        })
    }

    pub fn update_runtime_session(&self, session: &RuntimeSession) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE runtime_sessions SET
                    pid = ?2, port = ?3, detected_url = ?4, status = ?5,
                    exit_code = ?6, stopped_at = ?7
                 WHERE id = ?1",
                params![
                    &session.id,
                    session.pid.map(|p| p as i64),
                    session.port.map(|p| p as i64),
                    &session.detected_url,
                    &session.status,
                    session.exit_code,
                    &session.stopped_at,
                ],
            )
            .map_err(|e| format!("更新运行会话失败: {}", e))?;
            Ok(())
        })
    }

    pub fn list_runtime_sessions(&self, limit: usize) -> Result<Vec<RuntimeSession>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, project_id, project_name, task_id, task_name, command, work_dir,
                            pid, port, detected_url, status, exit_code, log_file_path, started_at, stopped_at
                     FROM runtime_sessions
                     ORDER BY started_at DESC
                     LIMIT ?1",
                )
                .map_err(|e| format!("查询运行会话失败: {}", e))?;

            let rows = stmt
                .query_map(params![limit as i64], |row| {
                    Ok(RuntimeSession {
                        id: row.get(0)?,
                        project_id: row.get(1)?,
                        project_name: row.get(2)?,
                        task_id: row.get(3)?,
                        task_name: row.get(4)?,
                        command: row.get(5)?,
                        work_dir: row.get(6)?,
                        pid: row.get::<_, Option<i64>>(7)?.map(|v| v as u32),
                        port: row.get::<_, Option<i64>>(8)?.map(|v| v as u16),
                        detected_url: row.get(9)?,
                        status: row.get(10)?,
                        exit_code: row.get(11)?,
                        log_file_path: row.get(12)?,
                        started_at: row.get(13)?,
                        stopped_at: row.get(14)?,
                    })
                })
                .map_err(|e| format!("读取运行会话失败: {}", e))?;

            let mut list = Vec::new();
            for item in rows {
                list.push(item.map_err(|e| e.to_string())?);
            }
            Ok(list)
        })
    }

    /// 应用启动时，将上次异常退出遗留的 running/starting/stopping 会话标记为 stale
    pub fn mark_stale_sessions_on_boot(&self) -> Result<usize, String> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let count = conn
                .execute(
                    "UPDATE runtime_sessions
                     SET status = 'stale', stopped_at = COALESCE(stopped_at, ?1)
                     WHERE status IN ('starting', 'running', 'stopping')",
                    params![now],
                )
                .map_err(|e| format!("清理失效运行记录失败: {}", e))?;
            Ok(count)
        })
    }

    /// 将上次异常退出遗留的 running 构建标记为 failed
    pub fn mark_stale_builds_on_boot(&self) -> Result<usize, String> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            let count = conn
                .execute(
                    "UPDATE build_history
                     SET status = 'failed', finished_at = COALESCE(finished_at, ?1)
                     WHERE status = 'running'",
                    params![now],
                )
                .map_err(|e| format!("清理中断构建记录失败: {}", e))?;
            Ok(count)
        })
    }

    /// 清除所有非运行中（stopped / failed / stale）的历史运行会话，返回被删除的记录数与待清理日志路径
    pub fn clear_stopped_runtime_sessions(&self) -> Result<(usize, Vec<String>), String> {
        self.with_conn_mut(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("开启清理会话事务失败: {}", e))?;

            let mut log_paths = Vec::new();
            {
                let mut stmt = tx
                    .prepare(
                        "SELECT log_file_path FROM runtime_sessions
                         WHERE status NOT IN ('starting', 'running', 'stopping')",
                    )
                    .map_err(|e| format!("查询历史会话日志路径失败: {}", e))?;
                let rows = stmt
                    .query_map([], |row| row.get::<_, String>(0))
                    .map_err(|e| format!("读取历史会话日志路径失败: {}", e))?;
                for p in rows.flatten() {
                    if !p.is_empty() {
                        log_paths.push(p);
                    }
                }
            }

            let count = tx
                .execute(
                    "DELETE FROM runtime_sessions
                     WHERE status NOT IN ('starting', 'running', 'stopping')",
                    [],
                )
                .map_err(|e| format!("清除历史运行记录失败: {}", e))?;

            tx.commit()
                .map_err(|e| format!("提交清理会话事务失败: {}", e))?;

            Ok((count, log_paths))
        })
    }

    /// 删除单条非活跃运行记录
    pub fn delete_runtime_session(&self, session_id: &str) -> Result<Option<String>, String> {
        self.with_conn_mut(|conn| {
            let log_path: Option<String> = conn
                .query_row(
                    "SELECT log_file_path FROM runtime_sessions
                     WHERE id = ?1 AND status NOT IN ('starting', 'running', 'stopping')",
                    params![session_id],
                    |r| r.get(0),
                )
                .ok();
            conn.execute(
                "DELETE FROM runtime_sessions
                 WHERE id = ?1 AND status NOT IN ('starting', 'running', 'stopping')",
                params![session_id],
            )
            .map_err(|e| format!("删除运行记录失败: {}", e))?;
            Ok(log_path)
        })
    }
}
