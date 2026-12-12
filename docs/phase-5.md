# 阶段 5 交付说明：备份恢复、CSV、重置 CLI、打包

- 状态：已完成（安装包构建见 `src-tauri/target/release/bundle/nsis/`）

## 备份

- 系统设置 → “一键备份到文件夹”，使用系统文件夹选择器。
- 使用 SQLite 备份 API 生成一致性快照（WAL 下安全），不是简单复制文件。
- 文件名：`salon-backup-YYYYMMDD-HHmmss.db`，同名自动加序号。
- 成功后写入 `settings.last_backup_at`、写 `backup_create` 审计。
- 超过 7 天未备份或从未备份，主布局显示温和提醒；设置页显示最近备份时间。

## 恢复

- 选择 `.db` 备份文件，输入当前管理员密码确认。
- 校验：文件存在、`PRAGMA integrity_check = ok`、schema 版本为 3、备份内余额对账通过。
- 恢复前自动备份当前库到 `%APPDATA%\com.salon.manager\backups\pre-restore-*.db`。
- 使用 SQLite 备份 API 覆盖当前连接；恢复后重新对账、更新最近备份时间、写 `backup_restore` 审计（记录恢复前操作员）。
- 恢复成功后清空内存会话，前端要求重新登录。
- 已测试：恢复后数据替换为备份内容、旧数据消失、余额/流水一致、恢复前备份文件存在。

## CSV 导出

- 客户列表、全部流水；UTF-8 BOM，中文表头，Excel 直接打开。
- 金额输出纯数字（两位小数，不带 ¥ 和千分位），类型/支付/状态/性别输出中文。
- 仅管理员；导出写审计（`customers_export` / `transactions_export`）。
- 流水页支持按当前筛选导出。

## 管理员密码重置 CLI

- Rust bin：`src-tauri/src/bin/reset_admin.rs`。
- 用法：
  ```bash
  reset-admin.exe --db "%APPDATA%\com.salon.manager\salon.db" --username admin --password 新密码
  ```
- 不带参数交互式输入；仅允许重置启用状态管理员；写 `admin_password_reset_cli` 审计。
- 构建并复制 sidecar：
  ```bash
  cd src-tauri
  cargo build --release --bin reset-admin
  cp target/release/reset-admin.exe binaries/reset-admin-x86_64-pc-windows-msvc.exe
  ```
- `tauri.conf.json` 的 `bundle.externalBin` 将 `reset-admin.exe` 打入 NSIS 安装目录。

## 打包

- `bundle.targets = ["nsis"]`，Windows x64；数据库在 AppData，不写入安装目录。
- WebView2 使用 `offlineInstaller` 模式，安装包内置运行时安装程序，全新离线 Windows 电脑无需联网安装 WebView2（安装包因此更大）。
- 安装包：`src-tauri/target/release/bundle/nsis/理发店会员管理系统_0.1.0_x64-setup.exe`。
- 主程序：`src-tauri/target/release/salon-manager.exe`。
- 安装/升级/卸载不删除 `%APPDATA%\com.salon.manager\salon.db`。

## 验证

- Rust 测试：备份可打开、恢复替换数据、恢复前备份存在、错误密码/坏文件拒绝。
- 手工：系统设置页备份按钮打开文件夹选择器；完整性检查显示“余额与流水一致”。
- NSIS 安装包已实际静默安装到临时目录验证：安装目录包含 `salon-manager.exe`、`reset-admin.exe`、`uninstall.exe`；安装版登录页正常显示，数据库仍从 `%APPDATA%` 读取。
- 安装包：`src-tauri/target/release/bundle/nsis/理发店会员管理系统_0.1.0_x64-setup.exe`（约 289 MiB，内含离线 WebView2 安装程序）。
