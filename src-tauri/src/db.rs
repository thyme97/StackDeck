//! 数据库一键管理（对标 FlyEnv）：列出/创建/删除 MySQL、MariaDB、PostgreSQL 数据库。
//!
//! 连接假设与 FlyEnv/Laragon 相同：brew 安装的本地库，root（pg 为当前系统用户）
//! 无密码或 trust 本地连接。凭据不落盘；连接失败原样报错给用户。
//! SQL 标识符一律反引号/双引号包裹 + 严格白名单校验，杜绝注入。

use serde::Serialize;
use std::process::Command;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbEntry {
    pub name: String,
    pub system: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbResult {
    pub ok: bool,
    pub message: String,
}

/// 连接健康探测结果（M8）
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbHealth {
    pub ok: bool,
    pub detail: String,
    pub latency_ms: u64,
}

/// 解析 ping/ready 探测输出关键词（纯函数）
pub fn parse_probe_alive(out: &str) -> bool {
    out.contains("alive") || out.contains("accepting connections")
}

/// 单库健康探测：mysqladmin/mariadb-admin ping 或 pg_isready
pub fn health_once(family: &str, port: u16) -> DbHealth {
    let t0 = std::time::Instant::now();
    let port_s = port.to_string();
    let (bins, args): (&[&str], Vec<&str>) = match family {
        "mysql" => (
            &["mysqladmin", "mariadb-admin"],
            vec!["-h", "127.0.0.1", "-P", &port_s, "-u", "root", "ping"],
        ),
        "postgres" => (&["pg_isready"], vec!["-h", "127.0.0.1", "-p", &port_s]),
        _ => {
            return DbHealth {
                ok: false,
                detail: "未知数据库类型".into(),
                latency_ms: 0,
            }
        }
    };
    let Some(bin) = client_bin(bins) else {
        return DbHealth {
            ok: false,
            detail: "客户端未安装".into(),
            latency_ms: 0,
        };
    };
    let Ok(o) = Command::new(bin).args(&args).output() else {
        return DbHealth {
            ok: false,
            detail: "执行失败".into(),
            latency_ms: 0,
        };
    };
    let ms = t0.elapsed().as_millis() as u64;
    let text = if o.status.success() {
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    } else {
        String::from_utf8_lossy(&o.stderr).trim().to_string()
    };
    let ok = o.status.success() && parse_probe_alive(&text);
    let detail = if text.is_empty() {
        if ok {
            "alive".into()
        } else {
            "no response".into()
        }
    } else {
        text
    };
    DbHealth {
        ok,
        detail,
        latency_ms: ms,
    }
}

/// mysql 系（mysql/mariadb）还是 postgresql
pub fn db_family(service_id: &str) -> Option<&'static str> {
    match service_id {
        "mysql" | "mariadb" => Some("mysql"),
        "postgresql" => Some("postgres"),
        _ => None,
    }
}

/// 库名白名单：字母数字下划线连字符，1~64 位
pub fn valid_db_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// 解析 `mysql -e "SHOW DATABASES"` --batch 输出（首行是 Database 表头）
pub fn parse_mysql_dbs(out: &str) -> Vec<DbEntry> {
    const SYSTEM: &[&str] = &["information_schema", "mysql", "performance_schema", "sys"];
    out.lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|name| DbEntry {
            name: name.to_string(),
            system: SYSTEM.contains(&name),
        })
        .collect()
}

/// 解析 `psql -ltAt` 输出（name|owner|encoding|...，可能带空行与 | 分隔行）
pub fn parse_pg_dbs(out: &str) -> Vec<DbEntry> {
    const SYSTEM: &[&str] = &["postgres", "template0", "template1"];
    out.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && *l != "|" && !l.starts_with('|'))
        .filter_map(|l| l.split('|').next())
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(|name| DbEntry {
            name: name.to_string(),
            system: SYSTEM.contains(&name),
        })
        .collect()
}

pub(crate) fn client_bin(candidates: &[&str]) -> Option<String> {
    for c in candidates {
        if let Some(p) = crate::util::find_binary(c, false) {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

pub(crate) fn pg_user() -> String {
    std::env::var("USER").unwrap_or_else(|_| {
        Command::new("whoami")
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_else(|_| "postgres".into())
    })
}

/// mysql 客户端参数：TCP 优先，失败自动退回 socket（brew 默认 /tmp/mysql.sock）
fn mysql_args(port: u16, extra: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-h127.0.0.1".into(),
        "-P".into(),
        port.to_string(),
        "-uroot".into(),
        "--batch".into(),
        "--skip-column-names".into(),
    ];
    args.extend(extra.iter().map(|s| s.to_string()));
    args
}

pub(crate) fn run(prog: &str, args: &[String]) -> Result<String, String> {
    let out = Command::new(prog)
        .args(args)
        .output()
        .map_err(|e| format!("无法启动 {prog}: {e}"))?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).to_string());
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    Err(if stderr.trim().is_empty() {
        stdout.trim().to_string()
    } else {
        stderr.trim().to_string()
    })
}

fn mysql_run(port: u16, sql: &str) -> Result<String, String> {
    let Some(bin) = client_bin(&["mysql", "mariadb"]) else {
        return Err("未找到 mysql 客户端".into());
    };
    let tcp = mysql_args(port, &["-e", sql]);
    match run(&bin, &tcp) {
        Ok(out) => Ok(out),
        Err(tcp_err) => {
            // 连接类错误退回 socket 模式（skip-networking / bind 限制场景）
            if tcp_err.contains("Can't connect") || tcp_err.contains("Connection refused") {
                let sock = vec![
                    "-uroot".to_string(),
                    "--batch".to_string(),
                    "--skip-column-names".to_string(),
                    "-e".to_string(),
                    sql.to_string(),
                ];
                run(&bin, &sock).map_err(|_| tcp_err)
            } else {
                Err(tcp_err)
            }
        }
    }
}

pub(crate) fn pg_run(port: u16, args: &[&str]) -> Result<String, String> {
    let Some(bin) = client_bin(&["psql"]) else {
        return Err("未找到 psql 客户端".into());
    };
    let mut full: Vec<String> = vec!["-p".into(), port.to_string(), "-U".into(), pg_user()];
    full.extend(args.iter().map(|s| s.to_string()));
    run(&bin, &full)
}

/// 列出数据库
pub fn list_dbs(family: &str, port: u16) -> Result<Vec<DbEntry>, String> {
    match family {
        "mysql" => {
            let out = mysql_run(port, "SHOW DATABASES")?;
            Ok(parse_mysql_dbs(&out))
        }
        "postgres" => {
            let out = pg_run(port, &["-lAt"])?;
            Ok(parse_pg_dbs(&out))
        }
        _ => Err(format!("未知数据库家族: {family}")),
    }
}

/// 创建数据库
pub fn create_db(family: &str, port: u16, name: &str) -> Result<DbResult, String> {
    if !valid_db_name(name) {
        return Err(format!(
            "非法库名: {name}（仅字母/数字/下划线/连字符，且以字母或下划线开头）"
        ));
    }
    match family {
        "mysql" => mysql_run(
            port,
            &format!("CREATE DATABASE `{name}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"),
        )?,
        "postgres" => pg_run(port, &["-c", &format!("CREATE DATABASE \"{name}\"")])?,
        _ => return Err(format!("未知数据库家族: {family}")),
    };
    Ok(DbResult {
        ok: true,
        message: format!("数据库 {name} 已创建"),
    })
}

/// 删除数据库
pub fn drop_db(family: &str, port: u16, name: &str) -> Result<DbResult, String> {
    if !valid_db_name(name) {
        return Err(format!("非法库名: {name}"));
    }
    match family {
        "mysql" => mysql_run(port, &format!("DROP DATABASE `{name}`"))?,
        "postgres" => pg_run(port, &["-c", &format!("DROP DATABASE \"{name}\"")])?,
        _ => return Err(format!("未知数据库家族: {family}")),
    };
    Ok(DbResult {
        ok: true,
        message: format!("数据库 {name} 已删除"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_db_family() {
        assert_eq!(db_family("mysql"), Some("mysql"));
        assert_eq!(db_family("mariadb"), Some("mysql"));
        assert_eq!(db_family("postgresql"), Some("postgres"));
        assert_eq!(db_family("redis"), None);
    }

    #[test]
    fn test_valid_db_name() {
        assert!(valid_db_name("mydb"));
        assert!(valid_db_name("my_db-2"));
        assert!(valid_db_name("_private"));
        assert!(!valid_db_name(""));
        assert!(!valid_db_name("2start")); // 数字开头
        assert!(!valid_db_name("my db")); // 空格
        assert!(!valid_db_name("a;DROP")); // 注入
        assert!(!valid_db_name("a`b"));
        assert!(!valid_db_name(&"x".repeat(65)));
    }

    #[test]
    fn test_parse_mysql_dbs() {
        let out = "Database\ninformation_schema\nmysql\nperformance_schema\nsys\nmyapp\nblog\n";
        let dbs = parse_mysql_dbs(out);
        assert_eq!(dbs.len(), 6);
        assert!(!dbs.iter().find(|d| d.name == "myapp").unwrap().system);
        assert!(dbs.iter().find(|d| d.name == "sys").unwrap().system);
        assert!(parse_mysql_dbs("").is_empty());
    }

    #[test]
    fn test_parse_pg_dbs() {
        let out = "myapp|thyme|UTF8|libc|=c/thyme,thyme\npostgres|thyme|UTF8|libc|\ntemplate0|thyme|UTF8|libc|\ntemplate1|thyme|UTF8|libc|\nblog|thyme|UTF8|libc|\n";
        let dbs = parse_pg_dbs(out);
        assert_eq!(dbs.len(), 5);
        assert!(!dbs.iter().find(|d| d.name == "myapp").unwrap().system);
        assert!(dbs.iter().find(|d| d.name == "template1").unwrap().system);
        // 空行与分隔行被跳过
        assert_eq!(parse_pg_dbs("\n|\n").len(), 0);
    }

    #[test]
    fn test_mysql_args_shape() {
        let a = mysql_args(3306, &["-e", "SHOW DATABASES"]);
        assert_eq!(a[0], "-h127.0.0.1");
        assert!(a.contains(&"3306".to_string()));
        assert!(a.last().unwrap() == "SHOW DATABASES");
    }
}

/// 连接健康探测命令（M8）
#[tauri::command(async)]
pub fn db_health(service_id: String, port: u16) -> Result<DbHealth, String> {
    let Some(family) = db_family(&service_id) else {
        return Err("该服务不是数据库".into());
    };
    Ok(health_once(family, port))
}

#[tauri::command(async)]
pub fn db_list(service_id: String, port: u16) -> Result<Vec<DbEntry>, String> {
    let family =
        db_family(&service_id).ok_or_else(|| format!("服务 {service_id} 不支持数据库管理"))?;
    list_dbs(family, port)
}

#[tauri::command(async)]
pub fn db_create(service_id: String, port: u16, name: String) -> Result<DbResult, String> {
    let family =
        db_family(&service_id).ok_or_else(|| format!("服务 {service_id} 不支持数据库管理"))?;
    create_db(family, port, &name)
}

#[tauri::command(async)]
pub fn db_drop(service_id: String, port: u16, name: String) -> Result<DbResult, String> {
    let family =
        db_family(&service_id).ok_or_else(|| format!("服务 {service_id} 不支持数据库管理"))?;
    drop_db(family, port, &name)
}
