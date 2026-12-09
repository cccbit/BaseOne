use rusqlite::Connection;

struct Migration {
    version: i32,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: r#"
        CREATE TABLE IF NOT EXISTS projects (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            icon TEXT NOT NULL DEFAULT 'globe',
            path TEXT NOT NULL UNIQUE,
            project_type TEXT NOT NULL DEFAULT 'custom',
            tech_stack TEXT NOT NULL DEFAULT '[]',
            package_manager TEXT,
            category TEXT NOT NULL DEFAULT 'General',
            tags TEXT NOT NULL DEFAULT '[]',
            is_favorite INTEGER NOT NULL DEFAULT 0,
            start_command TEXT NOT NULL DEFAULT '',
            work_dir TEXT NOT NULL DEFAULT '',
            default_port INTEGER,
            env_vars TEXT NOT NULL DEFAULT '{}',
            env_file TEXT NOT NULL DEFAULT '',
            local_url TEXT NOT NULL DEFAULT '',
            build_command TEXT NOT NULL DEFAULT '',
            build_work_dir TEXT NOT NULL DEFAULT '',
            build_output_dir TEXT NOT NULL DEFAULT 'dist',
            build_env_vars TEXT NOT NULL DEFAULT '{}',
            default_editor TEXT NOT NULL DEFAULT '',
            default_browser TEXT NOT NULL DEFAULT '',
            editor_open_mode TEXT NOT NULL DEFAULT 'workspace',
            required_runtimes TEXT NOT NULL DEFAULT '[]',
            last_opened_at TEXT,
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_projects_updated_at ON projects(updated_at DESC);
        CREATE INDEX IF NOT EXISTS idx_projects_favorite ON projects(is_favorite);

        CREATE TABLE IF NOT EXISTS project_tasks (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            name TEXT NOT NULL,
            task_type TEXT NOT NULL DEFAULT 'dev',
            command TEXT NOT NULL,
            work_dir TEXT NOT NULL DEFAULT '',
            port INTEGER,
            env_vars TEXT NOT NULL DEFAULT '{}',
            env_file TEXT NOT NULL DEFAULT '',
            auto_open_browser INTEGER NOT NULL DEFAULT 0,
            sort_order INTEGER NOT NULL DEFAULT 0,
            FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_project_tasks_project_id ON project_tasks(project_id);

        CREATE TABLE IF NOT EXISTS environments (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            category TEXT NOT NULL DEFAULT 'runtime',
            phase INTEGER NOT NULL DEFAULT 1,
            installed INTEGER NOT NULL DEFAULT 0,
            version TEXT,
            executable_path TEXT,
            healthy INTEGER NOT NULL DEFAULT 0,
            multiple_versions INTEGER NOT NULL DEFAULT 0,
            detected_paths TEXT NOT NULL DEFAULT '[]',
            path_configured INTEGER NOT NULL DEFAULT 0,
            details TEXT NOT NULL DEFAULT '',
            checked_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS runtime_sessions (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            project_name TEXT NOT NULL,
            task_id TEXT,
            task_name TEXT NOT NULL,
            command TEXT NOT NULL,
            work_dir TEXT NOT NULL,
            pid INTEGER,
            port INTEGER,
            detected_url TEXT,
            status TEXT NOT NULL,
            exit_code INTEGER,
            log_file_path TEXT NOT NULL,
            started_at TEXT NOT NULL,
            stopped_at TEXT,
            FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_runtime_sessions_project_id ON runtime_sessions(project_id);
        CREATE INDEX IF NOT EXISTS idx_runtime_sessions_status ON runtime_sessions(status);

        CREATE TABLE IF NOT EXISTS build_history (
            id TEXT PRIMARY KEY,
            project_id TEXT NOT NULL,
            project_name TEXT NOT NULL,
            command TEXT NOT NULL,
            work_dir TEXT NOT NULL,
            output_dir TEXT NOT NULL,
            resolved_output_path TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL,
            exit_code INTEGER,
            duration_ms INTEGER,
            output_exists INTEGER NOT NULL DEFAULT 0,
            output_file_count INTEGER NOT NULL DEFAULT 0,
            output_size_bytes INTEGER NOT NULL DEFAULT 0,
            log_file_path TEXT NOT NULL,
            started_at TEXT NOT NULL,
            finished_at TEXT,
            FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
        );

        CREATE INDEX IF NOT EXISTS idx_build_history_started_at ON build_history(started_at DESC);
        CREATE INDEX IF NOT EXISTS idx_build_history_project_id ON build_history(project_id);

        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL,
            updated_at TEXT NOT NULL
        );
    "#,
}];

pub fn run_migrations(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )
    .map_err(|e| format!("初始化迁移表失败: {}", e))?;

    let current_version: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("读取当前 Schema 版本失败: {}", e))?;

    for m in MIGRATIONS {
        if m.version > current_version {
            conn.execute_batch(m.sql)
                .map_err(|e| format!("执行数据库迁移 v{} 失败: {}", m.version, e))?;
            let now = chrono::Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                rusqlite::params![m.version, now],
            )
            .map_err(|e| format!("记录迁移版本 v{} 失败: {}", m.version, e))?;
        }
    }

    Ok(())
}
