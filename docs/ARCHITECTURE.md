# BaseOne — 架构设计与 MVP 开发计划

> **BaseOne — Local Development Hub**  
> *One place for all your local projects.*

## 1. 系统架构总览

BaseOne 采用 **Tauri 2 + Rust (Tokio) + React (TypeScript) + SQLite** 的轻量级原生桌面架构：

- **UI 渲染层（React + TypeScript + Tailwind CSS + Zustand）**：仅负责界面展示、表单交互、日志流渲染和状态同步，不直接执行系统操作。
- **IPC 通信层（Tauri 2 Commands & Events）**：严格遵循最小权限原则（Capabilities），所有系统能力均通过受控的 Rust IPC 命令暴露，实时日志与进程生命周期通过事件流单向推送。
- **核心业务层（Rust Core）**：
  - `core/database`：内嵌 SQLite（`rusqlite` bundled），支持版本化 Schema 迁移、持久化、备份与恢复。
  - `core/project`：项目管理、配置文件静态分析与目录扫描、项目重新定位。
  - `core/environment`：按需开发环境检测、多版本识别、项目版本兼容性判定与官方安装指引。
  - `core/process`：命令校验、环境变量合并、敏感变量脱敏、跨平台受控进程执行。
  - `core/runtime`：多项目并行运行会话管理、启动前环境/端口检查、本地访问地址识别、流式日志落盘与推送。
  - `core/builder`：网站构建任务执行、实时构建日志、产物目录统计（文件数/体积）与历史记录。
- **跨平台适配层（Platform Layer）**：
  - `platform/windows`：基于 Win32 Job Objects（`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`）的进程树管理、`netstat`/`tasklist` 端口占用检测、编辑器/资源管理器唤起。
  - `platform/macos`：基于 `setsid` 进程组 + `SIGTERM`/`SIGKILL` 的优雅终止、`lsof` 端口占用检测、系统应用唤起。
  - `platform/linux`：基于 `setsid` 进程组 + 信号管理、`ss`/`lsof` 端口占用检测、`xdg-open` 与编辑器唤起。
- **适配器层（Adapters）**：
  - `adapters/project`：识别 `package.json`、lockfiles（pnpm/npm/yarn/bun）、`pyproject.toml`、`requirements.txt`、`Cargo.toml`、`index.html` 等。
  - `adapters/environment`：Node.js、npm、pnpm、Yarn、Bun、Git、Python、Java JDK 检测与官方安装指引适配器。

## 2. 数据库模型（SQLite）

| 表名 | 职责 |
|---|---|
| `schema_migrations` | 记录数据库 Schema 版本迁移历史 |
| `projects` | 项目基础信息、技术栈、默认启动配置、构建配置、工具配置与环境需求 |
| `project_tasks` | 项目多运行任务配置（Development / Preview / Backend / Frontend / Custom） |
| `environments` | 按需检测的环境状态快照（版本、路径、多版本、PATH 状态） |
| `runtime_sessions` | 运行会话元数据与独立日志文件路径（与项目配置分离） |
| `build_history` | 构建记录、耗时、产物目录存在性、文件数量、体积与构建日志路径 |
| `settings` | 应用主题、默认编辑器、默认浏览器、扫描偏好等键值对设置 |

日志文件独立存储于应用数据目录 `logs/runtime/` 与 `logs/build/`，避免数据库膨胀。

## 3. 安全设计

1. Tauri Capabilities 仅授予最小窗口、对话框和外部打开权限。
2. 严禁前端直接执行任意 Shell 命令；所有执行请求经由受控 Rust IPC 并校验工作目录与参数。
3. 扫描/添加项目仅静态读取配置文件，绝不自动执行项目脚本。
4. 含 `SECRET`/`TOKEN`/`PASSWORD`/`KEY` 等敏感环境变量在日志和界面诊断中自动掩码。
5. 删除项目仅移除数据库记录，不触碰本地真实文件；未经确认不终止第三方进程。

## 4. 第一阶段 MVP 开发里程碑

1. **工程初始化**：Tauri 2 + React + Vite + TypeScript + Tailwind CSS + Lucide + Zustand 工程脚手架与图标资产。
2. **数据与模型层**：SQLite 数据库初始化、迁移框架、全量数据模型与备份/恢复能力。
3. **跨平台底层与环境中心**：Windows Job Objects / Unix 进程组、端口占用检测、Node/npm/pnpm/Yarn/Bun/Git（及 Python/JDK 扩展）检测与项目兼容性判定。
4. **项目管理、运行与构建核心**：手动添加/目录扫描/配置自动识别、多项目并行启动/停止/重启、流式日志、构建执行与产物统计。
5. **现代轻量 UI**：浅色默认/深色切换、Dashboard、Projects、Environments、Runtime、Build、Settings 六大视图与全局搜索。
6. **端到端验证与打包**：Rust 单元测试、多项目并行运行与进程树清理实测、构建流程实测、Release 打包配置与实际体积/构建验证。
