//! MySQL / MariaDB root 密码重置（P2，FlyEnv）——skip-grant-tables 流程。
//!
//! 流程（高风险操作，UI 双重确认）：
//! 1. brew services stop <formula>
//! 2. 后台启动 mysqld --skip-grant-tables --skip-networking（仅 socket）
//! 3. 等待 socket 就绪（重试 15 × 1s）
//! 4. FLUSH PRIVILEGES; ALTER USER 'root'@'localhost' IDENTIFIED BY '<pwd>';
//! 5. mysqladmin shutdown
//! 6. brew services start <formula>
//!
//! 密码 SQL 转义有纯函数单测；本机未装 MySQL 时 mock 验证 UI。

use std::path::PathBuf;
use std::time::Duration;

use crate::db::db_family;

/// mysqld 二进制探测（brew opt 路径优先）
fn server_binary(service_id: &str) -> Option<PathBuf> {
    let names: &[&str] = if service_id == "mariadb" {
        &["mariadbd", "mysqld"]
    } else {
        &["mysqld"]
    };
    for base in [
        format!("/opt/homebrew/opt/{service_id}/bin"),
        format!("/opt/homebrew/opt/{service_id}/libexec"),
        "/opt/homebrew/bin".to_string(),
    ] {
        for n in names {
            let p = PathBuf::from(&base).join(n);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    crate::util::find_binary(names[0], false).map(|p| p.to_path_buf())
}

fn client_bin() -> Option<String> {
    crate::db::client_bin(&["mysql", "mariadb"])
}

fn run(prog: &str, args: &[String]) -> Result<String, String> {
    let out = std::process::Command::new(prog)
        .args(args)
        .output()
        .map_err(|e| format!("执行失败: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "命令执行失败".into()
        } else {
            stderr
        })
    }
}

/// 密码 SQL 字面量转义（反斜杠 + 单引号）
pub fn escape_sql_password(pwd: &str) -> String {
    pwd.replace('\\', "\\\\").replace('\'', "\\'")
}

/// 生成重置 SQL（纯函数，供测试）
pub fn build_reset_sql(new_password: &str) -> String {
    format!(
        "FLUSH PRIVILEGES; ALTER USER 'root'@'localhost' IDENTIFIED BY '{}';",
        escape_sql_password(new_password)
    )
}

fn wait_socket_ready(client: &str, retries: u32) -> bool {
    for _ in 0..retries {
        let ok = std::process::Command::new(client)
            .args(["-uroot", "--socket", "/tmp/mysql.sock", "-e", "SELECT 1"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if ok {
            return true;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    false
}

/// 重置 root 密码（高风险：先停服务，skip-grant 改密，再恢复）
pub fn reset_root(service_id: &str, new_password: &str) -> Result<String, String> {
    if db_family(service_id) != Some("mysql") {
        return Err(format!("服务 {service_id} 不支持 root 密码重置"));
    }
    if new_password.len() > 128 {
        return Err("密码过长（≤128）".into());
    }
    let Some(brew) = crate::util::find_binary("brew", false) else {
        return Err("未找到 Homebrew".into());
    };
    let Some(server) = server_binary(service_id) else {
        return Err(format!("未找到 {service_id} 的 mysqld 二进制"));
    };
    let Some(client) = client_bin() else {
        return Err("未找到 mysql 客户端".into());
    };
    let socket = "/tmp/mysql.sock";

    // 1. 停服务
    run(
        brew.to_string_lossy().as_ref(),
        &["services".into(), "stop".into(), service_id.to_string()],
    )?;
    std::thread::sleep(Duration::from_millis(800));

    // 2. 后台 skip-grant 启动
    let datadir = format!("/opt/homebrew/var/{}", service_id);
    let child = std::process::Command::new(&server)
        .args([
            "--skip-grant-tables".to_string(),
            "--skip-networking".to_string(),
            format!("--socket={socket}"),
            format!("--datadir={datadir}"),
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();

    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            let _ = run(
                brew.to_string_lossy().as_ref(),
                &["services".into(), "start".into(), service_id.to_string()],
            );
            return Err(format!("mysqld 启动失败: {e}"));
        }
    };

    // 3. 等待 socket 就绪
    let ready = wait_socket_ready(&client, 15);
    if !ready {
        let _ = child.kill();
        let _ = run(
            brew.to_string_lossy().as_ref(),
            &["services".into(), "start".into(), service_id.to_string()],
        );
        return Err("等待 mysqld 就绪超时".into());
    }

    // 4. 重置密码
    let sql = build_reset_sql(new_password);
    let reset = run(
        &client,
        &[
            "-uroot".to_string(),
            format!("--socket={socket}"),
            "-e".to_string(),
            sql,
        ],
    );

    // 5. 关闭临时实例
    let _ = run(
        &client,
        &[
            "-uroot".to_string(),
            format!("--socket={socket}"),
            "-e".to_string(),
            "SHUTDOWN;".to_string(),
        ],
    );
    let _ = child.wait();

    // 6. 恢复服务
    let restart = run(
        brew.to_string_lossy().as_ref(),
        &["services".into(), "start".into(), service_id.to_string()],
    );

    match (reset, restart) {
        (Ok(_), Ok(_)) => Ok(format!("{service_id} root 密码已重置，服务已恢复运行")),
        (Err(e), _) => Err(format!("重置失败（服务已尝试恢复）: {e}")),
        (_, Err(e)) => Err(format!("密码已重置，但服务恢复失败，请手动启动: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_escape_sql_password() {
        assert_eq!(escape_sql_password("abc"), "abc");
        assert_eq!(escape_sql_password("a'b"), "a\\'b");
        assert_eq!(escape_sql_password("a\\b"), "a\\\\b");
        assert_eq!(
            escape_sql_password("'; DROP DATABASE x; --"),
            "\\'; DROP DATABASE x; --"
        );
        assert_eq!(escape_sql_password(""), "");
    }

    #[test]
    fn test_build_reset_sql() {
        let sql = build_reset_sql("s3cret!");
        assert!(sql.starts_with("FLUSH PRIVILEGES;"));
        assert!(sql.contains("ALTER USER 'root'@'localhost'"));
        assert!(sql.contains("IDENTIFIED BY 's3cret!'"));
        // 注入防护：密码中的引号被转义
        let evil = build_reset_sql("x'; DROP USER 'root'; --");
        assert!(evil.contains("IDENTIFIED BY 'x\\'; DROP USER \\'root\\'; --'"));
    }

    #[test]
    fn test_family_guard() {
        // reset_root 的 family 校验走 db::db_family
        assert_eq!(db_family("mysql"), Some("mysql"));
        assert_eq!(db_family("postgresql"), Some("postgres"));
        assert_ne!(db_family("postgresql"), Some("mysql"));
    }
}

#[tauri::command(async)]
pub fn db_reset_root_password(service_id: String, new_password: String) -> Result<String, String> {
    reset_root(&service_id, &new_password)
}
