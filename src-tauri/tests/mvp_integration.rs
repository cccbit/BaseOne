use std::collections::BTreeMap;
use std::fs;
use std::net::TcpListener;
use std::time::Duration;

use baseone_lib::core::builder::BuildManager;
use baseone_lib::core::database::Database;
use baseone_lib::core::environment::{check_project_compatibility, refresh_environments};
use baseone_lib::core::project::{
    create_project_validated, inspect_directory, scan_directory_for_projects,
};
use baseone_lib::core::runtime::RuntimeManager;
use baseone_lib::models::{ProjectInput, StartBuildRequest, StartProjectRequest};
use baseone_lib::platform;

fn pick_free_port() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    listener.local_addr().unwrap().port()
}

fn make_temp_dir(label: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "baseone_test_{}_{}",
        label,
        uuid::Uuid::new_v4().simple()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn test_project_detection_persistence_scan_and_safe_delete() {
    let data_dir = make_temp_dir("db_proj");
    let workspace = make_temp_dir("workspace");
    let site_a = workspace.join("marketing-site");
    fs::create_dir_all(&site_a).unwrap();

    fs::write(
        site_a.join("package.json"),
        r#"{
          "name": "marketing-site",
          "scripts": {
            "dev": "vite",
            "build": "vite build",
            "preview": "vite preview"
          },
          "dependencies": {
            "react": "^19.0.0"
          },
          "devDependencies": {
            "vite": "^6.0.0",
            "typescript": "^5.8.0"
          },
          "engines": {
            "node": ">=20.0.0"
          }
        }"#,
    )
    .unwrap();
    fs::write(site_a.join("pnpm-lock.yaml"), "lockfileVersion: '9.0'\n").unwrap();

    let db = Database::open(&data_dir).expect("open db");

    // 1. 自动识别测试
    let detected = inspect_directory(site_a.to_str().unwrap()).expect("detect project");
    assert_eq!(detected.name, "marketing-site");
    assert_eq!(detected.project_type, "react");
    assert_eq!(detected.package_manager.as_deref(), Some("pnpm"));
    assert_eq!(detected.start_command, "pnpm dev");
    assert_eq!(detected.build_command, "pnpm build");
    assert_eq!(detected.build_output_dir, "dist");
    assert!(detected.tech_stack.contains(&"Vite".to_string()));
    assert!(detected.tech_stack.contains(&"TypeScript".to_string()));

    // 2. 扫描目录测试
    let scanned = scan_directory_for_projects(&db, workspace.to_str().unwrap(), 3).unwrap();
    assert_eq!(scanned.len(), 1);
    assert!(!scanned[0].already_added);

    // 3. 持久化 & 重开数据库不丢失
    let created = create_project_validated(
        &db,
        &ProjectInput {
            name: detected.name,
            description: Some("官网项目".to_string()),
            icon: None,
            path: detected.path,
            project_type: detected.project_type,
            tech_stack: Some(detected.tech_stack),
            package_manager: detected.package_manager,
            category: Some("Marketing".to_string()),
            tags: Some(vec!["web".to_string()]),
            is_favorite: Some(true),
            start_command: Some(detected.start_command),
            work_dir: None,
            default_port: detected.default_port,
            env_vars: None,
            env_file: None,
            local_url: Some(detected.local_url),
            build_command: Some(detected.build_command),
            build_work_dir: None,
            build_output_dir: Some(detected.build_output_dir),
            build_env_vars: None,
            default_editor: None,
            default_browser: None,
            editor_open_mode: None,
            required_runtimes: Some(detected.required_runtimes),
            tasks: Some(detected.suggested_tasks),
        },
    )
    .expect("create project");

    // 4. 数据库备份 & 恢复测试
    let backup_file = data_dir.join("backup.sqlite");
    db.backup_to(&backup_file).expect("backup db");
    assert!(backup_file.exists());

    // 5. 安全删除测试：仅删除记录，绝不删除磁盘真实文件
    db.delete_project(&created.id).expect("delete project record");
    assert!(db.list_projects().unwrap().is_empty());
    assert!(site_a.join("package.json").exists(), "真实项目文件绝不可被删除");

    // 6. 从备份恢复后项目重新回来
    db.restore_from(&backup_file).expect("restore db");
    let restored = db.list_projects().unwrap();
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].name, "marketing-site");

    let _ = fs::remove_dir_all(&data_dir);
    let _ = fs::remove_dir_all(&workspace);
}

#[test]
fn test_real_environment_detection_and_compatibility() {
    let data_dir = make_temp_dir("db_env");
    let proj_ok_dir = make_temp_dir("proj_env_ok");
    let proj_bad_dir = make_temp_dir("proj_env_bad");

    fs::write(proj_ok_dir.join("package.json"), r#"{"name":"ok-app","engines":{"node":">=18.0.0"}}"#).unwrap();
    fs::write(proj_bad_dir.join("package.json"), r#"{"name":"old-app"}"#).unwrap();
    fs::write(proj_bad_dir.join(".nvmrc"), "14\n").unwrap();

    let db = Database::open(&data_dir).unwrap();
    let envs = refresh_environments(&db).expect("detect envs");

    let node_env = envs.iter().find(|e| e.id == "node").expect("node spec exists");
    assert!(node_env.installed && node_env.healthy, "本机应检测到 Node.js");
    assert!(node_env.version.is_some());

    let git_env = envs.iter().find(|e| e.id == "git").expect("git spec exists");
    assert!(git_env.installed && git_env.healthy, "本机应检测到 Git");

    let d1 = inspect_directory(proj_ok_dir.to_str().unwrap()).unwrap();
    let p1 = create_project_validated(
        &db,
        &ProjectInput {
            name: d1.name,
            description: None,
            icon: None,
            path: d1.path,
            project_type: d1.project_type,
            tech_stack: Some(d1.tech_stack),
            package_manager: d1.package_manager,
            category: None,
            tags: None,
            is_favorite: None,
            start_command: None,
            work_dir: None,
            default_port: None,
            env_vars: None,
            env_file: None,
            local_url: None,
            build_command: None,
            build_work_dir: None,
            build_output_dir: None,
            build_env_vars: None,
            default_editor: None,
            default_browser: None,
            editor_open_mode: None,
            required_runtimes: Some(d1.required_runtimes),
            tasks: None,
        },
    )
    .unwrap();

    let d2 = inspect_directory(proj_bad_dir.to_str().unwrap()).unwrap();
    let p2 = create_project_validated(
        &db,
        &ProjectInput {
            name: d2.name,
            description: None,
            icon: None,
            path: d2.path,
            project_type: d2.project_type,
            tech_stack: Some(d2.tech_stack),
            package_manager: d2.package_manager,
            category: None,
            tags: None,
            is_favorite: None,
            start_command: None,
            work_dir: None,
            default_port: None,
            env_vars: None,
            env_file: None,
            local_url: None,
            build_command: None,
            build_work_dir: None,
            build_output_dir: None,
            build_env_vars: None,
            default_editor: None,
            default_browser: None,
            editor_open_mode: None,
            required_runtimes: Some(d2.required_runtimes),
            tasks: None,
        },
    )
    .unwrap();

    let c1 = check_project_compatibility(&p1, &envs);
    let c2 = check_project_compatibility(&p2, &envs);
    assert_eq!(c1.overall_status, "satisfied");
    assert_eq!(c2.overall_status, "incompatible");

    let _ = fs::remove_dir_all(&data_dir);
    let _ = fs::remove_dir_all(&proj_ok_dir);
    let _ = fs::remove_dir_all(&proj_bad_dir);
}

#[tokio::test]
async fn test_parallel_runtime_port_inspection_redaction_and_process_tree_cleanup() {
    let data_dir = make_temp_dir("db_runtime");
    let proj1_dir = make_temp_dir("srv1");
    let proj2_dir = make_temp_dir("srv2");

    // 编写两个真实 Node HTTP 服务器脚本（同时验证子进程与端口监听）
    let server_script = r#"
const http = require('http');
const port = Number(process.env.PORT || 3000);
const secret = process.env.MY_API_SECRET || 'none';
const server = http.createServer((req, res) => {
  res.writeHead(200);
  res.end('ok');
});
server.listen(port, '127.0.0.1', () => {
  console.log('Server ready at http://127.0.0.1:' + port + ' token=' + secret);
});
"#;
    fs::write(proj1_dir.join("server.js"), server_script).unwrap();
    fs::write(proj2_dir.join("server.js"), server_script).unwrap();

    let port1 = pick_free_port();
    let port2 = pick_free_port();
    assert_ne!(port1, port2);

    let db = Database::open(&data_dir).unwrap();
    let runtime = RuntimeManager::new(db.clone());

    let mut env1 = BTreeMap::new();
    env1.insert("MY_API_SECRET".to_string(), "super-secret-value-999".to_string());

    let p1 = create_project_validated(
        &db,
        &ProjectInput {
            name: "Service One".to_string(),
            description: None,
            icon: None,
            path: proj1_dir.to_string_lossy().to_string(),
            project_type: "node".to_string(),
            tech_stack: Some(vec!["Node.js".to_string()]),
            package_manager: None,
            category: None,
            tags: None,
            is_favorite: None,
            start_command: Some("node server.js".to_string()),
            work_dir: None,
            default_port: Some(port1),
            env_vars: Some(env1),
            env_file: None,
            local_url: None,
            build_command: None,
            build_work_dir: None,
            build_output_dir: None,
            build_env_vars: None,
            default_editor: None,
            default_browser: None,
            editor_open_mode: None,
            required_runtimes: None,
            tasks: None,
        },
    )
    .unwrap();

    let p2 = create_project_validated(
        &db,
        &ProjectInput {
            name: "Service Two".to_string(),
            description: None,
            icon: None,
            path: proj2_dir.to_string_lossy().to_string(),
            project_type: "node".to_string(),
            tech_stack: Some(vec!["Node.js".to_string()]),
            package_manager: None,
            category: None,
            tags: None,
            is_favorite: None,
            start_command: Some("node server.js".to_string()),
            work_dir: None,
            default_port: Some(port2),
            env_vars: None,
            env_file: None,
            local_url: None,
            build_command: None,
            build_work_dir: None,
            build_output_dir: None,
            build_env_vars: None,
            default_editor: None,
            default_browser: None,
            editor_open_mode: None,
            required_runtimes: None,
            tasks: None,
        },
    )
    .unwrap();

    // 并行启动两个真实服务
    let s1 = runtime
        .start_project(
            None,
            StartProjectRequest {
                project_id: p1.id.clone(),
                task_id: None,
                command_override: None,
                work_dir_override: None,
                port_override: Some(port1),
                env_overrides: None,
                auto_open_browser: Some(false),
            },
        )
        .await
        .expect("start s1");

    let s2 = runtime
        .start_project(
            None,
            StartProjectRequest {
                project_id: p2.id.clone(),
                task_id: None,
                command_override: None,
                work_dir_override: None,
                port_override: Some(port2),
                env_overrides: None,
                auto_open_browser: Some(false),
            },
        )
        .await
        .expect("start s2");

    // 等待 HTTP 服务器就绪并输出 stdout
    tokio::time::sleep(Duration::from_millis(1200)).await;

    let active = runtime.list_active_sessions();
    assert_eq!(active.len(), 2, "两个项目应同时并行运行");

    // 检查端口真实被监听
    let ps1 = runtime.inspect_port(port1);
    let ps2 = runtime.inspect_port(port2);
    assert!(ps1.in_use, "端口 1 应检测到正在监听");
    assert!(ps2.in_use, "端口 2 应检测到正在监听");

    // 检查日志采集、URL 自动检测与敏感环境变量脱敏
    let logs1 = runtime.get_session_logs(&s1.id, 100).unwrap();
    let joined_logs = logs1
        .iter()
        .map(|l| l.line.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        joined_logs.contains(&format!("http://127.0.0.1:{}", port1)),
        "日志应包含服务启动地址: {}",
        joined_logs
    );
    assert!(
        joined_logs.contains("[REDACTED]"),
        "敏感环境变量值应被自动脱敏: {}",
        joined_logs
    );
    assert!(
        !joined_logs.contains("super-secret-value-999"),
        "明文敏感变量绝不能出现在日志中"
    );

    // 检查实时 CPU / 内存进程树指标采集
    let metrics = runtime.collect_active_metrics();
    assert_eq!(metrics.len(), 2, "应采集到 2 个活跃会话的进程树资源指标");
    for m in &metrics {
        assert!(m.process_count >= 1, "进程树进程数应 >= 1");
        assert!(m.memory_bytes > 0, "物理内存占用应 > 0 字节");
    }

    // 停止两个进程树并实测停止响应速度（应远小于 1500ms）
    let stop_start = std::time::Instant::now();
    runtime.stop_session(None, &s1.id).await.expect("stop s1");
    runtime.stop_session(None, &s2.id).await.expect("stop s2");
    let stop_elapsed = stop_start.elapsed();
    println!("Stopped 2 parallel process trees in {:?}", stop_elapsed);
    assert!(
        stop_elapsed < Duration::from_millis(1500),
        "停止两个进程树总耗时应 < 1.5s，实际耗时: {:?}",
        stop_elapsed
    );

    tokio::time::sleep(Duration::from_millis(200)).await;

    assert!(runtime.list_active_sessions().is_empty());
    if let Some(pid1) = s1.pid {
        assert!(!platform::is_process_alive(pid1), "进程 1 必须已彻底退出");
    }
    if let Some(pid2) = s2.pid {
        assert!(!platform::is_process_alive(pid2), "进程 2 必须已彻底退出");
    }
    assert!(!runtime.inspect_port(port1).in_use, "端口 1 必须已释放");
    assert!(!runtime.inspect_port(port2).in_use, "端口 2 必须已释放");

    // 验证清除历史记录功能
    let cleared = runtime.clear_stopped_history().expect("clear history");
    assert_eq!(cleared, 2, "应清除 2 条已停止的运行记录");
    assert!(runtime.list_all_sessions(20).unwrap().is_empty());

    let _ = fs::remove_dir_all(&data_dir);
    let _ = fs::remove_dir_all(&proj1_dir);
    let _ = fs::remove_dir_all(&proj2_dir);
}

#[tokio::test]
async fn test_build_success_custom_output_and_failure_handling() {
    let data_dir = make_temp_dir("db_build");
    let proj_dir = make_temp_dir("build_site");

    fs::write(
        proj_dir.join("build.js"),
        r#"
const fs = require('fs');
const path = require('path');
const out = path.join(__dirname, 'out');
fs.mkdirSync(out, { recursive: true });
fs.writeFileSync(path.join(out, 'index.html'), '<h1>BaseOne Built</h1>');
fs.writeFileSync(path.join(out, 'app.js'), 'console.log("ok");');
fs.writeFileSync(path.join(out, 'style.css'), 'body{margin:0}');
console.log('Static build complete into ./out');
"#,
    )
    .unwrap();

    let db = Database::open(&data_dir).unwrap();
    let builder = BuildManager::new(db.clone());

    let proj = create_project_validated(
        &db,
        &ProjectInput {
            name: "Static Portfolio".to_string(),
            description: None,
            icon: None,
            path: proj_dir.to_string_lossy().to_string(),
            project_type: "static".to_string(),
            tech_stack: Some(vec!["HTML".to_string()]),
            package_manager: None,
            category: None,
            tags: None,
            is_favorite: None,
            start_command: None,
            work_dir: None,
            default_port: None,
            env_vars: None,
            env_file: None,
            local_url: None,
            build_command: Some("node build.js".to_string()),
            build_work_dir: None,
            build_output_dir: Some("out".to_string()),
            build_env_vars: None,
            default_editor: None,
            default_browser: None,
            editor_open_mode: None,
            required_runtimes: None,
            tasks: None,
        },
    )
    .unwrap();

    // 1. 成功构建并校验自定义输出目录 out/
    let b1 = builder
        .start_build(
            None,
            StartBuildRequest {
                project_id: proj.id.clone(),
                command_override: None,
                work_dir_override: None,
                output_dir_override: Some("out".to_string()),
                env_overrides: None,
            },
        )
        .await
        .expect("start build");

    tokio::time::sleep(Duration::from_millis(1000)).await;
    let history = builder.list_builds(Some(&proj.id), 10).unwrap();
    let rec1 = history.iter().find(|r| r.id == b1.id).unwrap();
    assert_eq!(rec1.status, "success");
    assert_eq!(rec1.exit_code, Some(0));
    assert!(rec1.output_exists);
    assert_eq!(rec1.output_file_count, 3);
    assert!(rec1.output_size_bytes > 40);

    // 2. 失败构建异常处理验证
    let b2 = builder
        .start_build(
            None,
            StartBuildRequest {
                project_id: proj.id.clone(),
                command_override: Some("node -e \"console.error('Syntax error in build'); process.exit(2)\"".to_string()),
                work_dir_override: None,
                output_dir_override: Some("out".to_string()),
                env_overrides: None,
            },
        )
        .await
        .expect("start failing build");

    tokio::time::sleep(Duration::from_millis(1000)).await;
    let history2 = builder.list_builds(Some(&proj.id), 10).unwrap();
    let rec2 = history2.iter().find(|r| r.id == b2.id).unwrap();
    assert_eq!(rec2.status, "failed");
    assert_eq!(rec2.exit_code, Some(2));
    let fail_logs = builder.get_build_logs(&b2.id, 50).unwrap();
    assert!(fail_logs.iter().any(|l| l.line.contains("Syntax error in build")));

    let _ = fs::remove_dir_all(&data_dir);
    let _ = fs::remove_dir_all(&proj_dir);
}

#[test]
fn test_port_priority_detection_from_configs_and_url_sync() {
    // 1. vite.config.ts 显式配置 server.port: 1420，应覆盖 Vite 默认 5173
    let vite_dir = make_temp_dir("detect_vite_port");
    fs::write(
        vite_dir.join("package.json"),
        r#"{"name":"vite-custom","scripts":{"dev":"vite","build":"vite build"},"devDependencies":{"vite":"^6.0.0"}}"#,
    )
    .unwrap();
    fs::write(
        vite_dir.join("vite.config.ts"),
        "export default { server: { port: 1420, strictPort: true } };",
    )
    .unwrap();

    let d_vite = inspect_directory(vite_dir.to_str().unwrap()).unwrap();
    assert_eq!(d_vite.default_port, Some(1420));
    assert_eq!(d_vite.port_source.as_deref(), Some("vite.config.ts"));
    assert_eq!(d_vite.local_url, "http://localhost:1420");
    assert!(!d_vite.suggested_start_commands.is_empty());

    // 2. .env.local 显式配置 PORT=4321，应优先于默认 3000
    let env_dir = make_temp_dir("detect_env_port");
    fs::write(
        env_dir.join("package.json"),
        r#"{"name":"env-app","scripts":{"dev":"next dev"},"dependencies":{"next":"^15.0.0","react":"^19.0.0"}}"#,
    )
    .unwrap();
    fs::write(env_dir.join(".env.local"), "PORT=4321\n").unwrap();

    let d_env = inspect_directory(env_dir.to_str().unwrap()).unwrap();
    assert_eq!(d_env.default_port, Some(4321));
    assert_eq!(d_env.port_source.as_deref(), Some(".env.local (PORT)"));
    assert_eq!(d_env.local_url, "http://localhost:4321");

    // 3. package.json scripts 显式参数 `-p 3099` 拥有最高优先级
    let script_dir = make_temp_dir("detect_script_port");
    fs::write(
        script_dir.join("package.json"),
        r#"{"name":"script-app","scripts":{"dev":"next dev -p 3099"},"dependencies":{"next":"^15.0.0"}}"#,
    )
    .unwrap();
    fs::write(script_dir.join(".env.local"), "PORT=4321\n").unwrap();

    let d_script = inspect_directory(script_dir.to_str().unwrap()).unwrap();
    assert_eq!(d_script.default_port, Some(3099));
    assert_eq!(d_script.port_source.as_deref(), Some("package.json (scripts)"));
    assert_eq!(d_script.local_url, "http://localhost:3099");

    let _ = fs::remove_dir_all(&vite_dir);
    let _ = fs::remove_dir_all(&env_dir);
    let _ = fs::remove_dir_all(&script_dir);
}

#[tokio::test]
async fn test_custom_admin_script_preset_and_runtime_port_auto_calibration() {
    let data_dir = make_temp_dir("db_calibrate");
    let proj_dir = make_temp_dir("admin_app");

    // 1. 静态识别：自定义脚本名 `admin` 使用 wrangler dev，应进入预设且识别为 8787
    fs::write(
        proj_dir.join("package.json"),
        r#"{"name":"cf-admin","scripts":{"admin":"wrangler dev","build":"tsc"}}"#,
    )
    .unwrap();
    let detected = inspect_directory(proj_dir.to_str().unwrap()).unwrap();
    assert_eq!(detected.start_command, "npm run admin");
    assert_eq!(detected.default_port, Some(8787));
    assert!(
        detected
            .suggested_start_commands
            .iter()
            .any(|p| p.command == "npm run admin" && p.port == Some(8787)),
        "自定义脚本 npm run admin 必须进入启动预设并附带端口 8787"
    );

    // 2. 运行时动态校准：即使数据库最初错误保存了 3000 端口，启动后实际监听在 real_port 时应自动校准回写
    let real_port = pick_free_port();
    assert_ne!(real_port, 3000);
    fs::write(
        proj_dir.join("admin_server.js"),
        format!(
            r#"
const http = require('http');
const server = http.createServer((req, res) => res.end('admin'));
server.listen({0}, '127.0.0.1', () => {{
  console.log('Admin ready on http://localhost:{0}');
}});
"#,
            real_port
        ),
    )
    .unwrap();

    let db = Database::open(&data_dir).unwrap();
    let runtime = RuntimeManager::new(db.clone());
    let proj = create_project_validated(
        &db,
        &ProjectInput {
            name: "Admin Panel".to_string(),
            description: None,
            icon: None,
            path: proj_dir.to_string_lossy().to_string(),
            project_type: "node".to_string(),
            tech_stack: Some(vec!["Node.js".to_string()]),
            package_manager: Some("npm".to_string()),
            category: None,
            tags: None,
            is_favorite: None,
            start_command: Some("node admin_server.js".to_string()),
            work_dir: None,
            default_port: Some(3000),
            env_vars: None,
            env_file: None,
            local_url: Some("http://localhost:3000".to_string()),
            build_command: None,
            build_work_dir: None,
            build_output_dir: None,
            build_env_vars: None,
            default_editor: None,
            default_browser: None,
            editor_open_mode: None,
            required_runtimes: None,
            tasks: None,
        },
    )
    .unwrap();

    let sess = runtime
        .start_project(
            None,
            StartProjectRequest {
                project_id: proj.id.clone(),
                task_id: None,
                command_override: None,
                work_dir_override: None,
                port_override: None,
                env_overrides: None,
                auto_open_browser: Some(false),
            },
        )
        .await
        .expect("start admin_server");

    tokio::time::sleep(Duration::from_millis(900)).await;

    // 校验会话与项目记录都已自动校准为真实端口 real_port
    let updated_proj = db.get_project(&proj.id).unwrap();
    assert_eq!(updated_proj.default_port, Some(real_port));
    assert_eq!(updated_proj.local_url, format!("http://localhost:{}", real_port));

    let active = runtime.list_active_sessions();
    assert_eq!(active[0].port, Some(real_port));

    runtime.stop_session(None, &sess.id).await.expect("stop");
    let _ = fs::remove_dir_all(&data_dir);
    let _ = fs::remove_dir_all(&proj_dir);
}
