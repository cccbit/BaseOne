use rusqlite::params;

use super::Database;
use crate::models::{BuildRecord, EnvironmentInfo};

impl Database {
    pub fn upsert_environments(&self, envs: &[EnvironmentInfo]) -> Result<(), String> {
        self.with_conn_mut(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("开启环境保存事务失败: {}", e))?;
            for env in envs {
                let paths_json =
                    serde_json::to_string(&env.detected_paths).unwrap_or_else(|_| "[]".to_string());
                tx.execute(
                    "INSERT INTO environments (
                        id, name, category, phase, installed, version, executable_path,
                        healthy, multiple_versions, detected_paths, path_configured, details, checked_at
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                    ON CONFLICT(id) DO UPDATE SET
                        name = excluded.name,
                        category = excluded.category,
                        phase = excluded.phase,
                        installed = excluded.installed,
                        version = excluded.version,
                        executable_path = excluded.executable_path,
                        healthy = excluded.healthy,
                        multiple_versions = excluded.multiple_versions,
                        detected_paths = excluded.detected_paths,
                        path_configured = excluded.path_configured,
                        details = excluded.details,
                        checked_at = excluded.checked_at",
                    params![
                        &env.id,
                        &env.name,
                        &env.category,
                        env.phase as i64,
                        if env.installed { 1 } else { 0 },
                        &env.version,
                        &env.executable_path,
                        if env.healthy { 1 } else { 0 },
                        if env.multiple_versions { 1 } else { 0 },
                        paths_json,
                        if env.path_configured { 1 } else { 0 },
                        &env.details,
                        &env.checked_at,
                    ],
                )
                .map_err(|e| format!("保存环境 {} 失败: {}", env.id, e))?;
            }
            tx.commit()
                .map_err(|e| format!("提交环境保存事务失败: {}", e))?;
            Ok(())
        })
    }

    pub fn load_cached_environments(
        &self,
        guide_resolver: impl Fn(&str) -> crate::models::EnvironmentInstallGuide,
    ) -> Result<Vec<EnvironmentInfo>, String> {
        self.with_conn(|conn| {
            let mut stmt = conn
                .prepare(
                    "SELECT id, name, category, phase, installed, version, executable_path,
                            healthy, multiple_versions, detected_paths, path_configured, details, checked_at
                     FROM environments
                     ORDER BY phase ASC, name ASC",
                )
                .map_err(|e| format!("查询缓存环境失败: {}", e))?;

            let rows = stmt
                .query_map([], |row| {
                    let id: String = row.get(0)?;
                    let paths_str: String = row.get(9)?;
                    let detected_paths: Vec<String> =
                        serde_json::from_str(&paths_str).unwrap_or_default();
                    let install_guide = guide_resolver(&id);
                    Ok(EnvironmentInfo {
                        id,
                        name: row.get(1)?,
                        category: row.get(2)?,
                        phase: row.get::<_, i64>(3)? as u8,
                        installed: row.get::<_, i64>(4)? != 0,
                        version: row.get(5)?,
                        executable_path: row.get(6)?,
                        healthy: row.get::<_, i64>(7)? != 0,
                        multiple_versions: row.get::<_, i64>(8)? != 0,
                        detected_paths,
                        path_configured: row.get::<_, i64>(10)? != 0,
                        details: row.get(11)?,
                        checked_at: row.get(12)?,
                        install_guide,
                    })
                })
                .map_err(|e| format!("读取缓存环境失败: {}", e))?;

            let mut list = Vec::new();
            for r in rows {
                list.push(r.map_err(|e| e.to_string())?);
            }
            Ok(list)
        })
    }

    pub fn insert_build_record(&self, rec: &BuildRecord) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "INSERT INTO build_history (
                    id, project_id, project_name, command, work_dir, output_dir,
                    resolved_output_path, status, exit_code, duration_ms,
                    output_exists, output_file_count, output_size_bytes,
                    log_file_path, started_at, finished_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
                params![
                    &rec.id,
                    &rec.project_id,
                    &rec.project_name,
                    &rec.command,
                    &rec.work_dir,
                    &rec.output_dir,
                    &rec.resolved_output_path,
                    &rec.status,
                    rec.exit_code,
                    rec.duration_ms,
                    if rec.output_exists { 1 } else { 0 },
                    rec.output_file_count as i64,
                    rec.output_size_bytes as i64,
                    &rec.log_file_path,
                    &rec.started_at,
                    &rec.finished_at,
                ],
            )
            .map_err(|e| format!("插入构建记录失败: {}", e))?;
            Ok(())
        })
    }

    pub fn update_build_record(&self, rec: &BuildRecord) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE build_history SET
                    status = ?2, exit_code = ?3, duration_ms = ?4,
                    output_exists = ?5, output_file_count = ?6, output_size_bytes = ?7,
                    resolved_output_path = ?8, finished_at = ?9
                 WHERE id = ?1",
                params![
                    &rec.id,
                    &rec.status,
                    rec.exit_code,
                    rec.duration_ms,
                    if rec.output_exists { 1 } else { 0 },
                    rec.output_file_count as i64,
                    rec.output_size_bytes as i64,
                    &rec.resolved_output_path,
                    &rec.finished_at,
                ],
            )
            .map_err(|e| format!("更新构建记录失败: {}", e))?;
            Ok(())
        })
    }

    pub fn list_build_history(
        &self,
        project_id: Option<&str>,
        limit: usize,
    ) -> Result<Vec<BuildRecord>, String> {
        self.with_conn(|conn| {
            let sql = if project_id.is_some() {
                "SELECT id, project_id, project_name, command, work_dir, output_dir,
                        resolved_output_path, status, exit_code, duration_ms,
                        output_exists, output_file_count, output_size_bytes,
                        log_file_path, started_at, finished_at
                 FROM build_history
                 WHERE project_id = ?1
                 ORDER BY started_at DESC
                 LIMIT ?2"
            } else {
                "SELECT id, project_id, project_name, command, work_dir, output_dir,
                        resolved_output_path, status, exit_code, duration_ms,
                        output_exists, output_file_count, output_size_bytes,
                        log_file_path, started_at, finished_at
                 FROM build_history
                 ORDER BY started_at DESC
                 LIMIT ?1"
            };

            let mut stmt = conn
                .prepare(sql)
                .map_err(|e| format!("查询构建历史失败: {}", e))?;

            let mapper = |row: &rusqlite::Row| {
                Ok(BuildRecord {
                    id: row.get(0)?,
                    project_id: row.get(1)?,
                    project_name: row.get(2)?,
                    command: row.get(3)?,
                    work_dir: row.get(4)?,
                    output_dir: row.get(5)?,
                    resolved_output_path: row.get(6)?,
                    status: row.get(7)?,
                    exit_code: row.get(8)?,
                    duration_ms: row.get(9)?,
                    output_exists: row.get::<_, i64>(10)? != 0,
                    output_file_count: row.get::<_, i64>(11)? as u64,
                    output_size_bytes: row.get::<_, i64>(12)? as u64,
                    log_file_path: row.get(13)?,
                    started_at: row.get(14)?,
                    finished_at: row.get(15)?,
                })
            };

            let mut list = Vec::new();
            if let Some(pid) = project_id {
                let rows = stmt
                    .query_map(params![pid, limit as i64], mapper)
                    .map_err(|e| format!("读取构建历史失败: {}", e))?;
                for r in rows {
                    list.push(r.map_err(|e| e.to_string())?);
                }
            } else {
                let rows = stmt
                    .query_map(params![limit as i64], mapper)
                    .map_err(|e| format!("读取构建历史失败: {}", e))?;
                for r in rows {
                    list.push(r.map_err(|e| e.to_string())?);
                }
            }
            Ok(list)
        })
    }
}
