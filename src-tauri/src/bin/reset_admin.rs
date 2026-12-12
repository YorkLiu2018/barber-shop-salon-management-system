use std::io::{self, Write};
use std::path::PathBuf;
use std::process::Command;

use salon_manager_lib::db::{migrations, open_database};
use salon_manager_lib::services::auth;

fn default_db_path() -> PathBuf {
    match std::env::var("APPDATA") {
        Ok(appdata) => PathBuf::from(appdata)
            .join("com.salon.manager")
            .join("salon.db"),
        Err(_) => PathBuf::from("salon.db"),
    }
}

fn prompt(label: &str) -> Result<String, String> {
    print!("{label}");
    io::stdout().flush().map_err(|error| error.to_string())?;
    let mut value = String::new();
    io::stdin()
        .read_line(&mut value)
        .map_err(|error| error.to_string())?;
    Ok(value.trim().to_string())
}

fn app_is_running() -> bool {
    Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq salon-manager.exe", "/NH"])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).contains("salon-manager.exe"))
        .unwrap_or(false)
}

fn main() {
    if let Err(error) = run() {
        eprintln!("重置失败：{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut db_path = default_db_path();
    let mut username = String::from("admin");
    let mut password: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--db" => {
                db_path = PathBuf::from(
                    args.next()
                        .ok_or_else(|| "--db 需要一个数据库路径".to_string())?,
                );
            }
            "--username" => {
                username = args
                    .next()
                    .ok_or_else(|| "--username 需要一个用户名".to_string())?;
            }
            "--password" => {
                password = Some(
                    args.next()
                        .ok_or_else(|| "--password 需要一个新密码".to_string())?,
                );
            }
            "--help" | "-h" => {
                println!(
                    "用法：reset-admin [--db <数据库路径>] [--username <管理员用户名>] [--password <新密码>]\n\
                     不传参数时进入交互式输入。请先关闭应用再运行。\n\
                     默认数据库：{}",
                    default_db_path().display()
                );
                return Ok(());
            }
            other => return Err(format!("未知参数：{other}（使用 --help 查看用法）")),
        }
    }

    if !db_path.is_file() {
        return Err(format!(
            "数据库不存在：{}\n请确认应用已初始化，或使用 --db 指定正确路径。",
            db_path.display()
        ));
    }
    if app_is_running() {
        return Err(
            "检测到“理发店会员管理系统”正在运行。请先完全关闭应用，再运行本工具。".to_string(),
        );
    }

    if password.is_none() {
        println!("数据库：{}", db_path.display());
        println!("管理员用户名：{username}");
        let first = prompt("请输入新密码（至少 8 位）：")?;
        let second = prompt("请再次输入新密码：")?;
        if first != second {
            return Err("两次输入的密码不一致。".to_string());
        }
        password = Some(first);
    }
    let password = password.unwrap();

    let mut conn = open_database(&db_path).map_err(|error| error.user_message())?;
    migrations::run_migrations(&mut conn).map_err(|error| error.user_message())?;
    let admins = auth::list_active_admins(&conn).map_err(|error| error.user_message())?;
    if admins.is_empty() {
        let created = auth::create_admin_if_none(&mut conn, "管理员", &username, &password)
            .map_err(|error| error.user_message())?;
        println!(
            "系统中没有启用状态的管理员，已创建新管理员 {}（用户名 {}）。",
            created.name, created.username
        );
        println!("请启动应用并使用该账号登录。");
        return Ok(());
    }
    let admin = admins
        .iter()
        .find(|staff| staff.username == username)
        .ok_or_else(|| {
            format!(
                "未找到启用状态的管理员：{username}\n可用管理员：{}",
                admins
                    .iter()
                    .map(|staff| staff.username.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;
    auth::reset_admin_password_cli(&mut conn, admin.id, &password)
        .map_err(|error| error.user_message())?;

    println!("已重置管理员 {}（ID {}）的密码。", admin.name, admin.id);
    println!("请启动应用并使用新密码登录。");
    Ok(())
}
