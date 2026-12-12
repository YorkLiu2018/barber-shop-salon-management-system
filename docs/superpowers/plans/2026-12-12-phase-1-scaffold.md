# 阶段 1：项目脚手架与架构 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 交付一个可运行的 Tauri v2 + Vue 3 + TypeScript 空壳应用，包含统一响应、SQLite 连接、可校验的迁移机制、健康检查、中文页面占位和完整工程校验。

**Architecture:** 前端 Vue 3 SPA 通过 Tauri command 调用 Rust；Rust 以单连接 + Mutex 访问 AppData 下的 SQLite，启动时执行带 SHA-256 校验的迁移；`services` 不依赖 Tauri，便于用临时数据库测试。阶段 1 只建 `settings` 表，不写任何账务逻辑。

**Tech Stack:** Tauri v2、Vue 3、TypeScript strict、Vite、Pinia、Vue Router、Naive UI、rusqlite（bundled）、serde、thiserror、sha2、tauri-plugin-single-instance、tauri-plugin-log、Vitest、ESLint。

**Spec:** `docs/superpowers/specs/2026-12-12-salon-management-design.md`

## Global Constraints

- 目标平台 Windows x64；Node 20+（本机 24.14.1）；npm；Rust stable MSVC；Visual Studio 2022 Build Tools 的 C++ 桌面工作负载。
- 禁止 Electron、MySQL/PostgreSQL/MongoDB、云服务、在线登录；阶段 1 不发起任何业务网络请求。
- TypeScript 开启 strict；前端必须通过 `npm run typecheck`、`npm run lint`、`npm run build`。
- Rust 必须通过 `cargo fmt --check`、`cargo check`、`cargo clippy -- -D warnings`、`cargo test`。
- SQLite 连接必须设置 `foreign_keys=ON`、`journal_mode=WAL`、`synchronous=FULL`、`busy_timeout=5000`。
- 所有数据库访问只在 Rust 侧；前端只通过 `invokeCommand` 调用命令。
- 统一响应固定为 `{ success, data, error }`，前端不解析裸 SQL 错误。
- 金额一律整数“分”（阶段 1 不实现金额操作，但后续任务必须遵守）。
- 已应用的迁移文件永不修改，只追加新文件。
- 应用标识固定为 `com.salon.manager`；窗口标题“理发店会员管理系统”；默认尺寸 1366×768，最小 1280×720。
- 数据库固定为 `%APPDATA%\com.salon.manager\salon.db`；日志在应用日志目录。
- **提交策略：当前会话未获 git 提交授权。不要执行 `git add`、`git commit` 或 `git push`。每个任务结束用 `git status --short` 和 `git diff --stat` 检查；只有用户明确要求时才提交。**

## Review Focus

1. Windows 用户目录含中文或空格：打开数据库、创建目录、执行迁移必须正常；Task 3 的测试覆盖。
2. 迁移 checksum 不一致或数据库版本高于应用：必须拒绝启动/继续，不能带着半套 schema 运行；Task 3 的测试覆盖。
3. 第二次启动重复执行迁移：必须幂等，不重复建表、不重复写版本行；Task 3 的测试覆盖。
4. 前端调用命令时后端状态未就绪或 IPC 失败：界面必须显示可理解的中文错误和重试入口，不能白屏；Task 5 测试 + Task 6 手验。
5. 中文窗口标题、侧边栏和 1366×768 布局：不能乱码、不能出现横向溢出；Task 6 手验。

---

### Task 1: 安装并验证 Windows 构建前置条件

**Files:** 无（环境安装）

**Interfaces:**
- Consumes: 无
- Produces: 可用的 `rustc`、`cargo`、`cargo clippy`、MSVC 链接器和已安装的 WebView2。

- [x] **Step 1: 检查当前缺失项**

Run:
```bash
rustc --version || true
cargo --version || true
ls "/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe" || true
ls "/c/Program Files (x86)/Microsoft/EdgeWebView/Application" || true
```
Expected: Rust 相关命令不存在；vswhere 不存在；WebView2 目录存在。

- [x] **Step 2: 安装 Rust stable MSVC 工具链**

Run:
```bash
winget install --id Rustlang.Rustup -e --accept-source-agreements --accept-package-agreements
"$HOME/.cargo/bin/rustup" default stable-x86_64-pc-windows-msvc
export PATH="$HOME/.cargo/bin:$PATH"
rustc --version
cargo --version
cargo clippy --version
```
Expected: `rustc 1.xx`、`cargo 1.xx`、`clippy 0.1.xx`。若 UAC 或权限阻止安装，暂停并让用户在有管理员权限的终端执行，不要尝试绕过权限。

- [x] **Step 3: 安装 Visual Studio 2022 Build Tools 的 C++ 工作负载**

Run:
```bash
winget install --id Microsoft.VisualStudio.2022.BuildTools -e --accept-source-agreements --accept-package-agreements --override "--wait --quiet --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```
Expected: 安装完成，可能需要几分钟；若 winget 不支持该 override，打开 Visual Studio Installer，手动勾选“使用 C++ 的桌面开发”并安装。

- [x] **Step 4: 验证 MSVC 链接器和 WebView2**

Run:
```bash
"/c/Program Files (x86)/Microsoft Visual Studio/Installer/vswhere.exe" -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
ls "/c/Program Files (x86)/Microsoft/EdgeWebView/Application"
```
Expected: 输出 VS Build Tools 安装路径；WebView2 存在版本目录。

- [x] **Step 5: 记录环境检查点**

Run:
```bash
git status --short
```
Expected: 只显示已有的 `prompt.md` 和 `docs/` 变更；不提交。

---

### Task 2: 初始化 Tauri + Vue 工程与工程规范

**Files:**
- Create/Move: `package.json`、`package-lock.json`、`index.html`、`vite.config.ts`、`tsconfig.json`、`tsconfig.app.json`、`tsconfig.node.json`、`.gitignore`、`src/`、`src-tauri/`
- Modify: `package.json`、`index.html`、`vite.config.ts`、`tsconfig.app.json`、`tsconfig.node.json`、`src-tauri/Cargo.toml`、`src-tauri/src/main.rs`、`src-tauri/tauri.conf.json`
- Add: `eslint.config.js`、`vitest.config.ts`

**Interfaces:**
- Consumes: Task 1 的 Rust/MSVC 工具链。
- Produces: `npm run dev/build/typecheck/lint/test`、`npm run tauri:dev/tauri:build`；窗口标识 `main`；应用标识 `com.salon.manager`；Cargo 库 `salon_manager_lib`。

- [x] **Step 1: 在临时目录生成官方 Tauri vue-ts 模板**

Run:
```bash
SCAFFOLD_ROOT="$HOME/salon-scaffold-phase1"
rm -rf "$SCAFFOLD_ROOT"
mkdir -p "$SCAFFOLD_ROOT"
cd "$SCAFFOLD_ROOT"
npm create tauri-app@latest salon-scaffold -- --template vue-ts --manager npm --identifier com.salon.manager --tauri-version 2 --yes
ls -la salon-scaffold
```
Expected: 生成 `salon-scaffold`，包含 `src/`、`src-tauri/`、`package.json`、`vite.config.ts`。

- [x] **Step 2: 把脚手架复制进仓库，保留 prompt.md 和 docs**

Run（在仓库根目录）:
```bash
SCAFFOLD="$HOME/salon-scaffold-phase1/salon-scaffold"
for item in package.json package-lock.json index.html vite.config.ts tsconfig.json tsconfig.app.json tsconfig.node.json .gitignore src src-tauri public; do
  [ -e "$SCAFFOLD/$item" ] && cp -R "$SCAFFOLD/$item" .
done
rm -rf "$HOME/salon-scaffold-phase1"
ls -la
```
Expected: 仓库根出现前端/Tauri 文件；`prompt.md`、`docs/` 未变；没有复制 `.git`。

- [x] **Step 3: 安装前端依赖**

Run:
```bash
npm install
npm install naive-ui vue-router pinia @vicons/ionicons5
npm install -D vitest eslint @eslint/js eslint-plugin-vue typescript-eslint @types/node
```
Expected: `package-lock.json` 更新；`npm ls --depth=0` 能看到上述包。

- [x] **Step 4: 更新 package.json 脚本**

Set scripts to:
```json
{
  "dev": "vite",
  "build": "vue-tsc -b && vite build",
  "preview": "vite preview",
  "typecheck": "vue-tsc -b",
  "lint": "eslint . --max-warnings 0",
  "test": "vitest run",
  "tauri": "tauri",
  "tauri:dev": "tauri dev",
  "tauri:build": "tauri build"
}
```
Remove the scaffold's demo-only scripts if they conflict. Keep `@tauri-apps/cli` and `@tauri-apps/api` dependencies.

- [x] **Step 5: 配置 Vite、TypeScript 和 ESLint**

`vite.config.ts` must include:
```ts
import { fileURLToPath, URL } from 'node:url'
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  plugins: [vue()],
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**'] },
  },
})
```
`tsconfig.app.json` must include `"strict": true` and:
```json
"baseUrl": ".",
"paths": { "@/*": ["./src/*"] }
```
Add `vitest.config.ts`:
```ts
import { fileURLToPath, URL } from 'node:url'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  test: { environment: 'node', include: ['src/**/*.test.ts'] },
})
```
Add `eslint.config.js` using `@eslint/js`, `typescript-eslint`, `eslint-plugin-vue`; ignore `dist`、`node_modules`、`src-tauri/target`、`src-tauri/gen`; set Vue parser `parserOptions.parser = tseslint.parser`; turn off `vue/multi-word-component-names`. Ensure `vitest.config.ts` is included by `tsconfig.node.json`.

- [x] **Step 6: 配置 Tauri 应用与窗口**

`src-tauri/tauri.conf.json` key values:
```json
{
  "productName": "理发店会员管理系统",
  "version": "0.1.0",
  "identifier": "com.salon.manager",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://localhost:1420",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [{
      "label": "main",
      "title": "理发店会员管理系统",
      "width": 1366,
      "height": 768,
      "minWidth": 1280,
      "minHeight": 720,
      "center": true,
      "resizable": true
    }]
  },
  "bundle": { "active": true, "targets": ["nsis"] }
}
```
Keep the generated icons. `index.html` set `<html lang="zh-CN">` and `<title>理发店会员管理系统</title>`.

- [x] **Step 7: 重命名 Rust 包并添加依赖**

`src-tauri/Cargo.toml`: package name `salon-manager`; lib name `salon_manager_lib`; update `src-tauri/src/main.rs` to call `salon_manager_lib::run()`.
Run:
```bash
cd src-tauri
cargo add rusqlite --features bundled
cargo add serde --features derive
cargo add serde_json thiserror sha2 hex log
cargo add tauri-plugin-single-instance@2 tauri-plugin-log@2
cargo add --dev tempfile
```
Expected: `Cargo.toml` 包含依赖；`Cargo.lock` 生成。

- [x] **Step 8: 验证脚手架能构建和启动**

Run:
```bash
npm run typecheck
npm run build
cd src-tauri && cargo check
```
Expected: 三条命令通过。首次 Rust 编译可能数分钟。
Then run `npm run tauri:dev` once; expect the default Tauri window to open. Stop it after confirming. This proves the toolchain before replacing the demo UI.

- [x] **Step 9: 记录检查点**

Run:
```bash
git status --short
```
Expected: 新脚手架文件显示为未跟踪/已修改；不提交。

---

### Task 3: SQLite 连接与带校验的迁移机制

**Files:**
- Create: `src-tauri/src/errors.rs`
- Create: `src-tauri/src/migrations/0001_bootstrap.sql`
- Create: `src-tauri/src/db/mod.rs`
- Create: `src-tauri/src/db/migrations.rs`
- Create: `src-tauri/tests/migrations.rs`
- Modify: `src-tauri/src/lib.rs`（先只加 `pub mod db; pub mod errors;`）

**Interfaces:**
- Consumes: `rusqlite::Connection`、`sha2`、`hex`、`tempfile`（测试）。
- Produces:
  - `pub enum AppError`（`Database`、`Io`、`Migration`、`Internal`），`code() -> &'static str`，`user_message() -> String`
  - `pub fn open_database(path: &std::path::Path) -> Result<rusqlite::Connection, AppError>`
  - `pub struct Migration { pub version: i64, pub name: &'static str, pub sql: &'static str }`
  - `pub struct MigrationReport { pub applied_versions: Vec<i64>, pub current_version: i64 }`
  - `pub fn run_migrations(conn: &mut Connection) -> Result<MigrationReport, AppError>`
  - `pub fn run_migrations_with(conn: &mut Connection, migrations: &[Migration]) -> Result<MigrationReport, AppError>`

- [x] **Step 1: 写失败的迁移测试**

Create `src-tauri/tests/migrations.rs`:
```rust
use salon_manager_lib::db::migrations::{run_migrations, run_migrations_with, Migration};
use salon_manager_lib::db::open_database;
use salon_manager_lib::errors::AppError;

fn temp_db_path(dir: &std::path::Path) -> std::path::PathBuf {
    dir.join("salon.db")
}

#[test]
fn applies_bootstrap_and_sets_pragmas() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();
    let report = run_migrations(&mut conn).unwrap();

    assert_eq!(report.current_version, 1);
    assert_eq!(report.applied_versions, vec![1]);

    let settings: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='settings'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(settings, 1);

    let journal: String = conn.query_row("PRAGMA journal_mode", [], |row| row.get(0)).unwrap();
    assert_eq!(journal.to_lowercase(), "wal");
    let foreign_keys: i64 = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0)).unwrap();
    assert_eq!(foreign_keys, 1);

    let checksum: String = conn
        .query_row("SELECT checksum FROM schema_migrations WHERE version = 1", [], |row| row.get(0))
        .unwrap();
    assert_eq!(checksum.len(), 64);
}

#[test]
fn migrations_are_idempotent() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();
    let second = run_migrations(&mut conn).unwrap();

    assert!(second.applied_versions.is_empty());
    assert_eq!(second.current_version, 1);
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM schema_migrations", [], |row| row.get(0))
        .unwrap();
    assert_eq!(rows, 1);
}

#[test]
fn rejects_checksum_mismatch_without_applying_new_sql() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();

    let original = Migration {
        version: 1,
        name: "test_one",
        sql: "CREATE TABLE test_one (id INTEGER PRIMARY KEY);",
    };
    run_migrations_with(&mut conn, &[original]).unwrap();

    let changed = Migration {
        version: 1,
        name: "test_one",
        sql: "CREATE TABLE test_one (id INTEGER PRIMARY KEY, extra TEXT); CREATE TABLE should_not_exist (id INTEGER);",
    };
    let error = run_migrations_with(&mut conn, &[changed]).unwrap_err();
    assert!(matches!(error, AppError::Migration(_)));

    let leaked: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='should_not_exist'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(leaked, 0);
}

#[test]
fn rejects_database_newer_than_app() {
    let dir = tempfile::tempdir().unwrap();
    let path = temp_db_path(dir.path());
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();
    conn.execute(
        "INSERT INTO schema_migrations (version, name, checksum, applied_at) VALUES (99, 'future', 'deadbeef', '2026-01-01T00:00:00.000Z')",
        [],
    )
    .unwrap();

    let error = run_migrations(&mut conn).unwrap_err();
    assert!(matches!(error, AppError::Migration(_)));
}

#[test]
fn works_when_db_path_contains_chinese_and_spaces() {
    let dir = tempfile::tempdir().unwrap();
    let nested = dir.path().join("理发店 测试");
    std::fs::create_dir_all(&nested).unwrap();
    let path = nested.join("会员 数据库.db");
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();

    let settings: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='settings'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(settings, 1);
}
```

- [x] **Step 2: 运行测试，确认先失败**

Run:
```bash
cd src-tauri
cargo test --test migrations
```
Expected: 编译失败，提示 `db`、`errors`、`open_database` 等不存在。失败是预期。

- [x] **Step 3: 实现错误类型**

`src-tauri/src/errors.rs`:
```rust
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("数据库错误：{0}")]
    Database(#[from] rusqlite::Error),
    #[error("文件系统错误：{0}")]
    Io(#[from] std::io::Error),
    #[error("数据库迁移错误：{0}")]
    Migration(String),
    #[error("内部错误：{0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Database(_) => "DB_ERROR",
            Self::Io(_) => "IO_ERROR",
            Self::Migration(_) => "MIGRATION_ERROR",
            Self::Internal(_) => "INTERNAL",
        }
    }

    pub fn user_message(&self) -> String {
        match self {
            Self::Migration(detail) => format!(
                "数据库迁移失败：{detail}。请先备份数据库文件，再联系维护人员。"
            ),
            Self::Database(_) | Self::Io(_) => {
                "本地数据库操作失败，请查看日志或联系维护人员。".to_string()
            }
            Self::Internal(detail) => format!("内部错误：{detail}。请重启应用后重试。"),
        }
    }
}
```

- [x] **Step 4: 创建 bootstrap 迁移**

`src-tauri/src/migrations/0001_bootstrap.sql`:
```sql
CREATE TABLE settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
```

- [x] **Step 5: 实现数据库连接和迁移执行器**

`src-tauri/src/db/mod.rs`:
```rust
pub mod migrations;

use std::path::Path;
use std::time::Duration;

use rusqlite::Connection;

use crate::errors::AppError;

pub fn open_database(path: &Path) -> Result<Connection, AppError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    let mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    if !mode.eq_ignore_ascii_case("wal") {
        return Err(AppError::Migration(format!(
            "无法启用 WAL，当前 journal_mode={mode}"
        )));
    }
    conn.pragma_update(None, "synchronous", "FULL")?;
    Ok(conn)
}
```

`src-tauri/src/db/migrations.rs`:
```rust
use std::collections::HashMap;

use rusqlite::{params, Connection, TransactionBehavior};
use sha2::{Digest, Sha256};

use crate::errors::AppError;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

pub struct MigrationReport {
    pub applied_versions: Vec<i64>,
    pub current_version: i64,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "bootstrap",
    sql: include_str!("../migrations/0001_bootstrap.sql"),
}];

fn checksum(sql: &str) -> String {
    hex::encode(Sha256::digest(sql.as_bytes()))
}

fn ensure_migrations_table(conn: &Connection) -> Result<(), AppError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            checksum TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )?;
    Ok(())
}

pub fn run_migrations(conn: &mut Connection) -> Result<MigrationReport, AppError> {
    run_migrations_with(conn, MIGRATIONS)
}

pub fn run_migrations_with(
    conn: &mut Connection,
    migrations: &[Migration],
) -> Result<MigrationReport, AppError> {
    ensure_migrations_table(conn)?;

    let applied: HashMap<i64, (String, String)> = {
        let mut stmt = conn.prepare("SELECT version, name, checksum FROM schema_migrations")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, (row.get::<_, String>(1)?, row.get::<_, String>(2)?)))
        })?;
        let mut map = HashMap::new();
        for row in rows {
            let (version, value) = row?;
            map.insert(version, value);
        }
        map
    };

    let available: std::collections::HashSet<i64> =
        migrations.iter().map(|migration| migration.version).collect();
    if let Some(future_version) = applied.keys().find(|version| !available.contains(version)) {
        return Err(AppError::Migration(format!(
            "数据库版本 {future_version} 高于当前应用支持的版本，请先升级应用"
        )));
    }

    let mut last_version = 0;
    let mut applied_versions = Vec::new();
    for migration in migrations {
        if migration.version <= last_version {
            return Err(AppError::Migration("迁移版本必须严格递增".to_string()));
        }
        last_version = migration.version;

        let expected = checksum(migration.sql);
        if let Some((name, stored_checksum)) = applied.get(&migration.version) {
            if name != migration.name || stored_checksum != &expected {
                return Err(AppError::Migration(format!(
                    "迁移 {}（{}）的校验和与数据库记录不一致，已停止启动",
                    migration.version, migration.name
                )));
            }
            continue;
        }

        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(migration.sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, name, checksum, applied_at)
             VALUES (?1, ?2, ?3, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))",
            params![migration.version, migration.name, expected],
        )?;
        tx.commit()?;
        applied_versions.push(migration.version);
    }

    Ok(MigrationReport {
        applied_versions,
        current_version: last_version,
    })
}
```

- [x] **Step 6: 在 lib.rs 暴露模块**

At the top of `src-tauri/src/lib.rs`:
```rust
pub mod db;
pub mod errors;
```
Keep the rest of the scaffold's `run()` temporarily.

- [x] **Step 7: 运行测试与静态检查**

Run:
```bash
cd src-tauri
cargo fmt
cargo test --test migrations
cargo clippy --all-targets -- -D warnings
```
Expected: 5 个迁移测试全部通过；clippy 无警告。

- [x] **Step 8: 记录检查点**

Run:
```bash
git status --short
git diff --stat
```
Expected: 只出现本任务文件；不提交。

---

### Task 4: 统一响应、健康检查、应用状态与 Tauri 装配

**Files:**
- Create: `src-tauri/src/models/mod.rs`
- Create: `src-tauri/src/models/response.rs`
- Create: `src-tauri/src/models/health.rs`
- Create: `src-tauri/src/services/mod.rs`
- Create: `src-tauri/src/services/health.rs`
- Create: `src-tauri/src/state.rs`
- Create: `src-tauri/src/commands/mod.rs`
- Create: `src-tauri/src/commands/health.rs`
- Create: `src-tauri/tests/health.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/main.rs`（如需）
- Modify: `src-tauri/capabilities/default.json`（如使用 log/single-instance 需要的权限）

**Interfaces:**
- Consumes: Task 3 的 `AppError`、`open_database`、`run_migrations`。
- Produces:
  - `ApiResponse<T> { success: bool, data: Option<T>, error: Option<ApiError> }`，`ApiResponse::ok(T)`、`ApiResponse::err(ApiError)`
  - `ApiError { code: String, message: String, details: Option<serde_json::Value> }`
  - `HealthInfo { ok, app_version, db_path, schema_version, journal_mode, foreign_keys }`，serde camelCase
  - `AppState { db: Mutex<Connection>, db_path: PathBuf }`
  - `collect_health(conn: &Connection, db_path: &Path, app_version: &str) -> Result<HealthInfo, AppError>`
  - Tauri command `health_check`，返回 `ApiResponse<HealthInfo>`
  - 启动时创建 AppData 目录、打开数据库、执行迁移、注册单实例与日志插件。

- [x] **Step 1: 写失败的健康检查测试**

Create `src-tauri/tests/health.rs`:
```rust
use salon_manager_lib::db::migrations::run_migrations;
use salon_manager_lib::db::open_database;
use salon_manager_lib::services::health::collect_health;

#[test]
fn health_reports_schema_pragmas_and_camel_case_json() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("salon.db");
    let mut conn = open_database(&path).unwrap();
    run_migrations(&mut conn).unwrap();

    let info = collect_health(&conn, &path, "0.1.0").unwrap();
    assert!(info.ok);
    assert_eq!(info.schema_version, 1);
    assert_eq!(info.journal_mode.to_lowercase(), "wal");
    assert!(info.foreign_keys);
    assert_eq!(info.db_path, path.to_string_lossy().to_string());

    let expected_db_path = path.to_string_lossy().to_string();
    let json = serde_json::to_value(&info).unwrap();
    assert_eq!(json["appVersion"].as_str(), Some("0.1.0"));
    assert_eq!(json["schemaVersion"].as_i64(), Some(1));
    assert_eq!(json["journalMode"].as_str(), Some("wal"));
    assert_eq!(json["foreignKeys"].as_bool(), Some(true));
    assert_eq!(json["dbPath"].as_str(), Some(expected_db_path.as_str()));
}
```

- [x] **Step 2: 运行测试，确认先失败**

Run:
```bash
cd src-tauri
cargo test --test health
```
Expected: 编译失败，提示 `services::health`、`HealthInfo` 不存在。

- [x] **Step 3: 实现统一响应和健康模型**

`src-tauri/src/models/response.rs`:
```rust
use serde::Serialize;

use crate::errors::AppError;

#[derive(Debug, Serialize)]
pub struct ApiError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: Option<T>,
    pub error: Option<ApiError>,
}

impl<T> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self { success: true, data: Some(data), error: None }
    }

    pub fn err(error: ApiError) -> Self {
        Self { success: false, data: None, error: Some(error) }
    }
}

impl<T> From<AppError> for ApiResponse<T> {
    fn from(error: AppError) -> Self {
        Self::err(ApiError {
            code: error.code().to_string(),
            message: error.user_message(),
            details: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn success_serializes_data_and_null_error() {
        let json = serde_json::to_value(ApiResponse::ok(1)).unwrap();
        assert_eq!(json["success"].as_bool(), Some(true));
        assert_eq!(json["data"].as_i64(), Some(1));
        assert!(json["error"].is_null());
    }

    #[test]
    fn error_serializes_code_and_null_data() {
        let json = serde_json::to_value(ApiResponse::<i32>::err(ApiError {
            code: "DB_ERROR".into(),
            message: "数据库不可用".into(),
            details: None,
        }))
        .unwrap();
        assert_eq!(json["success"].as_bool(), Some(false));
        assert!(json["data"].is_null());
        assert_eq!(json["error"]["code"].as_str(), Some("DB_ERROR"));
    }
}
```
`src-tauri/src/models/health.rs`:
```rust
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthInfo {
    pub ok: bool,
    pub app_version: String,
    pub db_path: String,
    pub schema_version: i64,
    pub journal_mode: String,
    pub foreign_keys: bool,
}
```
`src-tauri/src/models/mod.rs`:
```rust
pub mod health;
pub mod response;
```

- [x] **Step 4: 实现健康服务**

`src-tauri/src/services/health.rs`:
```rust
use std::path::Path;

use rusqlite::Connection;

use crate::errors::AppError;
use crate::models::health::HealthInfo;

pub fn collect_health(
    conn: &Connection,
    db_path: &Path,
    app_version: &str,
) -> Result<HealthInfo, AppError> {
    let schema_version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    let journal_mode: String =
        conn.query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
    let foreign_keys: i64 =
        conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
    let wal_ok = journal_mode.eq_ignore_ascii_case("wal");

    Ok(HealthInfo {
        ok: foreign_keys == 1 && wal_ok && schema_version > 0,
        app_version: app_version.to_string(),
        db_path: db_path.to_string_lossy().to_string(),
        schema_version,
        journal_mode,
        foreign_keys: foreign_keys == 1,
    })
}
```
`src-tauri/src/services/mod.rs`:
```rust
pub mod health;
```

- [x] **Step 5: 实现 AppState 和命令**

`src-tauri/src/state.rs`:
```rust
use std::path::PathBuf;
use std::sync::Mutex;

use rusqlite::Connection;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub db_path: PathBuf,
}

impl AppState {
    pub fn new(db: Connection, db_path: PathBuf) -> Self {
        Self { db: Mutex::new(db), db_path }
    }
}
```
`src-tauri/src/commands/health.rs`:
```rust
use tauri::State;

use crate::errors::AppError;
use crate::models::response::ApiResponse;
use crate::services::health::collect_health;
use crate::state::AppState;

#[tauri::command]
pub fn health_check(state: State<'_, AppState>) -> ApiResponse<crate::models::health::HealthInfo> {
    let result = (|| -> Result<_, AppError> {
        let conn = state
            .db
            .lock()
            .map_err(|_| AppError::Internal("数据库连接锁已损坏".to_string()))?;
        collect_health(&conn, &state.db_path, env!("CARGO_PKG_VERSION"))
    })();

    match result {
        Ok(info) => ApiResponse::ok(info),
        Err(error) => {
            log::error!("health_check failed: {error:?}");
            ApiResponse::from(error)
        }
    }
}
```
`src-tauri/src/commands/mod.rs`:
```rust
pub mod health;
```

- [x] **Step 6: 装配 Tauri 启动流程**

Replace `src-tauri/src/lib.rs` with a version that:
- declares `pub mod commands; pub mod db; pub mod errors; pub mod models; pub mod services; pub mod state;`
- registers `tauri_plugin_single_instance` first, then `tauri_plugin_log`, then `tauri_plugin_opener` if the scaffold has it
- in `.setup`, resolves `app.path().app_data_dir()`, creates it, opens `salon.db`, runs migrations, logs the path/version, and `app.manage(AppState::new(conn, db_path))`
- registers `commands::health::health_check`
- focuses the `main` window when a second instance starts

Key setup shape:
```rust
let app_data_dir = app.path().app_data_dir()?;
std::fs::create_dir_all(&app_data_dir)?;
let db_path = app_data_dir.join("salon.db");
let mut conn = db::open_database(&db_path)?;
let report = db::migrations::run_migrations(&mut conn)?;
log::info!("database ready: {:?} schema={}", db_path, report.current_version);
app.manage(AppState::new(conn, db_path));
```
Use `tauri::Manager` for `app.manage`/`get_webview_window`. Configure `tauri_plugin_log` with a file target under the app log directory; if the installed plugin's `TargetKind::LogDir` shape differs, use the default builder and record the actual path in README.

- [x] **Step 7: 运行测试和编译检查**

Run:
```bash
cd src-tauri
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
cargo check
```
Expected: 迁移测试、健康测试、响应序列化测试全部通过；clippy 无警告。

- [x] **Step 8: 记录检查点**

Run:
```bash
git status --short
```
Expected: Task 4 文件显示为新增/修改；不提交。

---

### Task 5: 前端 API 客户端、类型与 Pinia 状态

**Files:**
- Create: `src/types/api.ts`
- Create: `src/types/health.ts`
- Create: `src/api/client.ts`
- Create: `src/api/health.ts`
- Create: `src/api/client.test.ts`
- Create: `src/stores/app.ts`
- Modify: `package.json`（`test` 脚本已在 Task 2 配置）

**Interfaces:**
- Consumes: Rust 的 `ApiResponse` 形状和 `health_check` 命令。
- Produces:
  - `ApiError`、`ApiResponse<T>` TypeScript 类型
  - `HealthInfo` 类型
  - `ApiClientError extends Error`，带 `code: string`、`details?: unknown`
  - `unwrapResponse<T>(res: ApiResponse<T>): T`
  - `invokeCommand<T>(command: string, args?: Record<string, unknown>): Promise<T>`
  - `getHealth(): Promise<HealthInfo>`
  - `useAppStore()`：`health`、`loading`、`error`、`loadHealth()`

- [x] **Step 1: 写失败的 API 客户端测试**

Create `src/api/client.test.ts`:
```ts
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { ApiClientError, invokeCommand, unwrapResponse } from './client'
import type { ApiResponse } from '@/types/api'

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }))
const mockedInvoke = vi.mocked(invoke)

describe('unwrapResponse', () => {
  it('returns data on success', () => {
    const response: ApiResponse<{ id: number }> = {
      success: true,
      data: { id: 1 },
      error: null,
    }
    expect(unwrapResponse(response)).toEqual({ id: 1 })
  })

  it('throws ApiClientError with code and message on failure', () => {
    const response: ApiResponse<never> = {
      success: false,
      data: null,
      error: { code: 'DB_ERROR', message: '数据库不可用' },
    }
    expect(() => unwrapResponse(response)).toThrowError(ApiClientError)
    try {
      unwrapResponse(response)
    } catch (error) {
      expect((error as ApiClientError).code).toBe('DB_ERROR')
      expect((error as ApiClientError).message).toBe('数据库不可用')
    }
  })

  it('throws INTERNAL when success has no data', () => {
    const response = {
      success: true,
      data: null,
      error: null,
    } as unknown as ApiResponse<never>
    expect(() => unwrapResponse(response)).toThrowError(ApiClientError)
  })
})

describe('invokeCommand', () => {
  beforeEach(() => {
    mockedInvoke.mockReset()
  })

  it('returns unwrapped data', async () => {
    mockedInvoke.mockResolvedValue({
      success: true,
      data: { ok: true },
      error: null,
    })
    await expect(invokeCommand('health_check')).resolves.toEqual({ ok: true })
  })

  it('wraps IPC failures in ApiClientError', async () => {
    mockedInvoke.mockRejectedValue(new Error('state not managed'))
    await expect(invokeCommand('health_check')).rejects.toMatchObject({
      code: 'IPC_ERROR',
      message: '无法连接本地服务，请重启应用后重试。',
    })
  })
})
```

- [x] **Step 2: 运行测试，确认先失败**

Run:
```bash
npm run test
```
Expected: 失败，提示 `./client` 或 `@/types/api` 不存在。

- [x] **Step 3: 实现类型、客户端和 store**

`src/types/api.ts`:
```ts
export interface ApiError {
  code: string
  message: string
  details?: unknown
}

export type ApiResponse<T> =
  | { success: true; data: T; error: null }
  | { success: false; data: null; error: ApiError }
```
`src/types/health.ts`:
```ts
export interface HealthInfo {
  ok: boolean
  appVersion: string
  dbPath: string
  schemaVersion: number
  journalMode: string
  foreignKeys: boolean
}
```
`src/api/client.ts`:
```ts
import { invoke } from '@tauri-apps/api/core'
import type { ApiResponse } from '@/types/api'

export class ApiClientError extends Error {
  constructor(
    public readonly code: string,
    message: string,
    public readonly details?: unknown,
  ) {
    super(message)
    this.name = 'ApiClientError'
  }
}

export function unwrapResponse<T>(response: ApiResponse<T>): T {
  if (response.success && response.data !== null) return response.data
  if (!response.success && response.error) {
    throw new ApiClientError(response.error.code, response.error.message, response.error.details)
  }
  throw new ApiClientError('INTERNAL', '本地服务返回了无效结果，请重试。')
}

export async function invokeCommand<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  try {
    const response = await invoke<ApiResponse<T>>(command, args)
    return unwrapResponse(response)
  } catch (error) {
    if (error instanceof ApiClientError) throw error
    throw new ApiClientError('IPC_ERROR', '无法连接本地服务，请重启应用后重试。', error)
  }
}
```
`src/api/health.ts`:
```ts
import { invokeCommand } from './client'
import type { HealthInfo } from '@/types/health'

export function getHealth(): Promise<HealthInfo> {
  return invokeCommand<HealthInfo>('health_check')
}
```
`src/stores/app.ts`:
```ts
import { defineStore } from 'pinia'
import { getHealth } from '@/api/health'
import type { HealthInfo } from '@/types/health'

export const useAppStore = defineStore('app', {
  state: () => ({
    health: null as HealthInfo | null,
    loading: false,
    error: '',
  }),
  actions: {
    async loadHealth() {
      this.loading = true
      this.error = ''
      try {
        this.health = await getHealth()
      } catch (error) {
        this.health = null
        this.error = error instanceof Error ? error.message : '无法连接本地服务，请重试。'
      } finally {
        this.loading = false
      }
    },
  },
})
```

- [x] **Step 4: 运行测试、类型检查和 lint**

Run:
```bash
npm run test
npm run typecheck
npm run lint
```
Expected: 全部通过。若 ESLint 对测试文件的 `as unknown as` 报错，调整规则或改写测试，但不要放宽生产代码规则。若 Vitest 对 `invoke` 的泛型 mock 报类型错误，只在测试文件里用局部断言或 `as never`，不要放宽生产类型。

- [x] **Step 5: 记录检查点**

Run:
```bash
git status --short
```
Expected: 新增前端 API 文件；不提交。

---

### Task 6: 中文界面外壳、路由、健康状态展示

**Files:**
- Modify: `src/main.ts`
- Modify: `src/App.vue`
- Delete/Replace: `src/style.css` → `src/styles/index.css`
- Delete: `src/components/HelloWorld.vue`、脚手架演示用 SVG（保留窗口图标）
- Create: `src/router/index.ts`
- Create: `src/components/layout/AppLayout.vue`
- Create: `src/components/layout/AppSidebar.vue`
- Create: `src/components/layout/AppHeader.vue`
- Create: `src/components/common/PagePlaceholder.vue`
- Create: `src/views/cashier/CashierView.vue`
- Create: `src/views/customers/CustomerListView.vue`
- Create: `src/views/customers/CustomerDetailView.vue`
- Create: `src/views/transactions/TransactionListView.vue`
- Create: `src/views/reports/ReportsView.vue`
- Create: `src/views/staff/StaffListView.vue`
- Create: `src/views/audit/AuditLogView.vue`
- Create: `src/views/settings/SettingsView.vue`
- Create: `src/views/login/LoginView.vue`
- Create: `src/views/setup/SetupView.vue`
- Create: `src/views/NotFoundView.vue`

**Interfaces:**
- Consumes: `useAppStore`、`getHealth`、`Router`/`Pinia`。
- Produces: 可运行的中文空壳；默认 `/cashier`；所有阶段 3-5 页面有占位；顶栏显示数据库健康状态；路由使用 hash history。

- [x] **Step 1: 配置入口、全局样式和主题**

`src/main.ts`: 创建 Vue app，`app.use(createPinia())`、`app.use(router)`，导入 `@/styles/index.css`，挂载。
`src/App.vue`: 使用 `n-config-provider`（`locale=zhCN`、`date-locale=dateZhCN`、`theme-overrides`）、`n-message-provider`、`n-dialog-provider`、`n-global-style`，内部 `<router-view />`。
`src/styles/index.css` 至少包含：
```css
:root {
  font-family: "Microsoft YaHei UI", "Microsoft YaHei", "PingFang SC", sans-serif;
  color: #1f2937;
  background: #f5f7fa;
}
* { box-sizing: border-box; }
html, body, #app { height: 100%; margin: 0; }
body { min-width: 1280px; }
```
主题建议：主色 `#2563eb`，圆角 8px，成功/警告/错误沿用 Naive UI 默认语义色；不要引入远程字体。

- [x] **Step 2: 创建路由与占位页**

`src/router/index.ts` 使用 `createWebHashHistory()`，路由：
```ts
const routes = [
  {
    path: '/',
    component: AppLayout,
    redirect: '/cashier',
    children: [
      { path: 'cashier', name: 'cashier', component: CashierView, meta: { title: '收银台' } },
      { path: 'customers', name: 'customers', component: CustomerListView, meta: { title: '客户管理' } },
      { path: 'customers/:id', name: 'customer-detail', component: CustomerDetailView, meta: { title: '客户详情' } },
      { path: 'transactions', name: 'transactions', component: TransactionListView, meta: { title: '流水查询' } },
      { path: 'reports', name: 'reports', component: ReportsView, meta: { title: '报表' } },
      { path: 'staff', name: 'staff', component: StaffListView, meta: { title: '员工管理' } },
      { path: 'audit-logs', name: 'audit-logs', component: AuditLogView, meta: { title: '审计日志' } },
      { path: 'settings', name: 'settings', component: SettingsView, meta: { title: '系统设置' } },
    ],
  },
  { path: '/login', name: 'login', component: LoginView, meta: { public: true } },
  { path: '/setup', name: 'setup', component: SetupView, meta: { public: true } },
  { path: '/:pathMatch(.*)*', name: 'not-found', component: NotFoundView },
]
```
阶段 1 不加登录守卫；`/` 直接进入收银台占位页。`AppSidebar` 的菜单 key 与路由路径一致（`/cashier` 等）；客户详情 `/customers/:id` 的菜单高亮回退到 `/customers`。

- [x] **Step 3: 创建占位组件和业务页面骨架**

`PagePlaceholder.vue` props：
```ts
defineProps<{ title: string; description: string; phase: string }>()
```
模板用 `n-card` + `n-tag` + 说明文字，保持留白；不写业务交互。
各管理页使用：
```vue
<PagePlaceholder title="客户管理" description="客户搜索、新增、编辑和会员卡信息将在阶段 3 实现。" phase="阶段 3" />
```
登录/初始化页使用居中的 `n-card`，说明“阶段 3 实现”，并提供进入 `/cashier` 的按钮，方便阶段 1 验证。404 页面提供“返回收银台”按钮。

- [x] **Step 4: 创建布局与健康状态**

`AppLayout.vue`：`n-layout has-sider` + 220px `n-layout-sider` + 右侧 header/content；`onMounted(() => appStore.loadHealth())`；内容区渲染 `<router-view />`。
`AppSidebar.vue`：`n-menu`，菜单项：
- 收银台 `/cashier`（CashOutline）
- 客户管理 `/customers`（PeopleOutline）
- 流水查询 `/transactions`（ReceiptOutline）
- 报表 `/reports`（StatsChartOutline）
- 员工管理 `/staff`（PersonOutline）
- 审计日志 `/audit-logs`（ShieldCheckmarkOutline）
- 系统设置 `/settings`（SettingsOutline）
选中 key 取 `route.path`；选择后 `router.push(key)`。
`AppHeader.vue`：左侧显示“理发店会员管理系统”和“阶段 1”标签；右侧显示健康状态：
- loading：`n-tag type="default"` “正在检查数据库…”
- `appStore.health?.ok`：`n-tag type="success"` “数据库已连接”
- `appStore.error`：`n-tag type="error"` “数据库未连接”，并显示重试按钮调用 `loadHealth`
`CashierView.vue`：顶部 `n-card` 显示阶段 1 说明；下方 `n-card` 显示健康详情（应用版本、数据库路径、schema 版本、journal 模式、foreign_keys），错误时显示 `n-alert` + “重试”按钮；不实现任何金额操作。

- [x] **Step 5: 清理脚手架演示代码**

Remove the demo `greet` command from `src-tauri/src/lib.rs`（如果 Task 4 未清理），删除 `src/components/HelloWorld.vue`、`src/assets/vue.svg`、`public/vite.svg` 等未使用演示资源；保留 Tauri 窗口图标 `src-tauri/icons/`。如果 `index.html` 还引用 `/vite.svg`，删除该 favicon link 或改为项目图标，避免控制台 404。

- [x] **Step 6: 类型检查、lint、构建**

Run:
```bash
npm run typecheck
npm run lint
npm run test
npm run build
```
Expected: 全部通过；`dist/` 生成。

- [x] **Step 7: 启动 Tauri 并手验**

Run:
```bash
npm run tauri:dev
```
Expected:
- 窗口标题为“理发店会员管理系统”，尺寸约 1366×768。
- 顶栏健康状态为绿色“数据库已连接”。
- 收银台占位页显示数据库路径、schema 版本 1、journal 模式 `wal`、`foreign_keys=true`。
- 左侧菜单可切换到客户、流水、报表、员工、审计、设置占位页，无白屏。
- 访问 `#/login`、`#/setup` 显示占位卡片；访问不存在路径显示 404。
- 关闭应用后，`%APPDATA%\com.salon.manager\salon.db` 存在。
Stop the dev process after verification.

- [x] **Step 8: 记录检查点**

Run:
```bash
git status --short
```
Expected: 前端页面和布局文件新增；不提交。

---

### Task 7: README、阶段说明与完整验证

**Files:**
- Create/Modify: `README.md`
- Create: `docs/phase-1.md`
- Modify: `docs/superpowers/plans/2026-12-12-phase-1-scaffold.md`（勾选完成项）

**Interfaces:**
- Consumes: 前 6 个任务的全部产物。
- Produces: 可供用户运行、验证和继续阶段的文档；阶段 1 交付说明。

- [x] **Step 1: 写 README**

`README.md` 至少包含：
- 项目名称、阶段状态（阶段 1 空壳）。
- 环境要求：Node 20+、npm、Rust stable MSVC、VS 2022 Build Tools C++、WebView2。
- 安装：`npm install`；开发：`npm run tauri:dev`；前端构建：`npm run build`；安装包：阶段 5 提供。
- 质量命令：`npm run typecheck`、`npm run lint`、`npm run test`、`cargo fmt --check`、`cargo check`、`cargo clippy -- -D warnings`、`cargo test`。
- 数据库位置：`%APPDATA%\com.salon.manager\salon.db`；迁移目录与 checksum 机制；日志位置。
- 目录结构简述。
- 阶段 1 不包含登录、客户/卡/流水表、账务操作、备份打包；这些在后续阶段。
- 设计文档链接：`docs/superpowers/specs/2026-12-12-salon-management-design.md`。

- [x] **Step 2: 写阶段 1 说明**

`docs/phase-1.md` 至少包含：
- 实现内容清单（脚手架、迁移、健康检查、页面占位）。
- 如何运行（命令、数据库路径）。
- 如何验证（逐条命令 + 预期结果 + 手验步骤）。
- 已知限制（无登录、无业务表、无账务、无备份、无安装包）。
- 下一阶段入口：阶段 2 数据库与核心服务。

- [x] **Step 3: 跑完整验收命令**

Run:
```bash
npm run typecheck
npm run lint
npm run test
npm run build
cd src-tauri
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```
Expected: 全部通过，无警告、无失败测试。

- [x] **Step 4: 复核数据库产物**

Run（应用至少启动过一次后）:
```bash
ls "$APPDATA/com.salon.manager/salon.db"
```
Expected: 文件存在。可在应用健康卡片中核对 schema 版本 1、`wal`、`foreign_keys=true`。

- [x] **Step 5: 记录最终检查点并暂停**

Run:
```bash
git status --short
git diff --stat
```
Expected: 列出阶段 1 全部改动；不提交。向用户汇报：实现内容、如何运行、如何验证、已知限制，并等待确认后再进入阶段 2。

---

## Self-Review Notes

- **Spec coverage:** 阶段 1 要求的环境、脚手架、目录、统一响应、SQLite 连接、迁移机制、页面占位、README 都有对应任务；业务表、登录、账务、备份明确留给后续阶段。
- **Type consistency:** Rust `HealthInfo` 使用 `#[serde(rename_all = "camelCase")]`，与 TS `HealthInfo` 字段一致；`ApiResponse` 的 `success/data/error` 与 TS 类型一致；命令名 `health_check` 前后一致。
- **Review Focus tests:** 中文/空格路径、checksum 不一致、数据库版本过新、迁移幂等、IPC 失败都有测试或手验步骤；中文布局和 1366×768 在 Task 6 手验。
- **Commit policy:** 遵守当前会话未授权提交的约束，所有任务只做检查点，不自动 commit。
