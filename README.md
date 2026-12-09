# BaseOne — Local Development Hub
[简体中文](https://github.com/cccbit/BaseOne/blob/main/docs/zh-CN.md)

> **A single hub for all your local projects.**

BaseOne is a cross-platform, ultra-fast, and lightweight desktop tool for managing local development projects. Built using **Tauri 2 + Rust (Tokio) + React + TypeScript + SQLite**, it provides a unified interface for developers to manage local web projects, development environments, running processes, real-time logs, and static build tasks.

## Core Capabilities (MVP)

- **Dashboard**: Provides an overview of your projects, including total counts, status (running/stopped), environment alerts, quick actions for active services, recent projects, and recent build history.
- **Project Management**: Supports manual directory selection and automatic scanning/importing. It intelligently detects configuration files such as `package.json`, lockfiles (pnpm/npm/yarn/bun), `pyproject.toml`, `requirements.txt`, `Cargo.toml`, and `index.html`. Features include multi-task execution, tagging/categorization, favoriting, directory remapping, and launching projects in your preferred editor or browser. Deleting a project from BaseOne only removes the record—your local files remain untouched.
- **Environment Management**: Detects the installation status, version, and PATH configuration for tools like Node.js, npm, pnpm, Yarn, Bun, Git, Python, and Java JDK. It automatically checks for compatibility with project-specific configurations (e.g., `engines`, `.nvmrc`, `.node-version`, or `pyproject.toml`) and provides official installation guides and actionable setup plans.
- **Runtime Management**: Supports running multiple projects concurrently. Includes pre-execution checks for environment readiness and port availability, automatic detection of local access URLs, and real-time streaming logs (with ANSI rendering, stdout/stderr filtering, search, scroll-pause, copy/export functions, and automatic masking of sensitive environment variables). Also ensures clean process termination across platforms (utilizing Windows Win32 Job Objects, or `setsid` process groups on macOS and Linux). - **Build Management**: Supports custom build commands and output directories (e.g., `dist`, `build`, `out`, `public`, or any subdirectory). Features include real-time build logs, build duration tracking, statistics on the number and total size of output files, quick access to the output directory, and a build history.
- **Settings and Data Persistence**: Offers light (default), dark, and system-synced theme modes; configurable tool preferences; local SQLite database with versioned migrations; and secure database backup and recovery.

## Development and Build

### Prerequisites

- **Rust**: 1.77+ (`cargo` / `rustc`)
- **Node.js**: 20+ and **pnpm**: 9+
- **Platform-Specific WebView Dependencies**:
- **Windows 10/11**: Microsoft Edge WebView2 (built into the OS or installable via a bootstrapper)
- **macOS 11+**: Xcode Command Line Tools (uses native WebKit; supports both Apple Silicon and Intel)
- **Linux**: `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev`, `patchelf`

### Common Commands

```bash
# Install frontend dependencies
pnpm install

# Launch the desktop application in development mode
pnpm tauri dev

# Perform frontend type checking and build
pnpm build

# Run Rust unit tests and end-to-end integration tests
cd src-tauri && cargo test -- --nocapture

# Build a release-ready desktop installer for the current platform
pnpm tauri build
```

For further details on architectural design and data models, please refer to [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).