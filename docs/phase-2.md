# 阶段 2 交付说明：数据库与核心业务服务

- 状态：已完成，等待确认后进入阶段 3
- 目标：在阶段 1 的可运行外壳上，建立完整业务表、登录/会话、客户/会员卡、服务项目、充值/消费/退款/调账、审计与对账，并通过 Rust 集成测试验证金额与权限规则
- 范围说明：本阶段只完成后端与命令层，界面仍为阶段 1 的占位页；阶段 3 才把命令接入收银台、客户和流水页面

## 1. 实现内容

### 1.1 数据库迁移

- `0002_core_schema.sql`
  - `staff`：员工/管理员，用户名唯一，密码存 Argon2id PHC 字符串。
  - `customers`：客户，手机号唯一，状态 `active/disabled`。
  - `cards`：一人一卡，`customer_id` 唯一；余额、累计充值、累计消费均为整数分；状态 `active/frozen/closed`。
  - `transactions`：充值/消费/退款/调账流水，含金额、赠送、余额变动、操作后余额、支付方式、操作员、关联流水、幂等键、状态、时间。
  - `audit_logs`：审计日志，含操作员、动作、对象、JSON 详情、成功/失败、时间。
  - 金额与类型组合由 SQL `CHECK` 约束兜底，例如充值必须等于本金+赠送、消费必须为负、退款必须关联原消费、调账变动不能为 0。
- `0003_service_catalog.sql`
  - `service_items`：服务项目名称、单价（分）、排序、启用状态。
  - `transaction_items`：消费明细，保存消费当时的项目名称与单价快照，项目后续改价不影响历史。
- 迁移仍由阶段 1 的执行器管理：逐版本事务、SHA-256 校验、幂等、拒绝比应用更新的数据库。现有阶段 1 数据库会自动从 schema 1 升级到 schema 3。

### 1.2 业务服务（`src-tauri/src/services/`）

- `auth`：首次初始化管理员、登录、修改密码、管理员重置员工密码、本地 CLI 重置管理员密码服务、查询/校验当前操作员。
- `staff`：管理员创建/编辑/停用/启用员工；保护最后一个启用中的管理员；任何接口不返回密码哈希。
- `customer`：开客户并自动开卡（同一事务）、编辑、搜索、启用/停用、读取客户与卡账户。
- `service_item`：管理员维护服务项目；员工只能读取启用项目。
- `transaction`：充值、消费、退款、调账。
- `transaction_query`：客户流水、全局流水、流水详情、按幂等键查重。
- `audit`：统一写入审计日志。
- `integrity`：对账检查与数据安全模式校验。

### 1.3 命令层与状态

- 所有业务命令为异步 Tauri 命令，统一返回 `ApiResponse<T>`。
- 命令通过 `AppHandle` 读取托管状态快照，再用 `spawn_blocking` 在后台线程操作 SQLite；避免在异步命令中跨 `.await` 持有 `State` 借用。
- `AppState` 保存：
  - `Arc<Mutex<Connection>>`：单机单连接，写操作串行；
  - `Arc<RwLock<Option<Session>>>`：当前登录会话（仅内存）；
  - `Arc<AtomicBool>`：数据完整性标志。
- 已注册命令：
  - 认证：`setup_admin`、`login`、`logout`、`get_session`、`change_password`
  - 员工：`list_staff`、`create_staff`、`update_staff`、`reset_staff_password`、`set_staff_status`
  - 客户：`create_customer`、`update_customer`、`search_customers`、`get_customer`、`set_customer_status`、`list_customer_transactions`
  - 服务项目：`list_service_items`、`create_service_item`、`update_service_item`、`set_service_item_status`
  - 交易：`recharge`、`consume`、`refund`、`adjust`、`list_transactions`、`get_transaction_detail`
  - 对账：`check_integrity`
- 启动时执行对账：`cards.balance_cents` 必须等于该卡所有已完成流水的 `balance_delta_cents` 之和。不一致时写入失败审计、记录日志、进入安全模式；应用仍可启动，但所有资金命令返回 `DATA_INTEGRITY`。按设计，安全模式下不能用调账自行修复；需恢复通过校验的备份或由维护人员处理，之后由管理员执行 `check_integrity` 重新校验。

## 2. 业务规则

### 2.1 账号与权限

- 系统无员工时允许首次初始化管理员并设置店名；已有员工后拒绝再次初始化。
- 登录失败不区分“用户不存在/密码错误/已停用”，统一提示，并写失败审计。
- 员工管理仅管理员可用；最后一个启用中的管理员不能被停用或降级。
- 退款、调账、全局流水、服务项目维护、员工管理仅管理员可用。
- 会话只保存在内存，关闭应用后需要重新登录。

### 2.2 客户与会员卡

- 手机号唯一；重复时错误信息包含已有客户姓名。
- 一个客户只有一张卡；卡号格式 `C` + 6 位客户/卡序号，例如 `C000001`。
- 停用客户不删除任何数据，仍可被搜索到；停用客户/冻结卡不能发生资金操作。

### 2.3 金额与流水

- 所有金额使用整数分，禁止浮点。
- 单笔金额上限 `¥1,000,000.00`（`100_000_000` 分）。
- 充值：本金 > 0、赠送 ≥ 0、支付方式必填；余额增加“本金+赠送”，累计充值只增加本金。
- 消费：二选一——服务项目明细或手工金额；项目价格在下单时快照；余额减少消费金额，累计消费增加，记录最近消费时间。
- 退款：仅管理员；只能退已完成消费，累计退款不能超过原消费金额；原消费记录不变，退款单独成一条关联流水；累计消费相应减少。
- 调账：仅管理员；变动不为 0、必须填写原因；只改余额，不改累计充值/消费；可关联同一客户的流水。
- 余额不足时默认拒绝。允许负余额的唯一路径：
  - 管理员本人操作并填写原因；或
  - 员工操作，同时输入一名启用状态管理员的用户名和密码，并填写原因。
- 所有资金写入使用 `BEGIN IMMEDIATE` 事务：幂等键预检、插入流水/明细、更新卡、写成功审计、提交。相同幂等键返回已有流水，不重复加减余额。
- 余额不足、退款超额、服务层判定越权、卡不可用、数据完整性等关键失败在回滚后单独写失败审计；普通参数校验不写失败审计。会话已失效等命令层拒绝会在进入业务服务前返回，当前不写失败审计。
- 审计详情不记录密码。

### 2.4 对账

- 对账 SQL 只比较已完成流水；卡余额与流水累计不一致即失败。
- 对账失败不会自动改余额，也不允许在安全模式下用调账修复（调账同样被阻断）。按设计 §5.4，需恢复通过校验的备份，或由维护人员检查处理；修复后执行 `check_integrity` 重新校验。阶段 2 尚未实现备份/恢复，因此应用内没有修复入口。

## 3. 如何运行测试

前端（本阶段未改 UI，仍应通过）：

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

当前预期：`cargo test` 共 **65** 个测试通过。

| 测试文件 | 数量 | 覆盖重点 |
|---|---:|---|
| 库内单元测试 | 13 | 错误码/文案、日志脱敏、金额格式化、枚举序列化 |
| `migrations.rs` | 10 | 迁移执行、幂等、校验和、回滚、顺序校验、schema 1→3 |
| `health.rs` | 1 | 健康检查字段与 schema 版本 |
| `auth.rs` | 9 | 初始化、登录失败、改密、重置、会话、权限 |
| `staff.rs` | 4 | 员工 CRUD、最后管理员保护、哈希不外泄 |
| `customers.rs` | 7 | 开卡、重复手机号、搜索、停用、审计 |
| `service_items.rs` | 3 | 项目维护、员工只读启用项、审计 |
| `transactions.rs` | 17 | 充值/赠送、幂等、消费明细快照、余额不足、透支授权、退款上限、调账、查询权限、余额恒等式、无部分写入回滚 |
| `integrity.rs` | 1 | 对账不一致、`DATA_INTEGRITY`、外部修复后重新校验 |

## 4. 如何验证数据库

1. 启动一次应用（`npm run tauri:dev`），让现有数据库自动升级。
2. 关闭应用后检查数据库 `%APPDATA%\com.salon.manager\salon.db`：
   - `schema_migrations` 应包含版本 `1,2,3`；
   - 业务表应存在：`staff`、`customers`、`cards`、`transactions`、`audit_logs`、`service_items`、`transaction_items`；
   - `PRAGMA journal_mode` 应为 `wal`。
3. 也可用任意 SQLite 工具执行：

```sql
SELECT version, name FROM schema_migrations ORDER BY version;
SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name;
```

阶段 2 已实际验证：现有 schema 1 数据库升级到 schema 3，应用窗口正常打开，顶栏显示绿色“数据库已连接”，数据库 `journal_mode=wal`，业务表已创建且为空。

> 注意：用第三方 SQLite 工具查看时，`PRAGMA foreign_keys` 默认是 0，这是连接级设置；应用自身连接在打开时设置为 ON。

## 5. 关键场景如何复现

- 全部自动验证：`cd src-tauri && cargo test`。
- 单独看交易规则：`cargo test --test transactions`。
- 单独看对账：`cargo test --test integrity`。
- 单独看登录/权限：`cargo test --test auth --test staff`。
- 单独看客户开卡：`cargo test --test customers`。

测试使用临时数据库，不会读写 `%APPDATA%` 中的正式数据。

## 6. 已知限制

- 界面仍是阶段 1 占位页；登录、客户、充值、消费等命令尚未接到页面，阶段 3 完成。
- 没有报表/ECharts（阶段 4）、CSV 导出与备份/恢复（阶段 5）。
- 没有 Windows NSIS 安装包（阶段 5）。
- `reset_admin_password_cli` 服务已实现，但独立命令行入口尚未打包，计划在阶段 5 与安装包一起提供。
- 单连接 + `Mutex` 串行访问，适合单机单窗口；未来多窗口需要连接池。
- 会话只在内存；重启应用需重新登录。
- 数据安全模式只阻断后端资金命令；阶段 3/4 界面需要把 `DATA_INTEGRITY` 明确展示给用户，并说明恢复需依赖备份或维护人员。
- 不导入历史数据；不提供物理删除客户、流水、审计日志。
- 未实现自动备份，只有设计中的手动备份与 7 天提醒，待阶段 5；因此当前安全模式没有应用内恢复手段。

## 7. 下一阶段

阶段 3：基础 UI（按设计 §11）

- 登录/首次初始化页面接入真实命令。
- 客户搜索、开卡、客户详情接入。
- 收银台：选客户、选服务项目/手动金额、充值、消费。
- 余额不足与管理员授权透支交互。
- 数据安全模式错误提示。

阶段 4 再接入退款/调账入口、流水查询与详情、审计日志、报表/ECharts、员工管理与服务项目维护；阶段 5 做备份/恢复、CSV、重置 CLI 与 NSIS；阶段 6 验收。

阶段 2 完成后暂停，等待确认后再进入阶段 3。
