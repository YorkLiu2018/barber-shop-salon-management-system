# 阶段 1 交付说明：项目脚手架与架构

- 状态：已完成，等待确认后进入阶段 2
- 目标：可运行的 Tauri v2 + Vue 3 + TypeScript 空壳，打通 SQLite 连接、迁移机制、统一响应、健康检查和中文页面占位

## 1. 实现内容

### 桌面与前端

- Tauri v2 + Vue 3 + TypeScript strict + Vite + Pinia + Vue Router + Naive UI。
- 应用标识 `com.salon.manager`，窗口标题“理发店会员管理系统”，默认 1366×768，最小 1280×720。
- 中文界面外壳：顶栏、侧边栏、收银台占位、客户/流水/报表/员工/审计/设置占位页。
- 登录、首次初始化、404 页面占位。
- 路由使用 hash history，默认进入 `/cashier`。
- 统一 `invokeCommand` / `unwrapResponse` / `ApiClientError`，健康状态通过 Pinia store 展示。

### Rust 与数据库

- 启动时在 `%APPDATA%\com.salon.manager\salon.db` 创建/打开 SQLite。
- PRAGMA：`foreign_keys=ON`、`journal_mode=WAL`、`synchronous=FULL`、`busy_timeout=5000`。
- 迁移执行器：
  - `schema_migrations(version, name, checksum, applied_at)`；
  - 每个迁移单独事务；
  - SHA-256 校验已应用迁移；
  - 幂等；
  - 拒绝数据库版本高于应用；
  - 失败时停止启动并给出中文提示。
- `0001_bootstrap.sql` 创建 `settings` 表；阶段 1 不创建业务表。
- 统一响应 `ApiResponse<T>` / `ApiError`。
- 健康检查命令 `health_check` 返回应用版本、数据库路径、schema 版本、journal 模式、外键状态。
- 单实例插件、文件日志（`%LOCALAPPDATA%\com.salon.manager\logs`）。
- 启动期数据库/迁移失败会写日志并弹出原生“启动失败”提示，显示数据库路径和恢复建议；不会静默退出。
- 迁移 SQL 固定 LF 换行，checksum 计算前归一化 CRLF，避免 Git 换行转换误报。

### 测试

- Rust：10 个测试通过
  - 2 个统一响应序列化测试；
  - 1 个健康检查测试；
  - 5 个迁移测试（bootstrap、幂等、checksum 不一致、数据库版本过新、中文/空格路径）；
  - 1 个 checksum 换行归一化测试；
  - 1 个启动失败提示文案测试。
- 前端：5 个 Vitest 测试通过（响应拆包、错误、IPC 失败包装）。

## 2. 如何运行

```bash
npm install
npm run tauri:dev
```

首次运行会编译 Rust 依赖，可能需要几分钟。启动后：

- 窗口标题应为“理发店会员管理系统”；
- 顶栏右侧显示绿色“数据库已连接”；
- 收银台页面显示数据库路径、schema 版本 1、journal 模式 `wal`、外键约束“已启用”。

数据库文件：`%APPDATA%\com.salon.manager\salon.db`。

日志目录：`%LOCALAPPDATA%\com.salon.manager\logs`。

> 如果直接用浏览器打开 `http://localhost:1420`，没有 Tauri 后端，顶栏会显示“数据库未连接”。这是预期行为，请使用 `npm run tauri:dev` 验证。

## 3. 如何验证

### 3.1 自动化命令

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

预期：

- typecheck/lint 无输出错误；
- Vitest：5 passed；
- 前端构建成功；
- cargo fmt 无差异；
- cargo check/clippy 无错误；
- cargo test：8 passed。

### 3.2 手动检查

1. 运行 `npm run tauri:dev`，确认窗口标题和尺寸。
2. 顶栏应显示绿色“数据库已连接”。
3. 收银台健康卡片应显示：
   - 应用版本 `0.1.0`；
   - Schema 版本 `1`；
   - Journal 模式 `wal`；
   - 外键约束 `已启用`；
   - 数据库路径 `C:\Users\<用户>\AppData\Roaming\com.salon.manager\salon.db`。
4. 点击左侧菜单，客户管理、流水查询、报表、员工管理、审计日志、系统设置都应显示对应占位页，无白屏。
5. 在地址栏/路由中访问 `#/login`、`#/setup`，应显示居中占位卡片；访问不存在的路径应显示 404 和“返回收银台”。
6. 关闭应用后确认数据库文件存在。

阶段 1 已实际验证：

- 窗口 1366×768 逻辑尺寸（2732×1536 物理，200% DPI）；
- 顶栏绿色“数据库已连接”；
- Schema 1、`wal`、外键启用、数据库路径正确；
- 登录、初始化、客户占位、404 页面渲染正常。
- 篡改数据库中的迁移 checksum 后启动：出现“启动失败”原生弹窗，显示数据库路径与恢复建议；日志写入错误；关闭弹窗后应用退出；恢复原库后正常启动并显示绿色健康状态。

## 4. 已知限制

- 没有登录、首次初始化业务、员工权限。
- 没有客户、会员卡、流水、审计日志等业务表；数据库只有 `settings` 与迁移表。
- 没有充值、消费、退款、调账、报表、服务项目维护。
- 没有备份/恢复、CSV 导出。
- 没有 Windows 安装包；阶段 5 配置 NSIS 并在目标机验证。
- 阶段 1 的数据库可以删除后重建；进入阶段 2 产生业务数据后不要手工删除数据库。
- 日志目录可能出现 `salon.log` 和应用名命名的日志文件，均为本地日志，不影响数据。
- 国内网络下 Rust 依赖通过项目内 `.cargo/config.toml` 的 RsProxy 镜像拉取；如可直连 crates.io，可删除该文件。

## 5. 下一阶段

阶段 2：数据库与核心业务服务

- `0002_core_schema.sql`：staff、customers、cards、transactions、audit_logs。
- `0003_service_catalog.sql`：service_items、transaction_items。
- 登录/密码哈希/会话、客户/开卡、充值/消费/退款/调账、审计、对账。
- Rust 集成测试覆盖正常充值、赠送、余额不足、退款、重复手机号、权限拒绝等。

阶段 2 完成后暂停，提供运行和验证说明，等待确认后再进入阶段 3 UI。
