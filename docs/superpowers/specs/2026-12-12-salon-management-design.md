# 理发店沙龙管理系统 设计文档

- 日期：2026-12-12
- 状态：待确认
- 目标平台：Windows x64 单机桌面
- 技术栈：Tauri v2 + Vue 3 + TypeScript + Vite + Pinia + Vue Router + Naive UI + ECharts + SQLite（rusqlite）

## 1. 意图与目标

### 1.1 为什么做

为亲戚经营的单一理发店提供一个不依赖云服务、不需要安装数据库服务器的 Windows 桌面系统，替代纸笔/Excel 记账。收银员在收银台要能快速完成搜索客户、充值、消费、退款；老板要能随时看到余额、流水和报表；换电脑时能靠备份恢复后继续营业。

### 1.2 目标

- 管理客户、会员卡、充值（实收 + 赠送）、消费、退款、管理员调账、余额和员工权限。
- 所有金额以整数“分”存储和计算；每一笔余额变动都有对应流水和审计日志。
- 卡余额随时可以通过流水求和校验；历史流水不可修改、不可物理删除。
- 单机离线运行；SQLite 文件放在 AppData；可打包为 Windows NSIS 安装包。
- 全中文界面，适配 1366×768 及以上分辨率；收银台大字号、少点击、快捷键友好。
- 支持一键备份、恢复前自动备份、CSV 导出。

### 1.3 非目标（MVP 不做）

小票打印、会员等级、折扣、套餐、预约、库存、多店同步、云备份、在线账号体系、强制联网、自动定时备份、短信/微信通知、财务发票。

### 1.4 反目标（即使功能能用也算失败）

- 余额与流水对不上，或出现无法追溯的余额变动。
- 断网、换电脑、恢复备份后无法继续营业。
- 店员可以通过界面或直接调用命令绕过管理员权限。
- 为了功能数量牺牲数据准确性或可恢复性。
- 记录被物理删除或原流水被改写。

## 2. 约束

- 桌面框架：Tauri v2；前端：Vue 3 + TypeScript strict + Vite + Pinia + Vue Router。
- UI 组件库：Naive UI（统一使用，不混用 Element Plus）。
- 图表：ECharts，按需引入。
- 数据库：SQLite，由 Rust 后端通过 rusqlite 访问；前端不直接拼接 SQL。
- 不使用 Electron、MySQL/PostgreSQL/MongoDB、云数据库、在线登录。
- 金额一律使用 `i64` 分；禁止浮点存储或计算。
- 所有余额、充值、消费、退款、调账写操作必须在 SQLite 事务中完成。
- SQLite 连接启用 `foreign_keys=ON`、`journal_mode=WAL`、`synchronous=FULL`、`busy_timeout=5000`。
- 客户、流水、审计日志不物理删除；需要停用时使用状态字段或反向流水。
- 前端通过 lint、typecheck、build；Rust 通过 `cargo check`、`cargo clippy -- -D warnings`、`cargo test`。
- 应用离线可用，不发起任何业务网络请求；不引入远程字体、CDN 资源。

## 3. 关键决策与取舍

| 决策 | 备选 | 选择 | 理由 |
|---|---|---|---|
| UI 组件库 | Naive UI / Element Plus | Naive UI | Vue 3/TS 原生、中文文档完善、主题现代、按需引入；团队只需维护一种组件风格 |
| 数据访问 | rusqlite（bundled） / tauri-plugin-sql | rusqlite | 需要显式事务、SQLite 在线备份 API、迁移校验和、可独立测试的服务层；插件封装无法覆盖全部需求 |
| 权限校验位置 | 前端隐藏按钮 / 后端会话校验 | 后端会话校验 | 前端隐藏只是体验；所有写命令必须在 Rust 侧按角色拒绝，操作人来自会话而非前端参数 |
| 消费项目 | 价目表+明细 / 快捷金额 / 仅手动 | 价目表 + 消费明细 | 用户确认；更贴近实际收银，可统计项目销量，同时保留手动金额入口 |
| 支付方式 | 单选 / 组合支付 | 单选一种 | 用户确认；表结构和报表最简单，覆盖单店绝大多数场景 |
| 退款与透支 | 管理员退款+密码授权透支等四种组合 | 仅管理员退款；透支需管理员密码当场授权 | 用户确认；兼顾安全与收银效率 |
| 历史数据迁移 | 无 / MVP 后 / MVP 内 | 无，手工录入 | 用户确认；MVP 不做导入，先保证核心账务稳定 |
| 首次管理员 | 首次启动引导创建 / 内置默认账号 | 首次启动引导创建 | 不引入默认口令；初始化时顺便设置店名 |
| 备份方式 | 手动+提醒 / 自动定时 | 手动一键 + 超过 7 天提醒 | MVP 范围可控；自动备份作为后续增强 |
| 全量流水/报表权限 | 店员可见 / 仅管理员 | 仅管理员 | 与“管理员查看全部报表”一致；店员在收银台只看当前客户最近流水 |
| 充值退款 | 支持充值本金退款 / 仅管理员调账 | 仅管理员调账 | 草案中的退款只关联消费流水；充值错误通过有符号调账更正，避免赠送金额处理歧义 |

## 4. 总体架构

### 4.1 分层

```text
Vue 页面/组件
  └─ Pinia store（会话、界面状态）
       └─ src/api/*.ts（invoke 封装、类型、错误映射）
            └─ Tauri command（参数校验、权限入口、统一响应）
                 └─ service（业务规则、事务、审计）
                      └─ db / rusqlite（SQL、约束、迁移）
```

- `commands` 保持很薄：解析参数、取当前会话、调用 service、包装 `ApiResponse`。
- `services` 不依赖 Tauri 类型，接收 `&mut Connection` 和 `&Session`，便于用内存/临时 SQLite 做集成测试。
- 一个 `AppState` 持有单个 `Mutex<Connection>` 和当前登录会话；单机单窗口场景下避免多连接写冲突。
- 单实例插件保证同一时间只有一个应用进程操作数据库。

### 4.2 目录结构

```text
src/
  api/            # invokeCommand、各模块 API
  assets/
  components/
    common/       # MoneyText、ConfirmDialog、SearchInput、DataTable 封装
    layout/       # AppLayout、Sidebar、TopBar
    cashier/      # CustomerSummary、RechargeDialog、ConsumeDialog、RefundDialog
  composables/    # usePermission、usePagination、useHotkeys
  router/
  stores/         # auth、app、cashier
  types/          # DTO、枚举、ApiResponse、ApiError
  utils/          # money、date、csv、validators
  views/
    setup/ login/ cashier/ customers/ transactions/ reports/ staff/ audit/ settings/
  App.vue
  main.ts
src-tauri/
  src/
    commands/     # auth、customer、card、transaction、service_item、report、staff、backup、settings
    db/           # connection.rs、migrations.rs
    migrations/   # 0001_bootstrap.sql、0002_core_schema.sql、0003_service_catalog.sql
    models/       # 实体、DTO、错误码
    services/     # 业务与事务
    errors.rs
    state.rs
    lib.rs
    main.rs
  tests/          # 账务集成测试
  capabilities/
  Cargo.toml
  tauri.conf.json
docs/
  superpowers/specs/2026-12-12-salon-management-design.md
  phase-1.md（阶段 1 完成后）
README.md
```

### 4.3 统一响应

```text
ApiResponse<T> = {
  success: boolean,
  data: T | null,
  error: ApiError | null
}
ApiError = {
  code: string,       // 机器可读，如 INSUFFICIENT_BALANCE
  message: string,    // 中文，说明原因和下一步
  details?: unknown   // 字段级错误等，可为空
}
```

- 所有 command 都返回统一结构，不把裸 SQL 错误暴露给前端。
- 前端 `invokeCommand<T>` 拆包；失败时抛 `ApiError`，页面统一显示 `message`，特殊 `code` 触发管理员授权弹窗或字段高亮。
- 错误码至少包括：`VALIDATION`、`UNAUTHORIZED`、`FORBIDDEN`、`NOT_FOUND`、`CONFLICT`、`DUPLICATE_PHONE`、`INSUFFICIENT_BALANCE`、`REFUND_EXCEEDED`、`CARD_INACTIVE`、`DB_ERROR`、`INTERNAL`。
- 错误文案示例：“会员卡余额不足：当前余额 ¥30.00，本次消费 ¥50.00，还差 ¥20.00。请先充值，或请管理员输入密码授权透支。”

### 4.4 会话与认证

- `AppState` 保存 `Option<Session>`；`Session` 包含 `staff_id`、姓名、角色、登录时间。
- 登录命令校验用户名和 Argon2id 密码后建立会话；前端不持有可伪造的 token。
- 每个需要写操作或敏感读的命令都从会话取 `staff_id`，并重新读取该员工的 `status`/`role`，防止员工被停用或降权后继续操作。
- 前端路由守卫/菜单隐藏只做体验；后端拒绝是最终边界。
- 关闭应用即会话失效；MVP 不做自动锁屏/会话超时。
- 首次启动且 `staff` 表为空时进入 `/setup`，创建管理员和店名；已有员工时 `/setup` 重定向到登录。
- 密码修改：员工可改自己的密码（验证旧密码）；管理员可重置他人密码。MVP 不做首次登录强制改密。
- 最后一个管理员忘记密码：不提供在线找回；使用随安装包提供的本地 CLI 重置工具（见 8.4），必须关闭应用并写审计。
- 登录失败写审计日志（`operator_id` 为空，detail 记录尝试的用户名，不记录密码），并做短暂延迟；不做账号锁定。

### 4.5 时间与金额约定

- 时间在数据库中统一存 UTC ISO-8601 文本（毫秒精度），例如 `2026-12-12T09:00:00.000Z`。
- 报表的“今日/本月/近 7 天”按运行电脑的本地时区计算日界，后端把本地起止时间转换成 UTC 后查询。
- 金额在数据库和后端全部为 `i64` 分；前端输入用字符串解析为分，禁止 `parseFloat` 后直接乘 100。
- 展示格式 `¥1,234.56`；输入允许 `1234.56`，也接受带千分位逗号；单笔金额上限暂定 ¥1,000,000（100,000,000 分）。
- 金额输入组件不使用浮点 `InputNumber` 作为最终数据源；以字符串输入 + `parseMoneyToCents` 校验为准。

## 5. 数据库设计

### 5.1 连接与 PRAGMA

- 数据库路径：`app_data_dir()/salon.db`，Windows 下为 `%APPDATA%\<应用标识>\salon.db`；应用标识暂定 `com.salon.manager`，打包前可改。
- 启动时创建目录并打开数据库；每个连接执行：

```text
PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;
PRAGMA synchronous = FULL;
PRAGMA busy_timeout = 5000;
```

- 日志文件放在 `app_data_dir()/logs/`，不记录密码、完整手机号等敏感信息。
- 单实例运行；若第二个进程启动，聚焦已有窗口并退出。

### 5.2 迁移机制

- 代码启动时创建 `schema_migrations(version INTEGER PRIMARY KEY, name TEXT NOT NULL, checksum TEXT NOT NULL, applied_at TEXT NOT NULL)`。
- 迁移文件位于 `src-tauri/src/migrations/`，命名 `NNNN_name.sql`，通过 `include_str!` 编译进二进制。
- 按版本升序执行；每个迁移在单独事务内执行；成功后写入版本、名称和 SHA-256 校验和。
- 启动时校验已应用迁移的 checksum；不一致立即中止并提示数据库路径和恢复建议。
- 迁移失败时回滚当前迁移、停止应用启动，并给出中文错误和“先备份数据库”的下一步提示。
- 已应用的迁移文件永不修改，只追加新文件。

迁移顺序：

1. `0001_bootstrap.sql`：`settings`。阶段 1 用它验证迁移机制，不建业务表。
2. `0002_core_schema.sql`：按外键顺序创建 `staff` → `customers` → `cards` → `transactions` → `audit_logs`，再建索引。管理员不写在迁移里。
3. `0003_service_catalog.sql`：创建 `service_items`、`transaction_items`。
4. 后续结构变更只追加 `0004_...` 等新文件。

### 5.3 表结构

#### staff

| 字段 | 类型/约束 |
|---|---|
| id | INTEGER PRIMARY KEY AUTOINCREMENT |
| name | TEXT NOT NULL |
| phone | TEXT，可空 |
| username | TEXT NOT NULL UNIQUE |
| password_hash | TEXT NOT NULL，Argon2id PHC 字符串 |
| role | TEXT NOT NULL CHECK (role IN ('admin','staff')) |
| status | TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','disabled')) |
| created_at / updated_at | TEXT NOT NULL，UTC ISO-8601 |

#### customers

| 字段 | 类型/约束 |
|---|---|
| id | INTEGER PRIMARY KEY AUTOINCREMENT |
| name | TEXT NOT NULL |
| phone | TEXT NOT NULL UNIQUE |
| gender | TEXT，可空，CHECK IN ('male','female','other') |
| note | TEXT，可空 |
| status | TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','disabled')) |
| created_at / updated_at | TEXT NOT NULL |

#### cards

| 字段 | 类型/约束 |
|---|---|
| id | INTEGER PRIMARY KEY AUTOINCREMENT |
| customer_id | INTEGER NOT NULL REFERENCES customers(id) |
| card_no | TEXT NOT NULL UNIQUE |
| balance_cents | INTEGER NOT NULL DEFAULT 0 |
| total_recharge_cents | INTEGER NOT NULL DEFAULT 0 CHECK (total_recharge_cents >= 0) |
| total_consume_cents | INTEGER NOT NULL DEFAULT 0 CHECK (total_consume_cents >= 0) |
| last_consume_at | TEXT，可空 |
| status | TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','frozen','closed')) |
| created_at / updated_at | TEXT NOT NULL |

- MVP 每个客户恰好一张卡：`customer_id` 唯一索引。`status` 字段保留 `active/frozen/closed`，但 MVP 不提供冻结、关闭或补开卡的操作；所有客户创建时自动开卡。
- `balance_cents` 不设非负 CHECK，因为管理员授权透支后余额可以为负；非负校验在服务层按授权情况执行。
- 卡号自动生成，格式 `C` + 6 位零填充的卡 id（先插入临时唯一卡号，拿到 id 后在同一事务内更新）；用户无需手工输入。
- `total_recharge_cents` 仅累计实收充值（账面毛额），不含赠送、不冲减调账；赠送和调账净额从流水统计并在客户详情/报表中单独展示。
- `total_consume_cents` 为消费净额（消费金额 - 退款金额）；退款时同事务减少，调账不改变该字段。

#### transactions

| 字段 | 类型/约束 |
|---|---|
| id | INTEGER PRIMARY KEY AUTOINCREMENT |
| card_id | INTEGER NOT NULL REFERENCES cards(id) |
| customer_id | INTEGER NOT NULL REFERENCES customers(id) |
| type | TEXT NOT NULL CHECK (type IN ('recharge','consume','refund','adjust')) |
| amount_cents | INTEGER NOT NULL CHECK (amount_cents > 0) |
| gift_cents | INTEGER NOT NULL DEFAULT 0 CHECK (gift_cents >= 0) |
| balance_delta_cents | INTEGER NOT NULL，实际余额变动 |
| balance_after_cents | INTEGER NOT NULL，操作后余额快照 |
| pay_method | TEXT，可空，CHECK IN ('cash','wechat','alipay','bank_card','other') |
| operator_id | INTEGER NOT NULL REFERENCES staff(id) |
| related_transaction_id | INTEGER REFERENCES transactions(id) |
| status | TEXT NOT NULL DEFAULT 'completed' CHECK (status IN ('completed','voided')) |
| note | TEXT，可空 |
| idempotency_key | TEXT UNIQUE，可空；金额操作必填 |
| created_at | TEXT NOT NULL |

类型与金额的 CHECK 约束：

- `recharge`：`amount_cents > 0`；`balance_delta_cents = amount_cents + gift_cents`；`pay_method IS NOT NULL`；`related_transaction_id IS NULL`。
- `consume`：`amount_cents > 0`；`gift_cents = 0`；`balance_delta_cents = -amount_cents`；`pay_method IS NULL`；`related_transaction_id IS NULL`。
- `refund`：`amount_cents > 0`；`gift_cents = 0`；`balance_delta_cents = amount_cents`；`pay_method IS NULL`；`related_transaction_id IS NOT NULL`。
- `adjust`：`amount_cents > 0`；`gift_cents = 0`；`balance_delta_cents <> 0`；`ABS(balance_delta_cents) = amount_cents`；`pay_method IS NULL`；`related_transaction_id` 可选，用于关联被更正的原流水。
- `status='voided'` 在 MVP 中不使用；作废一律通过反向流水完成。所有余额/报表查询只统计 `completed`。

索引：

- `transactions(card_id, created_at)`、`transactions(customer_id, created_at)`
- `transactions(type, created_at)`、`transactions(operator_id, created_at)`
- `transactions(related_transaction_id)`
- `transactions(idempotency_key)`（UNIQUE 已建）

#### service_items

| 字段 | 类型/约束 |
|---|---|
| id | INTEGER PRIMARY KEY AUTOINCREMENT |
| name | TEXT NOT NULL |
| price_cents | INTEGER NOT NULL CHECK (price_cents >= 0) |
| sort_order | INTEGER NOT NULL DEFAULT 0 |
| status | TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','inactive')) |
| created_at / updated_at | TEXT NOT NULL |

- 管理员维护；不物理删除，停用用 `inactive`。
- 系统不预置价格，避免猜错；首次初始化后提示管理员在“设置 → 服务项目”维护。价目表为空时仍可手动输入金额。

#### transaction_items

| 字段 | 类型/约束 |
|---|---|
| id | INTEGER PRIMARY KEY AUTOINCREMENT |
| transaction_id | INTEGER NOT NULL REFERENCES transactions(id) |
| service_item_id | INTEGER REFERENCES service_items(id)，可空 |
| item_name | TEXT NOT NULL，下单时的名称快照 |
| unit_price_cents | INTEGER NOT NULL CHECK (unit_price_cents >= 0) |
| quantity | INTEGER NOT NULL DEFAULT 1 CHECK (quantity > 0) |
| amount_cents | INTEGER NOT NULL CHECK (amount_cents >= 0) |

- 只用于 `consume` 类型；服务层保证 `amount_cents = unit_price_cents * quantity` 且明细合计等于消费金额。
- 价目表改价/停用不影响历史明细。
- 退款按金额退，不按项目退；MVP 不记录每个项目的退款分摊。

#### audit_logs

| 字段 | 类型/约束 |
|---|---|
| id | INTEGER PRIMARY KEY AUTOINCREMENT |
| operator_id | INTEGER REFERENCES staff(id)，可空（登录失败时为空） |
| action | TEXT NOT NULL |
| target_type | TEXT，可空 |
| target_id | INTEGER，可空 |
| detail_json | TEXT，可空 |
| result | TEXT NOT NULL CHECK (result IN ('success','failure')) |
| created_at | TEXT NOT NULL |

索引：`(created_at)`、`(operator_id, created_at)`、`(target_type, target_id)`。

#### settings

| 字段 | 类型/约束 |
|---|---|
| key | TEXT PRIMARY KEY |
| value | TEXT NOT NULL |
| updated_at | TEXT NOT NULL |

至少使用：`shop_name`、`last_backup_at`、`last_backup_path`、`backup_reminder_days`（默认 7）。

### 5.4 余额与流水不变量

核心不变量：

```text
cards.balance_cents
  = SUM(transactions.balance_delta_cents)
    WHERE transactions.card_id = cards.id
      AND transactions.status = 'completed'
```

所有写操作必须在一个 `BEGIN IMMEDIATE` 事务内完成以下步骤：

1. 读取并校验卡、客户、员工状态。
2. 计算余额变动和操作后余额。
3. 插入流水（和消费明细）。
4. 更新卡的余额、累计字段、最后消费时间。
5. 写审计日志。
6. 提交。

任何一步失败全部回滚。成功操作的审计日志与业务写入在同一事务内；余额不足、退款超额、授权失败、权限拒绝等关键失败，在业务事务回滚后用独立事务写一条 `result='failure'` 审计，失败审计写入再失败时只写日志、不掩盖原错误。普通表单校验错误（如姓名为空）不写审计。

提供管理员可见的“数据校验”命令，对全库执行上述求和并列出不一致的卡；应用启动和恢复备份后自动执行。若发现不一致，进入“数据安全模式”：允许查看、备份和再次恢复，但暂停所有充值/消费/退款/调账写操作，直到管理员恢复一份通过校验的备份或由维护人员处理。该状态和原因写审计并在界面显著提示。

### 5.5 业务规则

- 新增客户：姓名必填；手机号必填且唯一（11 位中国大陆手机号）；手机号重复时返回 `DUPLICATE_PHONE`，提示已有客户姓名。新增客户在同一事务内自动开一张卡；MVP 每个客户只有这一张卡。
- 停用/启用客户：仅管理员。停用后禁止该客户的所有新金额操作（充值/消费/退款/调账），历史数据可查；管理员可随时重新启用。若客户仍有余额或欠款，停用前给出明确提示，但允许停用——余额不会丢失，重新启用后可继续处理。
- 充值：实收 `amount_cents > 0`；赠送 `gift_cents >= 0`；支付方式必填；余额增加 `amount + gift`；`total_recharge_cents += amount`；写审计。
- 消费：金额来自价目表明细合计或手动输入，二者不混合；余额不足时：
  - 若当前登录人是管理员，可直接确认并填写原因；
  - 若是店员，必须由管理员在弹窗中输入用户名/密码授权，后端验证其为 active 管理员，并记录授权人和原因；
  - 授权后余额可为负；审计 detail 记录 `authorized_by_id`、原因、操作前后余额。
- 退款：仅管理员；必须关联一条同卡的 `consume` 流水；退款金额 > 0；累计退款（该原流水下所有 `completed` 退款之和）不得超过原消费金额；余额增加退款金额；`total_consume_cents` 减少；原流水不变；审计记录原流水号。
- 调账：仅管理员；有符号余额变动，`amount_cents` 存绝对值，`balance_delta_cents` 可正可负；原因必填；可选的 `related_transaction_id` 关联被更正的原流水，便于追溯；不改变累计充值/消费口径；写审计。报表单独列出“调账净额”，不混入充值或消费。
- 不允许对 `refund` 再退款；不允许编辑/删除任何流水；不允许物理删除客户、员工、服务项目、审计日志。
- 流水写失败时，余额、累计字段和审计必须一起回滚，不能出现“流水成功但余额没变”或相反。
- 金额操作必须携带前端生成的 `idempotency_key`（`crypto.randomUUID()`）；重复 key 直接返回已有流水，不重复扣款/充值。

## 6. 权限与审计

### 6.1 权限矩阵

| 能力 | 管理员 | 店员 |
|---|---|---|
| 登录、修改自己的密码 | 是 | 是 |
| 首次初始化 | 仅未初始化时 | 否 |
| 搜索客户、查看客户卡和最近 20 条流水 | 是 | 是 |
| 新增/编辑客户、自动开卡 | 是 | 是 |
| 停用/启用客户 | 是 | 否 |
| 充值、消费 | 是 | 是 |
| 余额不足授权 | 是（自己即可） | 需管理员密码 |
| 退款 | 是 | 否 |
| 调账 | 是 | 否 |
| 全量流水查询 | 是 | 否 |
| 报表/ECharts | 是 | 否 |
| 员工管理 | 是 | 否 |
| 审计日志 | 是 | 否 |
| 服务项目维护 | 是 | 否 |
| 备份/恢复 | 是 | 否 |
| CSV 导出 | 是 | 否 |
| 数据校验 | 是 | 否 |

保护规则：管理员不能停用/删除自己，不能停用最后一个 active 管理员；不能把自己降级为店员（如果自己是最后一个管理员）。

### 6.2 审计动作

至少记录：

- 登录成功/失败、登出、初始化管理员、CLI 重置管理员密码。
- 客户新增/编辑/停用、开卡。
- 充值、消费、授权透支消费、退款、调账。
- 员工新增/编辑/重置密码/停用/启用。
- 服务项目新增/编辑/停用。
- 备份、恢复、CSV 导出、数据校验。
- 恢复备份后清空当前会话并强制重新登录。

`detail_json` 记录关键参数（客户 id、卡 id、金额、操作前后余额、原流水 id、授权管理员 id、原因等），不记录密码或密码哈希。

## 7. 页面与路由

| 路由 | 页面 | 权限 | 阶段 |
|---|---|---|---|
| `/setup` | 首次初始化：店名、管理员姓名/用户名/密码 | 仅未初始化时 | 3 |
| `/login` | 登录 | 公开 | 3 |
| `/cashier` | 收银台（默认首页） | 店员/管理员 | 3 |
| `/customers` | 客户列表、搜索、新增、编辑 | 店员/管理员 | 3 |
| `/customers/:id` | 客户详情：卡、余额、累计、流水、充值/消费/退款/调账入口 | 店员/管理员；退款/调账仅管理员 | 3 |
| `/transactions` | 全量流水查询、筛选、退款、调账 | 管理员 | 4 |
| `/reports` | 今日/本月统计、趋势图、余额排行、员工操作 | 管理员 | 4 |
| `/staff` | 员工管理 | 管理员 | 4 |
| `/audit-logs` | 审计日志 | 管理员 | 4 |
| `/settings` | 店名、服务项目、备份恢复、CSV 导出、数据校验、关于 | 管理员 | 4/5 |
| `*` | 404 | — | 1 |

### 7.1 收银台

默认首页，左右分栏：

```text
┌──────────────────────────────────────────────────────────────┐
│ 收银台      今日充值 ¥1,200.00  今日消费 ¥680.00   管理员 张三 │
├──────────────────────────────┬───────────────────────────────┤
│ [ 输入手机号后四位 / 姓名 ]   │  消费          充值           │
│                              │  项目：[剪发 30] [洗剪吹 40]  │
│ 张三   138****1234           │  数量/小计 …                  │
│ 余额 ¥320.00  累计消费 ¥680  │  或 手动金额 ¥ [ 50.00 ]      │
│ 最近流水 …                   │  扣后余额 ¥270.00             │
│                              │  [        确认消费        ]   │
└──────────────────────────────┴───────────────────────────────┘
```

- 搜索框自动聚焦；输入手机号后四位或姓名，防抖查询；结果最多 20 条；回车选中第一条。
- 选中客户后显示余额、累计充值/消费、最近 10 条流水。
- 消费有两种互斥模式：
  - 价目表模式：点选服务项目、调整数量，金额自动合计；只能从 active 项目选择。
  - 手动模式：直接输入金额，不生成消费明细。
- 充值：输入实收、赠送、支付方式；弹窗明确显示“到账 = 实收 + 赠送”。
- 确认弹窗再次展示客户、金额、操作后余额；充值/消费/退款/调账必须二次确认。
- 余额不足时消费按钮旁显示差额；店员点击后弹出管理员授权对话框（管理员用户名/密码/原因），验证通过才允许提交。
- 成功后 Toast 显示“消费成功，余额 ¥X”；按钮操作期间禁用，防止重复点击。
- 快捷键：F2 聚焦搜索、F4 打开充值、F6 切到消费、Esc 关闭弹窗、Enter 确认（弹窗内）；不与输入框回车冲突。
- 不做花哨动画；字号和按钮明显大于普通管理页。

### 7.2 客户与卡

- 列表支持按手机号/姓名搜索、分页、查看状态。
- 新增客户：姓名、手机号、性别（可选）、备注；保存后自动开卡并显示卡号；MVP 每客户一张卡。
- 客户详情：卡号、状态、余额、累计充值（账面毛额）、累计消费（净额）、调账净额、最后消费时间、流水列表；操作按钮按权限显示。
- 店员在客户详情最多查看最近 20 条流水，不可翻页；管理员可分页查看该客户全部历史。全量跨客户流水查询仍仅管理员。
- 停用/启用客户仅管理员；停用后不能充值/消费/退款/调账，但历史数据可查；停用有余额/欠款的客户会提示余额，重新启用后即可继续处理。
- 手机号唯一；重复时提示已有客户姓名，并提供“直接打开该客户”。

### 7.3 流水、报表、员工、审计

- 流水列表：按类型、日期范围、客户、操作员筛选；分页；显示金额、赠送、余额变动、支付方式、操作员、关联流水、备注；管理员可发起退款/调账。
- 报表：今日/本月/自定义日期范围的充值实收、赠送、消费、退款、调账净额、新增客户数；近 7/30 天趋势；余额排行；员工操作统计；项目销量（按日期范围统计项目名称、数量、金额）。ECharts 折线/柱状图，按需引入。
- 报表口径：充值金额为账面实收毛额，不含赠送、不冲减调账；消费为消费总额；退款单独列出；调账以“调账净额”单独列出；净消费 = 消费 - 退款；余额净变动 = 充值实收 + 赠送 + 调账净额 - 消费 + 退款。充值不是收入，报表同时展示“充值实收”和“消费”，避免误导。
- 项目销量按消费明细毛额统计；退款不按项目分摊，页面注明该口径。项目销量是明细表的汇总，不替代财务流水。
- 员工管理：新增、编辑姓名/手机号/角色、重置密码、停用/启用；不能删除；保护最后一个管理员。
- 审计日志：按时间、操作人、动作、结果筛选；只读。

### 7.4 设置与服务项目

- 店名、备份提醒天数。
- 服务项目：新增、改名、改价、排序、停用；不删除。改价不影响历史明细。
- 备份/恢复、CSV 导出、数据校验、关于（版本、数据库路径、迁移版本、最近备份）。

## 8. 备份、恢复与导出

### 8.1 备份

- 管理员在设置页点击“一键备份”，通过系统目录选择框选择目标目录。
- 使用 rusqlite 的 SQLite backup API 生成一致性快照，不直接复制正在写入的 `.db` 文件，避免漏掉 WAL 中的数据。
- 文件名：`salon-backup-YYYYMMDD-HHmmss.db`。
- 备份完成后对备份文件执行 `PRAGMA integrity_check`，通过后更新 `settings.last_backup_at` / `last_backup_path`，写审计。
- 启动后若从未备份或距上次备份超过 `backup_reminder_days`（默认 7）天，在主界面显示温和的横幅提醒，可点“立即备份”或“稍后”。
- MVP 不做自动定时备份；备份文件不加密，README 提醒妥善保管（包含客户手机号等信息）。

### 8.2 恢复

- 仅管理员；需要再次确认管理员密码和“恢复将覆盖当前数据”的明确提示。
- 恢复前自动把当前库备份到应用数据目录或用户选择目录，文件名带时间戳。
- 恢复流程：关闭当前数据库连接 → 替换数据库文件 → 删除旧的 `-wal`/`-shm` → 重新打开 → `integrity_check` + `foreign_key_check` → 按版本执行必要迁移 → 自动执行全库余额/流水对账 → 清空当前会话，强制重新登录。
- 恢复后对账不一致时进入第 5.4 节的“数据安全模式”：保留数据供查看和再次恢复，但暂停所有金额写操作，界面显著提示并写审计。
- 如果备份文件的 schema 版本高于当前应用，拒绝恢复并提示先升级应用；低于当前版本则正向迁移。
- 恢复失败时保留原库和恢复前自动备份，提示路径和下一步操作，不进入半恢复状态。
- 恢复后建议重启应用；后端至少清空会话并重新加载数据。

### 8.3 CSV 导出

- 仅管理员；客户列表和流水列表分别导出，导出当前筛选结果。
- 后端写文件，UTF-8 with BOM，保证 Excel 打开中文不乱码；字段中的逗号、引号、换行按 CSV 规则转义。
- 文件名带模块和时间戳；导出完成写审计；不导出密码哈希。

### 8.4 最后一个管理员密码恢复

- 提供一个独立的本地控制台工具 `salon-reset-admin.exe`，与主程序同一 Rust workspace，随安装包放在应用目录；不能在应用运行时执行。
- 默认连接 `%APPDATA%\<应用标识>\salon.db`，也支持 `--db-path` 参数用于测试/维护。
- 流程：尝试 `BEGIN EXCLUSIVE`（应用运行中会失败并提示先关闭应用）→ 列出 active 管理员供选择（只有一名时确认）→ 输入新密码两次（至少 6 位）→ Argon2id 更新 → 写审计 `admin_password_reset_cli` → 提交。
- 如果库中没有任何 active 管理员，允许创建一个新的 active 管理员（用户名 + 密码），同样写审计。
- 工具只重置密码，不读取或显示原密码，不修改其他数据；只重置指定/唯一的管理员。
- 安全边界：SQLite 文件未加密，能访问文件的本地用户本来就能读取/修改数据；该工具不额外扩大权限，只提供受控、可审计的恢复路径。README 提醒保护 Windows 账户和备份文件。
- 阶段 2 实现可测试的重置 service；阶段 5 构建/打包 CLI 并补 README。

## 9. UI/UX 与错误处理

- 全中文，Naive UI 中文 locale；系统字体栈（Microsoft YaHei UI 等），不加载远程字体。
- 布局：左侧导航（收银台、客户、流水、报表、员工、审计、设置），顶栏显示店名、当前用户/角色、修改密码、退出。
- 默认进入收银台；管理页保持留白、清晰层级；避免花哨动画。
- 适配 1366×768；最小窗口 1280×720；收银台按钮适合鼠标点击，字号偏大。
- 表格支持搜索、分页、时间筛选；空状态说明下一步操作。
- 所有金额展示统一从分格式化；负数余额用红色并标注“透支”。
- 关键操作二次确认；确认框展示客户、金额、操作后余额；危险操作按钮使用警示色。
- 错误提示必须包含原因和下一步，例如：
  - “该手机号已登记给客户「张三」，请直接搜索该客户，或核对手机号。”
  - “退款金额超过可退金额：原消费 ¥50.00，已退 ¥20.00，最多还能退 ¥30.00。”
  - “管理员密码不正确，未执行消费。请重新输入，或先为会员充值。”
- 技术错误只写日志；界面不显示 SQL 语句、栈信息或错误码裸值。

## 10. 测试与验收

### 10.1 自动化测试

Rust 集成测试（临时/内存 SQLite + 真实迁移 + service 层）：

- 正常充值、赠送充值：余额与两个累计字段正确。
- 余额充足消费、余额不足拒绝、管理员授权透支成功、店员密码不能授权。
- 退款成功、部分退款、超过可退金额拒绝、对退款再退款拒绝、店员退款拒绝。
- 重复手机号拒绝；新增客户自动开卡；一客户最多一张未关闭卡。
- 重复 `idempotency_key` 不重复扣款/充值。
- 调账正负方向、原因必填、可选关联原流水、店员拒绝；调账不改变累计充值/消费。
- 余额对账：一串操作后 `balance = SUM(delta)`；对账失败进入数据安全模式并拒绝金额写操作。
- 角色限制：店员不能退款/调账/看报表/管员工；最后一个管理员不能停用/降级；停用客户可重新启用。
- 关键成功/失败场景有审计记录；失败业务不留下部分余额变更。
- 报表按本地日期边界统计正确（测试中插入指定时间戳的数据）。
- 管理员密码重置服务：只有 active 管理员可被重置；无管理员时可创建；重置后旧密码失效、新密码可登录；写审计。

前端测试（Vitest）：金额字符串解析/格式化、权限判断、路由守卫关键逻辑。

### 10.2 验收对应

| 验收标准 | 设计中的保证 |
|---|---|
| 全新 Windows 无需数据库即可运行 | SQLite bundled 进 Rust 二进制；NSIS 安装包；DB 在 AppData |
| 客户/开卡/充值（含赠送）/消费/退款余额与流水一致 | 服务层单事务 + balance_delta + 数据库 CHECK + 对账命令 + 集成测试 |
| 余额不足无法消费 | 服务层校验；管理员密码授权例外并审计 |
| 退款不超过可退金额 | 事务内累计已退金额校验 |
| 店员无法执行管理员操作 | 后端会话/角色校验 + 前端隐藏 |
| 关键操作有审计 | 同事务写 audit_logs |
| 备份可在另一台电脑恢复 | SQLite backup API + 恢复前自动备份 + integrity_check + 迁移 |
| 前端 build / Rust 编译 / 核心测试通过 | 阶段验收命令 + CI 式本地检查 |
| 断网核心功能可用 | 无业务网络请求；本地资源；本地 SQLite |

## 11. 阶段计划

1. **阶段 1：脚手架与架构**
   - 安装/验证 Rust + MSVC；初始化 Tauri v2 + Vue 3 + TS；Naive UI、Router、Pinia、ECharts；目录结构；统一响应；DB 连接与迁移机制；`0001_bootstrap` 的 `settings`；`health_check`；页面占位；README/设计文档；跑通 dev/build/clippy/lint。
   - 不建业务表、不写账务逻辑。
2. **阶段 2：数据库与核心服务**
   - `0002_core_schema`、`0003_service_catalog`；登录/密码/会话；客户/开卡；充值/消费/退款/调账；审计；对账；管理员密码重置 service；集成测试。后端可验证，UI 暂不完整。
3. **阶段 3：基础 UI**
   - 首次初始化、登录、主布局、客户管理、收银台；搜索、价目表/手动金额、充值/消费、确认弹窗、管理员授权透支、错误提示。
4. **阶段 4：流水、报表、员工权限**
   - 全量流水、退款/调账入口、报表/ECharts（含项目销量表）、员工管理、审计日志、服务项目维护、角色限制。
5. **阶段 5：备份恢复、导出、打包**
   - 一键备份/恢复、备份提醒、CSV 导出、数据校验、管理员重置 CLI 构建与打包、NSIS 打包、README 完善。
6. **阶段 6：验收与优化**
   - 按验收标准逐项检查，修复问题，优化收银台键盘/大字号体验。

每阶段结束暂停，给出实现内容、运行方式、验证步骤、已知限制，等待确认后继续。

## 12. 已知限制

- 不做小票打印、会员等级、折扣、套餐、预约、库存、多店、云备份。
- 退款只针对消费流水，退到余额；不支持充值本金现金退款；充值错误用管理员调账更正。
- 不支持组合支付，一笔充值只记录一种支付方式。
- 不导入历史客户/余额数据，首次使用手工录入。
- 不做自动定时备份；备份文件不加密。
- 单店、单窗口、单机；不做多用户并发。
- 不做自动锁屏、会话超时、首次登录强制改密。
- 管理员密码恢复依赖本地 CLI 工具；能访问电脑/数据库文件的人可以重置，系统不提供在线找回或加密存储。
- 退款按金额，不按消费项目分摊；项目销量按毛额统计。
- 报表按运行电脑本地时区统计；修改系统时区可能影响历史日界展示。
- WebView2 安装方式在阶段 5 根据目标电脑验证后确定（优先保证离线可用）。

## 13. 已确认决策记录

- 消费项目：价目表 + 消费明细，同时保留手动金额入口。
- 退款：仅管理员；余额不足消费可由管理员密码当场授权，店员继续完成收银。
- 支付：单选一种方式。
- 历史数据：无，手工录入。
- UI 库：Naive UI。
- 首次启动：引导创建管理员，不设默认密码。
- 备份：手动一键 + 超过 7 天提醒。
- 全量流水/报表/审计/员工/备份/导出：仅管理员。
- MVP 每个客户一张卡，不做冻结/关闭/补开；客户可由管理员停用和重新启用。
- 调账单独列示，不改变累计充值/消费口径；可选关联原流水。
- 店员在客户详情最多看最近 20 条流水；全量跨客户流水仅管理员。
- 项目销量作为阶段 4 的简单汇总表；退款不按项目分摊。
- 启动和恢复备份后自动对账；不一致进入数据安全模式并暂停金额写操作。
- 最后一个管理员忘记密码：提供本地 CLI 重置工具（关闭应用、独占锁、写审计），不做在线找回。
