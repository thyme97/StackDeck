//! 数据库表浏览（P2，FlyEnv DB 管理补全）——MySQL/MariaDB 只读浏览。
//!
//! - 表列表 / 行数 / 行预览（LIMIT+OFFSET）
//! - 复用 db.rs 的连接参数（TCP 优先，失败退 socket）与表名白名单规则
//! - `--batch` TSV 解析：首行表头，值内 \n \t \\ 转义还原（纯函数单测）
//! - SQL 全部由本模块拼装（表/库名标识符校验），只读语句，不透传用户输入

use crate::db::{client_bin, run};
use crate::sqlite_tool::valid_identifier;

pub const ROW_LIMIT: u32 = 200;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRows {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

fn mysql_db_run(port: u16, db: &str, sql: &str) -> Result<String, String> {
    let Some(bin) = client_bin(&["mysql", "mariadb"]) else {
        return Err("未找到 mysql 客户端".into());
    };
    // 自建参数（不用 db.rs 的 mysql_args：那里带 --skip-column-names，会丢表头）
    let args: Vec<String> = vec![
        "-h127.0.0.1".into(),
        "-P".into(),
        port.to_string(),
        "-uroot".into(),
        "--batch".into(),
        "-D".into(),
        db.to_string(),
        "-e".into(),
        sql.to_string(),
    ];
    run(&bin, &args).or_else(|tcp_err| {
        // 连接类错误退 socket 模式（同 db.rs 策略）
        if tcp_err.contains("Can't connect") || tcp_err.contains("Connection refused") {
            let sock: Vec<String> = vec![
                "-uroot".into(),
                "--batch".into(),
                "-D".into(),
                db.to_string(),
                "-e".into(),
                sql.to_string(),
            ];
            run(&bin, &sock).map_err(|_| tcp_err)
        } else {
            Err(tcp_err)
        }
    })
}

/// `--batch` 值转义还原：\\ → \、\n → 换行、\t → 制表、\0 → NUL（纯函数）
pub fn unescape_tsv(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('0') => out.push('\0'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// 解析 `--batch` 输出：首行为表头，其余按 \t 切列（纯函数）
pub fn parse_tsv_table(text: &str) -> TableRows {
    let mut lines = text.lines();
    let columns: Vec<String> = lines
        .next()
        .map(|h| h.split('\t').map(unescape_tsv).collect())
        .unwrap_or_default();
    let rows: Vec<Vec<String>> = lines
        .filter(|l| !l.is_empty())
        .map(|l| l.split('\t').map(unescape_tsv).collect())
        .collect();
    TableRows { columns, rows }
}

fn guard_table(table: &str) -> Result<(), String> {
    if !valid_identifier(table) {
        return Err(format!("非法表名: {table}"));
    }
    Ok(())
}

/// 表列表（mysql/mariadb；postgres 暂不支持）
pub fn tables(service_id: &str, port: u16, db: &str) -> Result<Vec<String>, String> {
    check_family(service_id)?;
    guard_table_or_db(db)?;
    let out = mysql_db_run(port, db, "SHOW TABLES")?;
    Ok(out.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
}

/// 行数
pub fn table_count(service_id: &str, port: u16, db: &str, table: &str) -> Result<u64, String> {
    check_family(service_id)?;
    guard_table_or_db(db)?;
    guard_table(table)?;
    let out = mysql_db_run(port, db, &format!("SELECT COUNT(*) FROM [{table}]"))?;
    out.lines()
        .next()
        .and_then(|l| l.trim().parse().ok())
        .ok_or_else(|| "行数解析失败".to_string())
}

/// 行预览（LIMIT+OFFSET）
pub fn table_rows(
    service_id: &str,
    port: u16,
    db: &str,
    table: &str,
    limit: u32,
    offset: u32,
) -> Result<TableRows, String> {
    check_family(service_id)?;
    guard_table_or_db(db)?;
    guard_table(table)?;
    let limit = limit.clamp(1, ROW_LIMIT);
    let out = mysql_db_run(port, db, &format!("SELECT * FROM [{table}] LIMIT {limit} OFFSET {offset}"))?;
    Ok(parse_tsv_table(&out))
}

fn check_family(service_id: &str) -> Result<(), String> {
    if crate::db::db_family(service_id) == Some("mysql") {
        Ok(())
    } else {
        Err("暂仅支持 MySQL/MariaDB 表浏览（PostgreSQL 后续支持）".into())
    }
}

fn guard_table_or_db(name: &str) -> Result<(), String> {
    if !valid_identifier(name) {
        return Err(format!("非法库名: {name}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unescape_tsv() {
        assert_eq!(unescape_tsv("plain"), "plain");
        assert_eq!(unescape_tsv("a\\nb"), "a\nb");
        assert_eq!(unescape_tsv("a\\tb"), "a\tb");
        assert_eq!(unescape_tsv("a\\\\b"), "a\\b");
        assert_eq!(unescape_tsv("x\\0y"), "x\0y");
        assert_eq!(unescape_tsv("trailing\\"), "trailing\\");
        assert_eq!(unescape_tsv("a\\qb"), "a\\qb"); // 未知转义原样保留
    }

    #[test]
    fn test_parse_tsv_table() {
        let tsv = "id\tname\n1\tAlice\n2\tBob\\nSmith\n";
        let t = parse_tsv_table(tsv);
        assert_eq!(t.columns, vec!["id", "name"]);
        assert_eq!(t.rows.len(), 2);
        assert_eq!(t.rows[1][1], "Bob\nSmith");
        // 空输入
        let t = parse_tsv_table("");
        assert!(t.columns.is_empty());
        assert!(t.rows.is_empty());
        // 只有表头
        let t = parse_tsv_table("a\tb\n");
        assert_eq!(t.columns.len(), 2);
        assert!(t.rows.is_empty());
    }

    #[test]
    fn test_family_and_identifier_guards() {
        assert!(check_family("mysql").is_ok());
        assert!(check_family("mariadb").is_ok());
        assert!(check_family("postgresql").is_err());
        assert!(guard_table("users; DROP TABLE x").is_err());
        assert!(guard_table("users").is_ok());
        assert!(guard_table_or_db("app_db").is_ok());
        assert!(guard_table_or_db("a b").is_err());
    }
}

#[tauri::command(async)]
pub fn db_tables(service_id: String, port: u16, name: String) -> Result<Vec<String>, String> {
    tables(&service_id, port, &name)
}

#[tauri::command(async)]
pub fn db_table_count(service_id: String, port: u16, name: String, table: String) -> Result<u64, String> {
    table_count(&service_id, port, &name, &table)
}

#[tauri::command(async)]
pub fn db_table_rows(
    service_id: String,
    port: u16,
    name: String,
    table: String,
    limit: u32,
    offset: u32,
) -> Result<TableRows, String> {
    table_rows(&service_id, port, &name, &table, limit, offset)
}
