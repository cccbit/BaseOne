# BaseOne — 本地开发网站管理工具
[简体中文](https://github.com/cccbit/BaseOne/README.md)

> **一个地方管理本地所有项目。**

BaseOne 是一款跨平台、极速轻量的本地开发项目管理桌面工具，基于 **Tauri 2 + Rust (Tokio) + React + TypeScript + SQLite** 构建，帮助开发者通过统一界面集中管理本地网站项目、开发环境、多项目运行进程、实时日志与静态构建任务。

## 核心能力（MVP）

- **Dashboard 工作台**：展示项目总数、运行中/已停止统计、环境异常提示、活跃服务快捷操作、最近项目与最近构建记录。
- **Projects 项目管理**：支持手动选择目录与目录自动扫描导入；静态识别 `package.json`、lockfiles（pnpm/npm/yarn/bun）、`pyproject.toml`、`requirements.txt`、`Cargo.toml`、`index.html` 等配置；支持多运行任务、标签/分类筛选、收藏、目录重新定位、默认编辑器/浏览器唤起；删除项目仅删除 BaseOne 记录，绝不删除本地文件。
- **Environments 环境管理**：按需检测 Node.js、npm、pnpm、Yarn、Bun、Git、Python、Java JDK 的安装状态、版本号、多路径与 PATH 配置；自动核对项目 `engines` / `.nvmrc` / `.node-version` / `pyproject.toml` 兼容性并提供官方安装指引与操作计划。
- **Runtime 运行管理**：支持多项目并行运行、启动前环境与端口占用检查、自动提取本地访问 URL、实时流式日志（ANSI 渲染、stdout/stderr 过滤、搜索、暂停滚动、复制、导出、敏感环境变量自动脱敏）以及跨平台进程树彻底清理（Windows Win32 Job Objects / macOS & Linux `setsid` 进程组）。
- **Build 构建管理**：支持自定义构建命令与输出目录（`dist` / `build` / `out` / `public` 或任意子目录）、实时构建日志、构建耗时、产物文件数量与总大小统计、打开产物目录及构建历史。
- **Settings 与数据持久化**：浅色默认主题 + 深色/跟随系统模式、默认工具偏好、本地 SQLite 版本化迁移、数据库安全备份与恢复。

## 开发与构建

### 环境要求

- **Rust**：1.77+（`cargo` / `rustc`）
- **Node.js**：20+ 与 **pnpm**：9+
- **平台原生 WebView 依赖**：
  - **Windows 10/11**：Microsoft Edge WebView2（系统内置或通过安装包引导）
  - **macOS 11+**：Xcode Command Line Tools（原生 WebKit，支持 Apple Silicon 与 Intel）
  - **Linux**：`libwebkit2gtk-4.1-dev`、`libappindicator3-dev`、`librsvg2-dev`、`patchelf`

### 常用命令

```bash
# 安装前端依赖
pnpm install

# 启动桌面端开发模式
pnpm tauri dev

# 前端类型检查与构建
pnpm build

# 运行 Rust 单元测试与端到端集成测试
cd src-tauri && cargo test -- --nocapture

# 构建当前平台 Release 桌面安装包
pnpm tauri build
```

更多架构设计与数据模型说明请参阅 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。
