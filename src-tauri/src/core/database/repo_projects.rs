use std::collections::BTreeMap;
use std::path::Path;

use rusqlite::{params, Connection, Row};
use uuid::Uuid;

use super::Database;
use crate::models::{Project, ProjectEnvRequirement, ProjectInput, ProjectTask, ProjectTaskInput};

fn load_tasks_for_project(conn: &Connection, project_id: &str) -> Result<Vec<ProjectTask>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, project_id, name, task_type, command, work_dir, port, env_vars, env_file, auto_open_browser, sort_order
             FROM project_tasks
             WHERE project_id = ?1
             ORDER BY sort_order ASC, name ASC",
        )
        .map_err(|e| format!("准备查询项目任务失败: {}", e))?;

    let rows = stmt
        .query_map(params![project_id], |row| {
            let env_str: String = row.get(7)?;
            let env_vars: BTreeMap<String, String> =
                serde_json::from_str(&env_str).unwrap_or_default();
            Ok(ProjectTask {
                id: row.get(0)?,
                project_id: row.get(1)?,
                name: row.get(2)?,
                task_type: row.get(3)?,
                command: row.get(4)?,
                work_dir: row.get(5)?,
                port: row.get::<_, Option<i64>>(6)?.map(|p| p as u16),
                env_vars,
                env_file: row.get(8)?,
                auto_open_browser: row.get::<_, i64>(9)? != 0,
                sort_order: row.get(10)?,
            })
        })
        .map_err(|e| format!("查询项目任务失败: {}", e))?;

    let mut result = Vec::new();
    for item in rows {
        result.push(item.map_err(|e| format!("解析项目任务失败: {}", e))?);
    }
    Ok(result)
}

fn map_project_row(conn: &Connection, row: &Row) -> Result<Project, String> {
    let id: String = row.get(0).map_err(|e| e.to_string())?;
    let path: String = row.get(4).map_err(|e| e.to_string())?;
    let tech_stack_str: String = row.get(6).map_err(|e| e.to_string())?;
    let tags_str: String = row.get(9).map_err(|e| e.to_string())?;
    let env_vars_str: String = row.get(14).map_err(|e| e.to_string())?;
    let build_env_vars_str: String = row.get(20).map_err(|e| e.to_string())?;
    let required_str: String = row.get(24).map_err(|e| e.to_string())?;

    let tasks = load_tasks_for_project(conn, &id)?;
    let path_exists = Path::new(&path).exists();

    Ok(Project {
        id,
        name: row.get(1).map_err(|e| e.to_string())?,
        description: row.get(2).map_err(|e| e.to_string())?,
        icon: row.get(3).map_err(|e| e.to_string())?,
        path,
        project_type: row.get(5).map_err(|e| e.to_string())?,
        tech_stack: serde_json::from_str(&tech_stack_str).unwrap_or_default(),
        package_manager: row.get(7).map_err(|e| e.to_string())?,
        category: row.get(8).map_err(|e| e.to_string())?,
        tags: serde_json::from_str(&tags_str).unwrap_or_default(),
        is_favorite: row.get::<_, i64>(10).map_err(|e| e.to_string())? != 0,
        start_command: row.get(11).map_err(|e| e.to_string())?,
        work_dir: row.get(12).map_err(|e| e.to_string())?,
        default_port: row
            .get::<_, Option<i64>>(13)
            .map_err(|e| e.to_string())?
            .map(|p| p as u16),
        env_vars: serde_json::from_str(&env_vars_str).unwrap_or_default(),
        env_file: row.get(15).map_err(|e| e.to_string())?,
        local_url: row.get(16).map_err(|e| e.to_string())?,
        build_command: row.get(17).map_err(|e| e.to_string())?,
        build_work_dir: row.get(18).map_err(|e| e.to_string())?,
        build_output_dir: row.get(19).map_err(|e| e.to_string())?,
        build_env_vars: serde_json::from_str(&build_env_vars_str).unwrap_or_default(),
        default_editor: row.get(21).map_err(|e| e.to_string())?,
        default_browser: row.get(22).map_err(|e| e.to_string())?,
        editor_open_mode: row.get(23).map_err(|e| e.to_string())?,
        required_runtimes: serde_json::from_str::<Vec<ProjectEnvRequirement>>(&required_str)
            .unwrap_or_default(),
        tasks,
        path_exists,
        last_opened_at: row.get(25).map_err(|e| e.to_string())?,
        created_at: row.get(26).map_err(|e| e.to_string())?,
        updated_at: row.get(27).map_err(|e| e.to_string())?,
    })
}

const PROJECT_SELECT_SQL: &str = "
    SELECT id, name, description, icon, path, project_type, tech_stack, package_manager,
           category, tags, is_favorite, start_command, work_dir, default_port, env_vars,
           env_file, local_url, build_command, build_work_dir, build_output_dir,
           build_env_vars, default_editor, default_browser, editor_open_mode,
           required_runtimes, last_opened_at, created_at, updated_at
    FROM projects
";

impl Database {
    pub fn list_projects(&self) -> Result<Vec<Project>, String> {
        self.with_conn(|conn| {
            let sql = format!(
                "{} ORDER BY is_favorite DESC, COALESCE(last_opened_at, updated_at) DESC",
                PROJECT_SELECT_SQL
            );
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| format!("准备查询项目列表失败: {}", e))?;
            let mut rows = stmt
                .query([])
                .map_err(|e| format!("执行查询项目列表失败: {}", e))?;

            let mut projects = Vec::new();
            while let Some(row) = rows.next().map_err(|e| format!("读取项目行失败: {}", e))? {
                projects.push(map_project_row(conn, row)?);
            }
            Ok(projects)
        })
    }

    pub fn get_project(&self, project_id: &str) -> Result<Project, String> {
        self.with_conn(|conn| {
            let sql = format!("{} WHERE id = ?1", PROJECT_SELECT_SQL);
            let mut stmt = conn
                .prepare(&sql)
                .map_err(|e| format!("准备查询项目失败: {}", e))?;
            let mut rows = stmt
                .query(params![project_id])
                .map_err(|e| format!("查询项目失败: {}", e))?;
            if let Some(row) = rows.next().map_err(|e| e.to_string())? {
                map_project_row(conn, row)
            } else {
                Err(format!("找不到项目: {}", project_id))
            }
        })
    }

    pub fn create_project(&self, input: &ProjectInput) -> Result<Project, String> {
        let id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();
        let tech_stack = serde_json::to_string(&input.tech_stack.clone().unwrap_or_default())
            .unwrap_or_else(|_| "[]".to_string());
        let tags = serde_json::to_string(&input.tags.clone().unwrap_or_default())
            .unwrap_or_else(|_| "[]".to_string());
        let env_vars = serde_json::to_string(&input.env_vars.clone().unwrap_or_default())
            .unwrap_or_else(|_| "{}".to_string());
        let build_env_vars =
            serde_json::to_string(&input.build_env_vars.clone().unwrap_or_default())
                .unwrap_or_else(|_| "{}".to_string());
        let required_runtimes =
            serde_json::to_string(&input.required_runtimes.clone().unwrap_or_default())
                .unwrap_or_else(|_| "[]".to_string());

        let start_command = input.start_command.clone().unwrap_or_default();
        let work_dir = input.work_dir.clone().unwrap_or_default();

        self.with_conn_mut(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("开启创建项目事务失败: {}", e))?;

            tx.execute(
                "INSERT INTO projects (
                    id, name, description, icon, path, project_type, tech_stack, package_manager,
                    category, tags, is_favorite, start_command, work_dir, default_port, env_vars,
                    env_file, local_url, build_command, build_work_dir, build_output_dir,
                    build_env_vars, default_editor, default_browser, editor_open_mode,
                    required_runtimes, last_opened_at, created_at, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                    ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                    ?16, ?17, ?18, ?19, ?20,
                    ?21, ?22, ?23, ?24,
                    ?25, ?26, ?27, ?28
                )",
                params![
                    &id,
                    input.name.trim(),
                    input.description.clone().unwrap_or_default(),
                    input.icon.clone().unwrap_or_else(|| "globe".to_string()),
                    input.path.trim(),
                    input.project_type.trim(),
                    tech_stack,
                    input.package_manager,
                    input
                        .category
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "General".to_string()),
                    tags,
                    if input.is_favorite.unwrap_or(false) { 1 } else { 0 },
                    &start_command,
                    &work_dir,
                    input.default_port.map(|p| p as i64),
                    env_vars,
                    input.env_file.clone().unwrap_or_default(),
                    input.local_url.clone().unwrap_or_default(),
                    input.build_command.clone().unwrap_or_default(),
                    input.build_work_dir.clone().unwrap_or_default(),
                    input
                        .build_output_dir
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "dist".to_string()),
                    build_env_vars,
                    input.default_editor.clone().unwrap_or_default(),
                    input.default_browser.clone().unwrap_or_default(),
                    input
                        .editor_open_mode
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| "workspace".to_string()),
                    required_runtimes,
                    &now,
                    &now,
                    &now,
                ],
            )
            .map_err(|e| {
                if e.to_string().contains("UNIQUE constraint failed: projects.path") {
                    "该项目目录已存在于 BaseOne 中，请勿重复添加".to_string()
                } else {
                    format!("保存项目失败: {}", e)
                }
            })?;

            let tasks_to_insert: Vec<ProjectTaskInput> = match &input.tasks {
                Some(list) if !list.is_empty() => list.clone(),
                _ if !start_command.trim().is_empty() => vec![ProjectTaskInput {
                    id: None,
                    name: "Development".to_string(),
                    task_type: "dev".to_string(),
                    command: start_command.clone(),
                    work_dir: Some(work_dir.clone()),
                    port: input.default_port,
                    env_vars: input.env_vars.clone(),
                    env_file: input.env_file.clone(),
                    auto_open_browser: Some(false),
                    sort_order: Some(0),
                }],
                _ => Vec::new(),
            };

            for (idx, task) in tasks_to_insert.iter().enumerate() {
                let task_id = task
                    .id
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| Uuid::new_v4().to_string());
                let task_env =
                    serde_json::to_string(&task.env_vars.clone().unwrap_or_default())
                        .unwrap_or_else(|_| "{}".to_string());
                tx.execute(
                    "INSERT INTO project_tasks (
                        id, project_id, name, task_type, command, work_dir, port,
                        env_vars, env_file, auto_open_browser, sort_order
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        task_id,
                        &id,
                        task.name.trim(),
                        task.task_type.trim(),
                        task.command.trim(),
                        task.work_dir.clone().unwrap_or_default(),
                        task.port.map(|p| p as i64),
                        task_env,
                        task.env_file.clone().unwrap_or_default(),
                        if task.auto_open_browser.unwrap_or(false) { 1 } else { 0 },
                        task.sort_order.unwrap_or(idx as i32),
                    ],
                )
                .map_err(|e| format!("保存项目任务失败: {}", e))?;
            }

            tx.commit()
                .map_err(|e| format!("提交项目事务失败: {}", e))?;
            Ok(())
        })?;

        self.get_project(&id)
    }

    pub fn update_project(&self, project_id: &str, input: &ProjectInput) -> Result<Project, String> {
        let now = chrono::Utc::now().to_rfc3339();
        let tech_stack = serde_json::to_string(&input.tech_stack.clone().unwrap_or_default())
            .unwrap_or_else(|_| "[]".to_string());
        let tags = serde_json::to_string(&input.tags.clone().unwrap_or_default())
            .unwrap_or_else(|_| "[]".to_string());
        let env_vars = serde_json::to_string(&input.env_vars.clone().unwrap_or_default())
            .unwrap_or_else(|_| "{}".to_string());
        let build_env_vars =
            serde_json::to_string(&input.build_env_vars.clone().unwrap_or_default())
                .unwrap_or_else(|_| "{}".to_string());
        let required_runtimes =
            serde_json::to_string(&input.required_runtimes.clone().unwrap_or_default())
                .unwrap_or_else(|_| "[]".to_string());

        self.with_conn_mut(|conn| {
            let tx = conn
                .transaction()
                .map_err(|e| format!("开启更新事务失败: {}", e))?;

            let affected = tx
                .execute(
                    "UPDATE projects SET
                        name = ?2, description = ?3, icon = ?4, path = ?5, project_type = ?6,
                        tech_stack = ?7, package_manager = ?8, category = ?9, tags = ?10,
                        is_favorite = ?11, start_command = ?12, work_dir = ?13, default_port = ?14,
                        env_vars = ?15, env_file = ?16, local_url = ?17, build_command = ?18,
                        build_work_dir = ?19, build_output_dir = ?20, build_env_vars = ?21,
                        default_editor = ?22, default_browser = ?23, editor_open_mode = ?24,
                        required_runtimes = ?25, updated_at = ?26
                     WHERE id = ?1",
                    params![
                        project_id,
                        input.name.trim(),
                        input.description.clone().unwrap_or_default(),
                        input.icon.clone().unwrap_or_else(|| "globe".to_string()),
                        input.path.trim(),
                        input.project_type.trim(),
                        tech_stack,
                        input.package_manager,
                        input
                            .category
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| "General".to_string()),
                        tags,
                        if input.is_favorite.unwrap_or(false) { 1 } else { 0 },
                        input.start_command.clone().unwrap_or_default(),
                        input.work_dir.clone().unwrap_or_default(),
                        input.default_port.map(|p| p as i64),
                        env_vars,
                        input.env_file.clone().unwrap_or_default(),
                        input.local_url.clone().unwrap_or_default(),
                        input.build_command.clone().unwrap_or_default(),
                        input.build_work_dir.clone().unwrap_or_default(),
                        input
                            .build_output_dir
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| "dist".to_string()),
                        build_env_vars,
                        input.default_editor.clone().unwrap_or_default(),
                        input.default_browser.clone().unwrap_or_default(),
                        input
                            .editor_open_mode
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| "workspace".to_string()),
                        required_runtimes,
                        &now,
                    ],
                )
                .map_err(|e| format!("更新项目失败: {}", e))?;

            if affected == 0 {
                return Err(format!("找不到要更新的项目: {}", project_id));
            }

            if let Some(tasks) = &input.tasks {
                tx.execute(
                    "DELETE FROM project_tasks WHERE project_id = ?1",
                    params![project_id],
                )
                .map_err(|e| format!("清理旧任务失败: {}", e))?;

                for (idx, task) in tasks.iter().enumerate() {
                    let task_id = task
                        .id
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| Uuid::new_v4().to_string());
                    let task_env =
                        serde_json::to_string(&task.env_vars.clone().unwrap_or_default())
                            .unwrap_or_else(|_| "{}".to_string());
                    tx.execute(
                        "INSERT INTO project_tasks (
                            id, project_id, name, task_type, command, work_dir, port,
                            env_vars, env_file, auto_open_browser, sort_order
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        params![
                            task_id,
                            project_id,
                            task.name.trim(),
                            task.task_type.trim(),
                            task.command.trim(),
                            task.work_dir.clone().unwrap_or_default(),
                            task.port.map(|p| p as i64),
                            task_env,
                            task.env_file.clone().unwrap_or_default(),
                            if task.auto_open_browser.unwrap_or(false) { 1 } else { 0 },
                            task.sort_order.unwrap_or(idx as i32),
                        ],
                    )
                    .map_err(|e| format!("保存项目任务失败: {}", e))?;
                }
            }

            tx.commit()
                .map_err(|e| format!("提交项目更新失败: {}", e))?;
            Ok(())
        })?;

        self.get_project(project_id)
    }

    pub fn delete_project(&self, project_id: &str) -> Result<(), String> {
        self.with_conn(|conn| {
            conn.execute("DELETE FROM projects WHERE id = ?1", params![project_id])
                .map_err(|e| format!("删除项目记录失败: {}", e))?;
            Ok(())
        })
    }

    pub fn toggle_project_favorite(&self, project_id: &str) -> Result<Project, String> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE projects SET is_favorite = CASE WHEN is_favorite = 1 THEN 0 ELSE 1 END, updated_at = ?2 WHERE id = ?1",
                params![project_id, now],
            )
            .map_err(|e| format!("切换收藏状态失败: {}", e))?;
            Ok(())
        })?;
        self.get_project(project_id)
    }

    pub fn touch_project_last_opened(&self, project_id: &str) -> Result<(), String> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE projects SET last_opened_at = ?2 WHERE id = ?1",
                params![project_id, now],
            )
            .map_err(|e| format!("更新最近使用时间失败: {}", e))?;
            Ok(())
        })
    }

    pub fn relocate_project(&self, project_id: &str, new_path: &str) -> Result<Project, String> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn(|conn| {
            conn.execute(
                "UPDATE projects SET path = ?2, updated_at = ?3 WHERE id = ?1",
                params![project_id, new_path.trim(), now],
            )
            .map_err(|e| format!("重新定位项目路径失败: {}", e))?;
            Ok(())
        })?;
        self.get_project(project_id)
    }

    /// 运行时从真实控制台输出捕获到实际监听端口后，自动校准项目的默认端口与本地访问地址
    pub fn sync_project_detected_port(
        &self,
        project_id: &str,
        task_id: Option<&str>,
        port: u16,
        detected_url: &str,
    ) -> Result<bool, String> {
        let now = chrono::Utc::now().to_rfc3339();
        self.with_conn_mut(|conn| {
            let current: Result<(Option<i64>, String), _> = conn.query_row(
                "SELECT default_port, local_url FROM projects WHERE id = ?1",
                params![project_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            );
            let Ok((cur_port, cur_url)) = current else {
                return Ok(false);
            };

            let port_i64 = port as i64;
            let mut changed = false;

            if cur_port != Some(port_i64) || cur_url.trim().is_empty() || cur_url != detected_url {
                conn.execute(
                    "UPDATE projects SET default_port = ?2, local_url = ?3, updated_at = ?4 WHERE id = ?1",
                    params![project_id, port_i64, detected_url, &now],
                )
                .map_err(|e| format!("自动校准项目端口失败: {}", e))?;
                changed = true;
            }

            if let Some(tid) = task_id {
                let _ = conn.execute(
                    "UPDATE project_tasks SET port = ?2 WHERE id = ?1 AND (port IS NULL OR port != ?2)",
                    params![tid, port_i64],
                );
            }

            Ok(changed)
        })
    }
}
