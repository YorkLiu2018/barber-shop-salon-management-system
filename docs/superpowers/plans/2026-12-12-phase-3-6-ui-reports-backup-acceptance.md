# 阶段 3–6 Implementation Plan（基础 UI、报表/权限、备份打包、验收）

> 用户已明确要求连续完成剩余全部工作、不再逐阶段暂停。本计划合并设计 §11 的阶段 3–6。

**Goal:** 交付一个可安装、可离线运行、可备份恢复的 Windows 单机理发店管理系统。

**Architecture:** 保持阶段 1/2 的分层：Vue 页面 → API 封装 → Tauri 命令 → Rust service → rusqlite。新增设置/审计查询/报表/备份恢复/CSV 命令；前端接入登录、客户、收银台、流水、报表、员工、审计、设置。

**Tech Stack:** Tauri v2、Vue 3 strict、Naive UI、ECharts、rusqlite（WAL）、Argon2、NSIS。

---

## Task A: 后端系统服务（设置、审计查询、报表）

- [x] 模型：`SetupStatus`、`AuditLogPublic/Filter`、`ReportSummary/TrendPoint/BalanceRanking/StaffOps/ServiceSales/ReportOverview`。
- [x] `services/settings.rs`：读取店名/初始化状态/最近备份时间/备份是否超过 7 天；管理员更新店名。
- [x] `services/audit_query.rs`：管理员分页查询审计，action/result/operator/from/to 过滤，join 员工姓名。
- [x] `services/reports.rs`：按本地时区计算今日/本月边界，统计充值/赠送/消费/退款/调账/新客户；近 7/30 天趋势；余额排行；员工操作；项目销量。
- [x] `commands/system.rs`：`get_setup_status`、`get_app_settings`、`update_shop_name`、`list_audit_logs`、`get_report_overview`。
- [x] 测试：设置/初始化状态；审计过滤权限；报表金额与本地日边界。

## Task B: 备份恢复、CSV、管理员重置 CLI

- [x] SQLite backup API（`rusqlite` `backup` feature）生成一致性备份；目标目录由用户选择，文件名带本地时间戳。
- [x] 恢复：管理员密码确认；校验备份 schema=3 且对账通过；恢复前自动备份当前库；用 backup API 覆盖当前连接；恢复后清会话、重新对账、写 `backup_restore` 审计。
- [x] `settings.last_backup_at` 更新；`get_setup_status` 返回 `backupDue`。
- [x] CSV：客户列表、流水列表，UTF-8 BOM，时间戳文件名；管理员权限；审计。
- [x] `src/bin/reset_admin.rs`：本地 CLI，`--db`/`--username`/`--password`，默认 `%APPDATA%\com.salon.manager\salon.db`；调用既有 service。
- [x] 测试：备份文件可打开且数据一致；恢复拒绝坏库/错密码；CSV 表头与行数；CLI service。

## Task C: 命令注册与权限

- [x] 新增命令统一 `AppHandle` + `run_db`；所有管理操作在命令和服务双层校验。
- [x] 备份/恢复/CSV/审计/报表/设置写操作仅管理员；`get_setup_status` 公开。
- [x] 恢复后清空内存会话；`check_integrity` 更新标志。

## Task D: 前端基础（类型、API、认证、路由、布局）

- [x] `types/models.ts` 全量类型；`api/*` 封装。
- [x] `stores/auth.ts`：初始化、登录、登出、setup、isAdmin、backup 提醒。
- [x] 路由守卫：未初始化→`/setup`，未登录→`/login`，管理员页角色限制。
- [x] 布局：店名、当前员工、退出、备份提醒、按角色菜单；页脚版本。
- [x] 金额工具：字符串解析元→分，禁止浮点；格式化；Vitest。

## Task E: 首次初始化、登录、客户管理

- [x] SetupView/LoginView 真实表单与错误提示。
- [x] CustomerListView：搜索、分页/表格、新建/编辑、详情入口、管理员停用/启用。
- [x] CustomerDetailView：卡信息、最近流水、充值/调账入口（调账管理员）。

## Task F: 收银台

- [x] 大字号搜索（姓名/手机号/后四位），客户卡与最近流水。
- [x] 消费：项目网格 + 数量 + 手动金额二选一、合计、二次确认。
- [x] 余额不足：管理员填原因授权；店员输入管理员账号密码+原因。
- [x] 充值：实收+赠送+支付方式，显示到账金额，二次确认。
- [x] 幂等键每次操作生成并在重试时复用；成功后刷新客户与流水。

## Task G: 流水、退款/调账

- [x] 管理员全量流水筛选（类型/客户/员工/日期）+ 分页；详情明细。
- [x] 退款弹窗（金额/原因/可退上限）；调账弹窗（客户/变动/原因/关联）。
- [x] 角色限制与错误提示。

## Task H: 报表、员工、服务项目、审计、设置

- [x] ReportsView：今日/本月卡片、ECharts 7/30 天趋势、余额排行、员工操作、项目销量。
- [x] StaffListView：新增/编辑/重置密码/停用启用；最后管理员保护错误展示。
- [x] ServiceItemsView（设置内或独立页）：维护名称/价格/排序/状态。
- [x] AuditLogView：过滤、分页、JSON 详情。
- [x] SettingsView：店名、修改密码、对账检查、备份/恢复、CSV 导出、数据路径。

## Task I: 打包、文档、验收

- [x] `bundle.targets: nsis`、图标、版本、安装后 AppData 数据库说明；`npm run tauri:build`。
- [x] CLI 构建与随包/文档交付。
- [x] `docs/phase-3.md`…`docs/phase-6.md` 或合并交付说明；README 完整。
- [x] 验收清单逐项测试：全新库初始化、开卡、充值赠送、消费、余额不足、退款上限、店员权限、审计、备份恢复、CSV、断网。
- [x] 全量 `typecheck/lint/test/build`、`fmt/check/clippy/test`。

## Review Focus

1. 恢复备份后连接、会话、对账标志是否一致，是否可能用旧会话继续操作。
2. 金额输入解析是否严格按分，绝不经过浮点；超额/负数/小数位错误被拒绝。
3. 备份文件是否一致（WAL），恢复失败是否保留原库。
4. 前端权限守卫是否可被路由绕过；后端仍是最终防线。
5. 收银台重复点击/重试是否因幂等键复用而不会重复扣款或充值。
