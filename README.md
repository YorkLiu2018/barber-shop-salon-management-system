# 理发店会员管理系统

面向单店理发店的 Windows 单机桌面管理系统，覆盖会员卡、充值、消费、退款、调账、员工权限、流水审计、经营报表、备份恢复和 CSV 导出。数据全部保存在本机 SQLite，不依赖云服务或数据库服务器，断网可正常使用。

当前版本：**v1.1.0**。阶段 1–6 全部完成。核心业务通过 Rust 集成测试，前端通过类型检查、ESLint、Vitest 和构建，已配置 NSIS 安装包。

## 技术栈

- 桌面：Tauri v2（Rust 1.100+，Windows x64）
- 前端：Vue 3 + TypeScript strict + Vite + Pinia + Vue Router + Naive UI + ECharts
- 数据库：SQLite（rusqlite bundled，WAL、foreign_keys=ON）
- 密码：Argon2id（PHC 字符串、随机盐）
- 测试：Rust 集成测试 + Vitest

## 功能

- **登录与员工**：首次初始化管理员、登录/退出、改密、员工新增/编辑/停用/重置密码；最后一个启用管理员受保护。
- **客户与会员卡**：手机号唯一、开客户自动开卡、搜索（姓名/手机号/后四位）、编辑、停用/启用、客户详情与最近流水。
- **收银台**：大字号客户搜索、服务项目选择、数量调整、手动金额、充值（实收+赠送+支付方式）、二次确认、余额不足管理员授权透支。
- **客户消费统计**：选中客户后按年度/月度/季度查看消费曲线、消费总额、笔数、平均每笔和退款金额。
- **流水**：管理员全量查询、类型/客户/员工/日期筛选、分页、明细；退款（累计上限）、调账（必须原因）。
- **报表**：今日/本月充值、赠送、消费、退款、调账、新增客户；近 7/30 天 ECharts 趋势；余额排行；员工操作；项目销量。
- **审计**：登录、客户、员工、充值、消费、退款、调账、备份恢复、CSV 导出等操作可查询，不可删除。
- **使用说明/联系我们**：内置完整操作说明、安装部署环境、备份重要性与操作步骤；联系我们展示开发者刘昌元及电话/邮箱。
- **数据安全**：所有资金写入 SQLite 事务、整数分、幂等键；启动对账，不一致进入安全模式阻断资金命令。
- **备份恢复**：一键备份到用户选择目录、文件名带时间戳；恢复需管理员密码并在恢复前自动备份当前库；超过 7 天未备份温和提醒。
- **导出**：客户列表、流水列表 CSV（UTF-8 BOM，Excel 可直接打开）。
- **管理员密码重置 CLI**：随安装包提供 `reset-admin.exe`，本机离线重置。

## 环境要求（开发）

- Windows 10/11 x64
- Node.js 20+ 与 npm（本机使用 Node 24）
- Rust stable MSVC 工具链
- Visual Studio 2022 Build Tools，勾选“使用 C++ 的桌面开发”（含 Windows SDK）
- WebView2 Runtime（Windows 11 通常自带；安装包已配置离线 WebView2 安装程序，缺失时可离线安装）

```bash
winget install --id Rustlang.Rustup -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e
```

## 开发运行

```bash
npm install
npm run tauri:dev
```

首次启动会进入“首次初始化”，创建店名和管理员账号。之后使用管理员或店员账号登录。

## 打包 Windows 安装包

```bash
npm run tauri:build
```

产物：

- 安装包：`src-tauri/target/release/bundle/nsis/理发店会员管理系统_1.1.0_x64-setup.exe`
- 主程序：`src-tauri/target/release/salon-manager.exe`
- 密码重置工具：安装目录中的 `reset-admin.exe`（构建前会从 `src-tauri/binaries/reset-admin-x86_64-pc-windows-msvc.exe` 打入安装包）

打包前如需重新构建重置工具，可运行：

```powershell
powershell -ExecutionPolicy Bypass -File scripts/build-release.ps1
```

该脚本会重新构建 `reset-admin.exe`、复制 sidecar 并调用 `npm run tauri:build`。

安装后数据库在 `%APPDATA%\com.salon.manager\salon.db`，不会因卸载/升级安装目录而丢失。卸载应用不会删除 AppData 数据库，重装后可继续使用。

## 管理员密码重置

关闭应用后，在安装目录运行：

```bash
reset-admin.exe --db "%APPDATA%\com.salon.manager\salon.db" --username admin --password 新密码
```

不带参数运行会交互式提示。工具只能在能访问本机数据库文件时使用，系统不提供在线找回。

## 数据、备份与恢复

- 数据库：`%APPDATA%\com.salon.manager\salon.db`
- 日志：`%LOCALAPPDATA%\com.salon.manager\logs`
- 恢复前自动备份：`%APPDATA%\com.salon.manager\backups`
- 手动备份：系统设置 → 备份与恢复 → 一键备份到文件夹
- 恢复：选择 `.db` 备份文件并输入当前管理员密码；恢复前自动备份当前库，恢复后需要重新登录
- CSV：系统设置 → 导出 CSV；流水页也可导出当前筛选结果

迁移文件在 `src-tauri/src/migrations/`，已应用迁移不可修改；迁移 SQL 固定 LF，校验和计算前归一化 CRLF。

## 测试与检查

前端：

```bash
npm run typecheck
npm run lint
npm run test
npm run build
```

Rust：

```bash
cd src-tauri
cargo fmt --check
cargo check
cargo clippy --all-targets -- -D warnings
cargo test
```

当前测试规模：Rust **78** 个测试（20 库内 + 58 集成）、Vitest **10** 个测试。详见 [docs/phase-2.md](docs/phase-2.md) 和 [docs/acceptance.md](docs/acceptance.md)。

## 目录结构

```text
src/
  api/            # Tauri invoke 封装
  components/     # 布局、客户、交易、图表组件
  router/         # 路由与登录/角色守卫
  stores/         # Pinia（认证、健康状态）
  styles/         # 全局样式
  types/          # TS 类型
  utils/          # 金额（字符串转分）、格式化、中文标签
  views/          # 初始化、登录、收银台、客户、流水、报表、员工、服务项目、审计、设置
src-tauri/
  src/bin/        # reset-admin CLI
  src/commands/   # 薄命令层（异步 + spawn_blocking）
  src/db/         # 连接与迁移执行器
  src/migrations/ # SQL 迁移
  src/models/     # 实体、响应、设置、报表、审计、备份模型
  src/services/   # 业务服务（不依赖 Tauri）
  src/state.rs    # SQLite 连接、会话、对账标志
  tests/          # Rust 集成测试
docs/
  superpowers/specs/   # 设计文档
  superpowers/plans/   # 各阶段计划
  phase-1.md ... phase-6.md
  acceptance.md        # 验收清单
```

## 已知限制

- 单店、单窗口、单机；不做多用户并发、多门店、云同步。
- 不做小票打印、会员等级、折扣、套餐、预约、库存；不导入历史数据。
- 退款只退到会员卡余额，不支持原路现金退款；充值错误用管理员调账更正。
- 会员卡当前只使用一张默认卡；`frozen`/`closed` 状态已预留，MVP 未提供冻结/换卡操作。
- 备份文件不加密；能访问电脑/数据库文件的人可以重置管理员密码。
- 数据库使用单连接 + `Mutex` 串行访问；适合单机单窗口。
- 报表按运行电脑本地时区统计，修改系统时区可能影响历史日界展示。

## 文档

- 设计文档：[docs/superpowers/specs/2026-12-12-salon-management-design.md](docs/superpowers/specs/2026-12-12-salon-management-design.md)
- 阶段 1：脚手架与架构：[docs/phase-1.md](docs/phase-1.md)
- 阶段 2：数据库与核心服务：[docs/phase-2.md](docs/phase-2.md)
- 阶段 3：登录、客户、收银台：[docs/phase-3.md](docs/phase-3.md)
- 阶段 4：流水、报表、员工/服务项目、审计：[docs/phase-4.md](docs/phase-4.md)
- 阶段 5：备份恢复、CSV、CLI、打包：[docs/phase-5.md](docs/phase-5.md)
- 阶段 6：验收与优化：[docs/phase-6.md](docs/phase-6.md)
- 使用操作/部署/备份说明：[docs/user-guide.md](docs/user-guide.md)
- v1.1.0 发布说明：[docs/release-notes-1.1.0.md](docs/release-notes-1.1.0.md)
- 验收清单：[docs/acceptance.md](docs/acceptance.md)
