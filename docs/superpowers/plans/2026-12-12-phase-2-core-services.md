# 阶段 2：数据库与核心业务服务 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在阶段 1 的 Tauri/SQLite 骨架上实现完整的后端账务核心：业务表、登录与员工权限、客户/会员卡、服务项目、充值/消费/退款/调账、审计、幂等、透支授权、余额对账和数据安全模式；全部通过 Rust 集成测试验证，UI 仍留给阶段 3。

**Architecture:** 保持 `commands → services → db` 分层。服务层是同步纯 Rust，接收 `&mut Connection` 和已从数据库重新加载的 `Staff` 操作人，所有账务写操作在 `BEGIN IMMEDIATE` 事务内完成；命令层使用 `Arc<Mutex<Connection>>` + `tauri::async_runtime::spawn_blocking`，避免 Argon2/数据库工作阻塞 UI。阶段 2 不修改前端页面，只注册新命令供阶段 3 使用。

**Tech Stack:** Tauri v2、Rust、rusqlite、Argon2id、chrono、serde_json、Vitest（前端回归）。

**Spec:** `docs/superpowers/specs/2026-12-12-salon-management-design.md`

## Global Constraints

- 金额一律 `i64` 分；单笔金额上限 `100_000_000` 分（¥1,000,000）；禁止浮点。
- 时间存 UTC ISO-8601 毫秒文本；阶段 2 的列表筛选使用 ISO 字符串，报表本地日界留到阶段 4。
- 所有余额、充值、消费、退款、调账写操作必须在 `BEGIN IMMEDIATE` 事务内完成；余额、流水、审计同事务提交。
- 成功审计与业务写入同事务；余额不足、退款超额、授权失败、权限拒绝等关键失败，在业务事务回滚后用独立语句写 `result='failure'` 审计；普通表单校验不写审计。
- SQLite 连接保持 `foreign_keys=ON`、`journal_mode=WAL`、`synchronous=FULL`、`busy_timeout=5000`。
- 不允许物理删除客户、员工、服务项目、流水、审计；状态字段或反向流水代替。
- 金额操作必须带非空 `idempotency_key`（<=100 字符）；重复 key 返回已有流水，不重复记账。
- 密码使用 Argon2id + 随机盐，数据库只存 PHC 字符串；任何响应、日志、审计 detail 都不包含密码或哈希。
- 操作人一律来自后端会话，并从数据库重新读取员工状态/角色；不接受前端传入的 `operator_id`。
- 本轮仍未获 git 提交授权：不执行 `git add/commit/push`；任务结束用 `git status --short` 和测试输出记录检查点。
- 阶段 2 不改前端页面；前端 typecheck/lint/build/test 作为回归必须保持通过。

## Review Focus

1. 余额不变量在失败、重复提交和部分写入场景下是否始终成立：任何错误不能留下“流水成功但余额没变”或相反。
2. 退款累计上限与原流水不可变：部分退款、对退款再退款、并发/重复退款、员工退款，都必须拒绝且不留部分余额变化。
3. 透支授权边界：店员不能自授权；错误/停用的管理员密码不能授权；只有管理员明确授权并记录原因时余额才可为负。
4. 后端权限：店员不能退款、调账、查看全量流水、管理员工、修改服务项目；最后一个管理员不能被停用/降级；停用员工立即失效。
5. 金额/状态边界：0、负数、超上限、溢出、停用客户、不可用卡、无效支付方式、混合“项目+手动金额”都必须被拒绝并给出中文原因；这些测试与事务回滚测试在 Task 5。

---

### Task 1: 领域错误、金额/时间/校验工具与枚举

**Files:**
- Modify: `src-tauri/Cargo.toml`（add `chrono`）
- Modify: `src-tauri/src/errors.rs`
- Create: `src-tauri/src/utils/mod.rs`
- Create: `src-tauri/src/utils/money.rs`
- Create: `src-tauri/src/utils/time.rs`
- Create: `src-tauri/src/utils/validation.rs`
- Create: `src-tauri/src/models/enums.rs`
- Modify: `src-tauri/src/models/mod.rs`
- Modify: `src-tauri/src/lib.rs`（`pub mod utils;`）
- Test: unit tests inside the above files

**Interfaces:**
- `AppError` variants: `Validation(String)`, `Unauthorized(String)`, `Forbidden(String)`, `NotFound(String)`, `Conflict(String)`, `DuplicatePhone { phone: String, existing_name: String }`, `InsufficientBalance { balance_cents: i64, amount_cents: i64, shortfall_cents: i64 }`, `RefundExceeded { original_cents: i64, refunded_cents: i64, requested_cents: i64, remaining_cents: i64 }`, `CardInactive`, `DataIntegrity(String)`, plus existing `Database`, `Io`, `Migration`, `Internal`.
- `AppError::code() -> &'static str`: `VALIDATION`, `UNAUTHORIZED`, `FORBIDDEN`, `NOT_FOUND`, `CONFLICT`, `DUPLICATE_PHONE`, `INSUFFICIENT_BALANCE`, `REFUND_EXCEEDED`, `CARD_INACTIVE`, `DATA_INTEGRITY`, existing codes.
- `AppError::details() -> Option<serde_json::Value>`: structured amounts/IDs for domain errors; `None` otherwise.
- `format_cents(cents: i64) -> String`: `¥1,234.56`; negative `-¥1,234.56`.
- `MAX_TRANSACTION_CENTS: i64 = 100_000_000`.
- `now_utc_iso() -> String`: UTC RFC3339 with milliseconds and `Z`.
- Validators: `validate_name(&str)`, `validate_phone(&str)`, `validate_username(&str)`, `validate_password(&str)`, `validate_note(Option<&str>)`, `validate_reason(&str)`, `validate_amount(i64)`, `validate_idempotency_key(&str)`, `validate_shop_name(&str)`; all return `Result<(), AppError>`.
- Enums with `serde(rename_all = "snake_case")`, `as_str()`, `from_db(&str) -> Result<Self, AppError>`: `StaffRole`, `StaffStatus`, `CustomerStatus`, `CardStatus`, `Gender`, `TransactionType`, `PayMethod`, `ServiceItemStatus`, `TransactionStatus`.

- [x] **Step 1: Add chrono and write failing unit tests**

Run `cd src-tauri && cargo add chrono`.

Add tests asserting:
- `AppError::InsufficientBalance { 3000, 5000, 2000 }.code() == "INSUFFICIENT_BALANCE"`, message contains `¥30.00`, `¥50.00`, `¥20.00`; details contain `balanceCents=3000`, `amountCents=5000`, `shortfallCents=2000`.
- `AppError::DuplicatePhone` message contains the existing customer name and code `DUPLICATE_PHONE`.
- `AppError::RefundExceeded` message contains original/refunded/remaining and code `REFUND_EXCEEDED`.
- `format_cents(123456) == "¥1,234.56"`, `format_cents(-50) == "-¥0.50"`, `format_cents(0) == "¥0.00"`.
- `now_utc_iso()` ends with `Z` and parses with `chrono::DateTime::parse_from_rfc3339`.
- Validators accept `13800138000`, reject 10/12 digits/non-digit/prefix; username 3–32 `[A-Za-z0-9_]`; password 6–128; amount `1..=MAX_TRANSACTION_CENTS`; idempotency key 1–100; blank reason rejected.
- Enum `as_str`/`from_db` round-trip for every variant; invalid value returns `VALIDATION`.

- [x] **Step 2: Run the unit tests and watch them fail**

Run: `cd src-tauri && cargo test --lib errors utils models::enums`
Expected: compile failure / assertion failure because variants/helpers do not exist.

- [x] **Step 3: Implement the domain error variants, details, formatters, validators, and enums**

Use `serde_json::json!` for `details()`; use `format_cents` for messages. Keep `startup_failure_message` working and add a test that it still contains the DB path/advice. Add `pub mod utils;` in `lib.rs`.

- [x] **Step 4: Run tests and static checks**

Run:
```bash
cd src-tauri
cargo fmt
cargo test --lib
cargo clippy --all-targets -- -D warnings
```
Expected: all unit tests pass, clippy clean.

- [x] **Step 5: Checkpoint**

Run `git status --short`; do not commit.

---

### Task 2: 业务表迁移与迁移执行器加固

**Files:**
- Create: `src-tauri/src/migrations/0002_core_schema.sql`
- Create: `src-tauri/src/migrations/0003_service_catalog.sql`
- Modify: `src-tauri/src/db/migrations.rs`
- Modify: `src-tauri/tests/migrations.rs`

**Interfaces:**
- `MIGRATIONS` includes versions 2 (`core_schema`) and 3 (`service_catalog`); `run_migrations` returns `current_version=3`.
- `run_migrations_with` validates the entire list (`windows(2)` strictly increasing, unique) **before** creating `schema_migrations` or executing any SQL.
- Tables exactly follow design 5.3: `staff`, `customers`, `cards` (`customer_id UNIQUE`), `transactions` (all CHECK constraints, indexes), `audit_logs`, `service_items`, `transaction_items`.
- No physical delete; no seed staff; `settings` remains from migration 1.

- [x] **Step 1: Extend migration integration tests first**

Update `tests/migrations.rs`:
- `applies_bootstrap_and_sets_pragmas` expects `current_version=3`, `applied_versions=[1,2,3]`, and asserts all tables exist: `staff, customers, cards, transactions, audit_logs, service_items, transaction_items, settings, schema_migrations`.
- New `upgrades_phase1_database_to_latest`: create a temp DB, run `run_migrations_with` with only version 1 bootstrap (or manually apply the embedded v1 via a custom list), then run `run_migrations`, assert applied `[2,3]` and tables exist.
- New `second_connection_is_idempotent`: run migrations, drop/reopen a second connection to the same file, run migrations again, assert no applied versions and 3 rows in `schema_migrations`.
- New `failed_migration_rolls_back`: custom migration version 1 with SQL `CREATE TABLE ok (id INTEGER); THIS IS NOT SQL;`; `run_migrations_with` returns `Migration` error; assert `ok` table absent and no `schema_migrations` row for version 1.
- New `rejects_misordered_migration_list_before_writing`: custom list `[version 2 valid SQL, version 1 valid SQL]`; expect `Migration` error; assert neither custom table nor `schema_migrations` exists.
- New `transaction_check_constraints_reject_wrong_delta`: insert a valid staff/customer/card, then attempt a `recharge` row whose `balance_delta_cents` is wrong; assert SQLite constraint error.
- Keep existing CRLF checksum test; the new SQL files must have LF.

- [x] **Step 2: Run tests and watch them fail**

Run: `cd src-tauri && cargo test --test migrations`.
Expected: compile failure for missing tables/assertions/behavior.

- [x] **Step 3: Write the two migrations**

Use the exact column names/constraints from design 5.3. `0002_core_schema.sql` creates staff → customers → cards → transactions → audit_logs + indexes. `0003_service_catalog.sql` creates service_items → transaction_items + indexes. Ensure:
- `cards.customer_id INTEGER NOT NULL UNIQUE REFERENCES customers(id)`.
- `transactions.idempotency_key TEXT UNIQUE`.
- Type/amount CHECK constraints exactly as design 5.3.
- `audit_logs.operator_id` nullable, `result` CHECK success/failure.
- `transaction_items` snapshots name/price/quantity/amount.

- [x] **Step 4: Add versions 2/3 to `MIGRATIONS` and pre-validate order**

`MIGRATIONS`:
```rust
&[
  Migration { version: 1, name: "bootstrap", sql: include_str!("../migrations/0001_bootstrap.sql") },
  Migration { version: 2, name: "core_schema", sql: include_str!("../migrations/0002_core_schema.sql") },
  Migration { version: 3, name: "service_catalog", sql: include_str!("../migrations/0003_service_catalog.sql") },
]
```
At the start of `run_migrations_with`, before `ensure_migrations_table`, reject non-increasing/duplicate versions with `AppError::Migration("迁移版本必须严格递增且唯一")`.

- [x] **Step 5: Run tests and checks**

Run:
```bash
cd src-tauri
cargo fmt
cargo test --test migrations
cargo clippy --all-targets -- -D warnings
```
Expected: all migration tests pass; the phase 1 checksum test still passes.

- [x] **Step 6: Checkpoint**

`git status --short`; no commit.

---

### Task 3: 认证、会话、员工与审计服务

**Files:**
- Modify: `src-tauri/Cargo.toml`（`argon2`，必要时 `rand_core` with `getrandom`）
- Create: `src-tauri/src/utils/password.rs`
- Create: `src-tauri/src/models/staff.rs`
- Modify: `src-tauri/src/models/mod.rs`
- Modify: `src-tauri/src/utils/mod.rs`
- Create: `src-tauri/src/services/audit.rs`
- Create: `src-tauri/src/services/auth.rs`
- Create: `src-tauri/src/services/staff.rs`
- Modify: `src-tauri/src/services/mod.rs`
- Test: `src-tauri/tests/auth.rs`, `src-tauri/tests/staff.rs`

**Interfaces:**
- `hash_password(&str) -> Result<String, AppError>`; `verify_password(hash: &str, password: &str) -> Result<bool, AppError>`; Argon2id, random salt, PHC.
- `Staff` (internal, includes `password_hash`) and `StaffPublic` (no hash).
- `Session { staff_id: i64, name: String, role: StaffRole }`.
- `SetupAdminInput { name, username, password, shop_name }`.
- `auth::setup_admin(conn, input) -> Result<StaffPublic, AppError>` (only when `staff` is empty; sets `settings.shop_name`; audit `setup` success).
- `auth::login(conn, username, password) -> Result<StaffPublic, AppError>` (generic failure message; audit success/failure; failure `operator_id=NULL`, detail only username).
- `auth::change_password(conn, operator: &Staff, old, new) -> Result<(), AppError>`.
- `auth::reset_staff_password(conn, operator: &Staff, target_id, new_password) -> Result<(), AppError>` (admin only).
- `auth::reset_admin_password_cli(conn, target_id, new_password) -> Result<(), AppError>` (target must be active admin; audit `admin_password_reset_cli` with operator NULL).
- `auth::create_admin_if_none(conn, name, username, password) -> Result<StaffPublic, AppError>` (only when no active admin; audit).
- `auth::list_active_admins(conn) -> Result<Vec<StaffPublic>, AppError>`.
- `auth::load_staff(conn, id) -> Result<Staff, AppError>`.
- `auth::require_operator(conn, session: Option<&Session>, required: Option<StaffRole>) -> Result<Staff, AppError>` (none → Unauthorized; disabled → Unauthorized; role mismatch → Forbidden).
- `staff::list(conn, operator)`, `staff::create`, `staff::update`, `staff::set_status` (admin only; protect self/last admin; unique username; audit).
- `audit::AuditResult { Success, Failure }`; `audit::record(conn, operator_id: Option<i64>, action, target_type, target_id, detail: &serde_json::Value, result) -> Result<(), AppError>`; success rows can be written through a `Transaction` deref; failure rows after rollback.

- [x] **Step 1: Write failing auth/staff tests**

`tests/auth.rs`:
- setup first admin succeeds; second setup returns `CONFLICT`; shop_name persisted; audit `setup` success.
- login success returns admin role; wrong password/unknown username returns `UNAUTHORIZED` with generic message; failure audit has operator_id NULL and detail username, no password.
- disabled staff login fails; success audit rows exist.
- password hashing: same password produces different PHC strings; verify true/false.
- change password: wrong old → `UNAUTHORIZED`, no hash change; correct old → old password fails, new succeeds; audit.
- admin reset staff password: old fails/new works; staff cannot reset others (`FORBIDDEN`); audit.
- CLI reset: active admin reset works, old fails/new works, audit action `admin_password_reset_cli`; non-admin target rejected; `create_admin_if_none` creates when no active admin, returns `CONFLICT` when one exists.
- `require_operator`: None → Unauthorized; disabled → Unauthorized; staff requiring admin → Forbidden; active staff → Ok.

`tests/staff.rs`:
- admin creates staff (unique username, hash not in list response); staff cannot create/update/disable/list staff.
- cannot disable self; cannot disable/demote the last active admin; after adding a second admin, the first can be demoted/disabled; audit rows.
- update staff name/phone/role; duplicate username rejected; status enable/disable; audit.

- [x] **Step 2: Run tests and watch them fail**

`cd src-tauri && cargo test --test auth --test staff`.
Expected: compile failure for missing modules.

- [x] **Step 3: Implement password helper, staff models, audit service, auth/staff services**

Rules:
- `setup_admin` and `create_admin_if_none` only when the target precondition holds; use a transaction.
- Login never reveals whether username exists; failure message “用户名或密码不正确，或账号已停用。”.
- Audit login failures with `operator_id=NULL`; success with the staff id.
- Protect self/last admin in staff update/status.
- The staff list/public response never includes `password_hash`.
- All state changes use UTC `now_utc_iso()` and update `updated_at`.

- [x] **Step 4: Run tests, clippy, and the full suite**

```bash
cd src-tauri
cargo fmt
cargo test --test auth --test staff
cargo clippy --all-targets -- -D warnings
cargo test
```
Expected: auth/staff tests pass; existing 10 tests still pass.

- [x] **Step 5: Checkpoint**

`git status --short`; no commit.

---

### Task 4: 客户、会员卡与服务项目服务

**Files:**
- Create: `src-tauri/src/models/customer.rs`
- Create: `src-tauri/src/models/card.rs`
- Create: `src-tauri/src/models/service_item.rs`
- Modify: `src-tauri/src/models/mod.rs`
- Create: `src-tauri/src/services/customer.rs`
- Create: `src-tauri/src/services/service_item.rs`
- Modify: `src-tauri/src/services/mod.rs`
- Test: `src-tauri/tests/customers.rs`, `src-tauri/tests/service_items.rs`

**Interfaces:**
- `Customer`, `CustomerPublic`, `CustomerSummary { customer: CustomerPublic, card: CardPublic }`, `Card`, `CardPublic`.
- `CreateCustomerInput { name, phone, gender: Option<Gender>, note: Option<String> }`; `UpdateCustomerInput`.
- `customer::create(conn, operator, input) -> Result<CustomerSummary, AppError>` (staff/admin; auto card in same transaction; card_no `C` + 6-digit id; audit `customer_create` + `card_open`).
- `customer::update(conn, operator, id, input) -> Result<CustomerSummary, AppError>` (phone uniqueness; audit).
- `customer::set_status(conn, operator, id, status) -> Result<CustomerSummary, AppError>` (admin only; audit; allow disabling with balance/negative balance but include it in detail).
- `customer::search(conn, operator, query, limit, offset) -> Result<Vec<CustomerSummary>, AppError>` (name or phone contains; active first; limit 1–50).
- `customer::load_account(conn, customer_id) -> Result<(Customer, Card), AppError>`; no status check (transactions decide).
- `service_item::list(conn, operator, include_inactive) -> Result<Vec<ServiceItemPublic>, AppError>` (staff sees active only; include_inactive requires admin).
- `service_item::create/update/set_status` (admin only; validate name/price/sort; audit).
- `ServiceItemInput { name, price_cents, sort_order }`.

- [x] **Step 1: Write failing customer/service item tests**

`tests/customers.rs`:
- create customer → one card, card_no `C000001`, balance 0, totals 0; audit customer_create/card_open.
- duplicate phone → `DUPLICATE_PHONE`, message contains existing customer name; no second customer/card.
- invalid phone/blank name → `VALIDATION`; no rows.
- search by name and by last 4 phone digits; active customers sort first; limit respected.
- update name/phone/gender/note; duplicate phone excluding self rejected; audit.
- staff can create/edit/search; staff cannot disable (`FORBIDDEN`); admin disables/re-enables; disabled customer remains searchable and no data deleted; audit.

`tests/service_items.rs`:
- admin creates/updates/deactivates; list active/inactive; staff list sees only active; staff create/update/status → Forbidden; audit.
- negative price/blank name rejected.

- [x] **Step 2: Run tests and watch them fail**

`cd src-tauri && cargo test --test customers --test service_items`.

- [x] **Step 3: Implement the models and services**

Customer creation is transactional: insert customer, insert card with temp unique `card_no`, get card id, update `card_no` to `C{id:06}`, write both audits, commit. No physical delete.

- [x] **Step 4: Run tests and clippy**

```bash
cd src-tauri
cargo fmt
cargo test --test customers --test service_items
cargo clippy --all-targets -- -D warnings
```
Expected: pass; existing tests green.

- [x] **Step 5: Checkpoint**

`git status --short`; no commit.

---

### Task 5: 充值/消费/退款/调账、审计、幂等、透支、流水查询

**Files:**
- Create: `src-tauri/src/models/transaction.rs`
- Modify: `src-tauri/src/models/mod.rs`
- Create: `src-tauri/src/services/transaction.rs`
- Create: `src-tauri/src/services/transaction_query.rs`
- Modify: `src-tauri/src/services/mod.rs`
- Test: `src-tauri/tests/transactions.rs`, `src-tauri/tests/audit_and_balance.rs`

**Interfaces:**
- `PayMethod`, `TransactionType` from Task 1.
- `RechargeInput { customer_id, amount_cents, gift_cents, pay_method, note: Option<String>, idempotency_key }`.
- `ConsumeItem { service_item_id: i64, quantity: i64 }`.
- `OverdraftAuthorization { admin_username, admin_password, reason }`.
- `ConsumeInput { customer_id, items: Vec<ConsumeItem>, manual_amount_cents: Option<i64>, note: Option<String>, reason: Option<String>, overdraft: Option<OverdraftAuthorization>, idempotency_key }`.
- `RefundInput { transaction_id, amount_cents, reason, idempotency_key }`.
- `AdjustInput { customer_id, delta_cents, reason, related_transaction_id: Option<i64>, idempotency_key }`.
- `TransactionPublic { id, card_id, customer_id, type, amount_cents, gift_cents, balance_delta_cents, balance_after_cents, pay_method, operator_id, operator_name, related_transaction_id, status, note, created_at, refunded_cents, refundable_cents, items: Vec<TransactionItemPublic> }`.
- `TransactionItemPublic { service_item_id: Option<i64>, item_name, unit_price_cents, quantity, amount_cents }`.
- `Page<T> { items: Vec<T>, total: i64, limit: i64, offset: i64 }`.
- `TransactionFilter { customer_id: Option<i64>, transaction_type: Option<TransactionType>, operator_id: Option<i64>, from: Option<String>, to: Option<String>, limit, offset }`.
- `transaction::recharge(conn, operator: &Staff, input) -> Result<TransactionPublic, AppError>`; `consume`, `refund`, `adjust` same shape.
- `transaction_query::list_customer(conn, operator, customer_id, limit, offset) -> Result<Page<TransactionPublic>, AppError>` (staff max 20 and offset 0; admin paged).
- `transaction_query::list_all(conn, operator, filter) -> Result<Page<TransactionPublic>, AppError>` (admin only).
- `transaction_query::get_detail(conn, operator, id) -> Result<TransactionPublic, AppError>` (items populated; staff can read a single transaction detail).
- `transaction_query::find_by_idempotency(conn, key) -> Result<Option<TransactionPublic>, AppError>`.

**Rules to implement exactly:**
- Recharge: `amount>0`, `gift>=0`, pay method required, key required; delta `amount+gift`; `total_recharge += amount`.
- Consume: exactly one of non-empty items or manual amount; items use active service items and snapshot name/price; `quantity>=1`; total = sum; total >0 and <=MAX; delta `-total`; `total_consume += total`; `last_consume_at=now`; if balance after <0, require admin self reason or staff admin-password authorization; authorized admin must be active admin; audit `authorized_by_id`/reason; balance may be negative only here.
- Refund: admin only; original must be a completed `consume`; cumulative refunds <= original amount; delta `+amount`; `total_consume -= amount`; original unchanged; related id set.
- Adjust: admin only; delta !=0, abs<=MAX, reason required; optional related id must belong to same customer/card; balance += delta; totals unchanged.
- All money writes: `BEGIN IMMEDIATE`, idempotency pre-check inside transaction, insert transaction + items + update card + success audit, commit. Duplicate key returns existing transaction; no balance change.
- Failure audit: `InsufficientBalance`, `RefundExceeded`, `Unauthorized`, `Forbidden`, `CardInactive`, `DataIntegrity` from refund/adjust/consume/recharge are recorded in a separate statement after rollback with action and target; ordinary `Validation` (blank name, zero amount, mixed items/manual) is not.
- Queries: `refunded_cents` = sum of completed refunds linked to a consume; `refundable_cents = amount - refunded` for consume else 0; operator name joined; order by `created_at DESC, id DESC`.

- [x] **Step 1: Write failing recharge/consume/idempotency tests**

`tests/transactions.rs`:
- recharge 100.00 cash → balance 10000, total_recharge 10000, delta 10000, balance_after 10000, pay_method cash, audit success.
- gift recharge 100.00 + 20.00 → balance 12000, total_recharge 10000, gift 2000.
- duplicate idempotency key → same transaction id, balance unchanged; different key creates a second transaction.
- zero/negative amount, missing pay method, missing key, amount > MAX → VALIDATION, no writes.
- consume manual 30.00 → balance 7000, total_consume 3000, last_consume_at non-null, audit.
- consume items: create two active service items; consume quantities; total/items snapshots; change item price afterward and assert history unchanged.
- inactive service item/mixed items+manual/empty items+no manual → VALIDATION, no writes.

- [x] **Step 2: Run tests, watch them fail, implement recharge + consume**

Run `cargo test --test transactions recharge` / `consume`; implement model/row mapping, account loading, idempotency helper, transaction insertion, audit, then pass.

- [x] **Step 3: Write failing insufficient/overdraft tests and implement**

- balance 30.00, consume 50.00 → `INSUFFICIENT_BALANCE`, message has ¥30.00/¥50.00/¥20.00, balance unchanged, failure audit.
- admin operator overdraws with reason → balance negative, success, audit `authorized_by_id`=admin.
- staff operator insufficient without auth → `INSUFFICIENT_BALANCE`.
- staff with wrong admin password → `UNAUTHORIZED`, failure audit, no writes.
- staff with disabled admin password → fails.
- staff with active admin auth + reason → success, audit authorized_by admin; note/reason recorded.
- admin overdraw without reason → `VALIDATION`.
- negative balance only via this path; ensure DB CHECK does not block.

- [x] **Step 4: Write failing refund tests and implement**

- full refund after consume 50.00 → balance restored, total_consume 0, refund row related, original unchanged; audit.
- partial refund 20.00 → refundable 30.00; second refund 30.00 works; third 0.01 → `REFUND_EXCEEDED` with amounts; no writes.
- refund a refund → rejected; staff refund → `FORBIDDEN`, failure audit.
- refund of recharge → rejected; refund for disabled customer → rejected.
- duplicate refund idempotency key → same refund, no double credit.

- [x] **Step 5: Write failing adjust tests and implement**

- admin +100.00 → balance +10000, totals unchanged; admin -50.00 → balance -5000.
- delta 0 → VALIDATION; reason blank → VALIDATION; staff → FORBIDDEN; related id from another customer → NOT_FOUND/VALIDATION; optional valid related id persists.
- adjust can make balance negative; audit.

- [x] **Step 6: Write failing query/role/audit tests and implement**

- customer transaction list: staff sees max 20 and offset forced 0; admin can see all; order newest first.
- global list: staff → FORBIDDEN; admin filters by type/customer/operator/from/to; pagination total correct.
- transaction detail returns consume items; refund has no items.
- disabled customer/card blocks recharge/consume/refund/adjust; re-enable restores.
- after a sequence of recharge/consume/refund/adjust, `balance_cents == SUM(balance_delta_cents)` for the card.
- success audits exist for each money op; key failures have `result='failure'`; no password in any audit detail.
- `cargo test`, clippy; existing tests green.

- [x] **Step 7: Checkpoint**

`git status --short`; no commit.

---

### Task 6: 对账/数据安全模式、AppState 异步命令层与命令注册

**Files:**
- Create: `src-tauri/src/services/integrity.rs`
- Modify: `src-tauri/src/services/mod.rs`
- Create: `src-tauri/src/commands/mod.rs`（run_db/finish helpers）
- Modify: `src-tauri/src/state.rs`
- Modify: `src-tauri/src/lib.rs`
- Create: `src-tauri/src/commands/auth.rs`
- Create: `src-tauri/src/commands/staff.rs`
- Create: `src-tauri/src/commands/customer.rs`
- Create: `src-tauri/src/commands/service_item.rs`
- Create: `src-tauri/src/commands/transaction.rs`
- Create: `src-tauri/src/commands/integrity.rs`
- Modify: `src-tauri/src/commands/health.rs`
- Test: `src-tauri/tests/integrity.rs`

**Interfaces:**
- `BalanceMismatch { card_id, card_no, customer_id, balance_cents, ledger_balance_cents }`.
- `integrity::check(conn) -> Result<Vec<BalanceMismatch>, AppError>`; `integrity::is_ok(conn) -> Result<bool, AppError>`.
- `AppState { db: Arc<Mutex<Connection>>, db_path: PathBuf, session: Arc<RwLock<Option<Session>>>, data_integrity_ok: Arc<AtomicBool> }`; `AppState::new`.
- `commands::run_db<T, F>(db: Arc<Mutex<Connection>>, f: F) -> Result<T, AppError>` using `tauri::async_runtime::spawn_blocking`; `T: Send + 'static`, `F: FnOnce(&mut Connection) -> Result<T, AppError> + Send + 'static`.
- Commands (all async except health):
  - auth: `setup_admin`, `login`, `logout`, `get_session`, `change_password`
  - staff: `list_staff`, `create_staff`, `update_staff`, `reset_staff_password`, `set_staff_status`
  - customer: `create_customer`, `update_customer`, `search_customers`, `get_customer`, `set_customer_status`
  - service items: `list_service_items`, `create_service_item`, `update_service_item`, `set_service_item_status`
  - transactions: `recharge`, `consume`, `refund`, `adjust`, `list_customer_transactions`, `list_transactions`, `get_transaction_detail`
  - integrity: `check_integrity` (admin; re-runs check and updates the AtomicBool)
- All money commands check `data_integrity_ok` before running and return `DATA_INTEGRITY` if false.
- `setup_admin` and `login` set the session on success; `logout` clears it; `get_session` reloads the staff and clears a stale/disabled session.
- Startup: after migrations, run `integrity::check`; log mismatch; write a failure audit if mismatches; set `data_integrity_ok`; manage `AppState`. The app still starts (safe mode), and money commands are blocked.
- Register all commands in `lib.rs`.
- The existing health command remains sync; adapt to `Arc<Mutex<Connection>>`.

- [x] **Step 1: Write failing integrity tests**

`tests/integrity.rs`:
- A sequence of recharge/consume/refund/adjust leaves `check()` empty.
- Manually `UPDATE cards SET balance_cents = balance_cents + 1` → `check()` returns one mismatch with correct card/customer/ledger values.
- `is_ok` false when mismatch; a helper/guard `ensure_integrity` returns `DATA_INTEGRITY` when false.
- If a mismatch is fixed by an admin adjust, `check()` becomes empty again.

- [x] **Step 2: Implement integrity service and state flag**

Use the SQL from design 5.4. `ensure_integrity(flag: bool) -> Result<(), AppError>` in `services/integrity.rs` (testable). Startup writes `data_integrity_check` audit failure with details when mismatches.

- [x] **Step 3: Refactor AppState and command helpers**

- `db: Arc<Mutex<Connection>>`, `session: Arc<RwLock<Option<Session>>>`, `data_integrity_ok: Arc<AtomicBool>`.
- `run_db` locks inside `spawn_blocking`; maps poisoned mutex/join errors to `Internal`.
- `commands` extract `db`/`session`/`flag` clones before `.await`; the closure calls `auth::require_operator` with the cloned session.
- `finish(result)` logs errors and returns `ApiResponse`.
- Health command adapts to Arc.

- [x] **Step 4: Implement/register commands**

Write thin wrappers for every command. Money commands check the flag first. Session commands set/clear the session. Admin-only commands rely on service checks (defense in depth). Command names must match the plan exactly; frontend phase 3 will use them.

- [x] **Step 5: Verify compile, tests, and app startup**

```bash
cd src-tauri
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
cargo check
cd ..
npm run typecheck && npm run lint && npm run test && npm run build
```
Then `npm run tauri:dev` once: the phase 1 shell should still open with green health; migrations 2/3 apply to the existing DB; the app does not crash. Stop it.

- [x] **Step 6: Checkpoint**

`git status --short`; no commit.

---

### Task 7: 阶段 2 文档、完整验证与独立审阅

**Files:**
- Modify: `README.md`
- Create: `docs/phase-2.md`
- Modify: `docs/superpowers/plans/2026-12-12-phase-2-core-services.md`（check boxes）

- [x] **Step 1: Write `docs/phase-2.md`**

Include: implemented tables/services/commands, business rules, how to run tests, how to verify the DB schema and key scenarios via Rust tests, known limitations (UI not wired, reports/backup phase 4/5), and next phase.

- [x] **Step 2: Update README**

Phase 2 status; DB tables; test commands; note the UI still uses phase 1 shell; backend commands ready for phase 3; Argon2/async command notes; no user-facing login yet.

- [x] **Step 3: Full verification**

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
Expected: all pass. Run the app once; existing DB upgrades to schema 3; health green; stop.

- [x] **Step 4: Independent whole-branch review**

Dispatch a fresh reviewer on the working tree (no commits) against this plan/spec; focus on Review Focus. Fix Critical/Important in one pass with RED→GREEN tests; ledger/refort minors. Then re-run the full suite.

- [x] **Step 5: Final checkpoint and pause**

`git status --short`, `git diff --stat`; do not commit. Report implementation, how to run/verify, test counts, review findings, known limitations; wait for confirmation before phase 3.

---

## Self-Review Notes

- **Spec coverage:** design 5.3 tables in Task 2; 5.4 invariants/audit/safe mode in Tasks 5-6; 5.5 business rules in Tasks 3-5; 6.1 permissions in Tasks 3-6; 6.2 audit actions in Tasks 3-5; 8.4 CLI reset service in Task 3; 10.1 tests in Tasks 3-5; phase 11.2 in all tasks.
- **Type consistency:** `Staff`/`StaffPublic`, `Session`, `CustomerSummary`, `TransactionPublic`, `Page<T>`, `AppError` variants, `data_integrity_ok` are defined once in early tasks and consumed by name in later tasks.
- **Review Focus tests:** each of the five Review Focus lines has an explicit test in Task 5 (balance/idempotency, refund limits, overdraft auth, role checks, amount/state boundaries) or Task 6 (safe mode).
- **No commits:** the plan follows the session’s no-commit policy; ledgers/test output are the checkpoint.
