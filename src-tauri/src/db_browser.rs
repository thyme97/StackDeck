//! 数据库表浏览（P2，FlyEnv DB 管理补全）——MySQL/MariaDB 只读浏览。
//!
//! - 表列表 / 行数 / 行预览（LIMIT+OFFSET）
//! - 复用 db.rs 的连接参数（TCP 优先，失败退 socket）与表名白名单规则
//! - `--batch` TSV 解析：首行表头，值内 \n \t \\ 转义还原（纯函数单测）
//! - SQL 全部由本模块拼装（表/库名标识符校验），只读语句，不透传用户输入

use crate::db::{client_bin, run};
use crate::sqlite_tool::valid_identifier;

fn family_ok(service_id: &str) -> Result<&'static str, String> {
    match crate::db::db_family(service_id) {
        Some("mysql") => Ok("mysql"),
        Some("postgres") => Ok("postgres"),
        _ => Err("该服务不支持表浏览".into()),
    }
}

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

/// 表结构：列 (name, type, notnull, pk)——mysql DESCRIBE / pg information_schema
pub fn table_schema(service_id: &str, port: u16, db: &str, table: &str) -> Result<Vec<(String, String, bool, bool)>, String> {
    guard_table_or_db(db)?;
    guard_table(table)?;
    match family_ok(service_id)? {
        "mysql" => {
            let out = mysql_db_run(port, db, &format!("DESCRIBE [{table}]"))?;
            let t = parse_tsv_table(&out);
            // DESCRIBE 列序：Field Type Null Key Default Extra
            Ok(t
                .rows
                .iter()
                .filter_map(|r| {
                    let field = r.first()?.clone();
                    let ty = r.get(1).cloned().unwrap_or_default();
                    let notnull = r.get(2).map(|v| v == "NO").unwrap_or(false);
                    let pk = r.get(3).map(|v| v == "PRI").unwrap_or(false);
                    Some((field, ty, notnull, pk))
                })
                .collect())
        }
        _ => {
            let sql = format!(
                "SELECT a.attname, format_type(a.atttypid, a.atttypmod), \
                 a.attnotnull, \
                 EXISTS(SELECT 1 FROM pg_index i WHERE i.indrelid = a.attrelid \
                        AND a.attnum = ANY(i.indkey) AND i.indisprimary) \
                 FROM pg_attribute a \
                 JOIN pg_class c ON c.oid = a.attrelid \
                 JOIN pg_namespace n ON n.oid = c.relnamespace \
                 WHERE c.relname = '{table}' AND n.nspname = 'public' \
                   AND a.attnum > 0 AND NOT a.attisdropped \
                 ORDER BY a.attnum"
            );
            let t = pg_csv(port, db, &sql)?;
            Ok(t
                .rows
                .iter()
                .filter_map(|r| {
                    let field = r.first()?.clone();
                    let ty = r.get(1).cloned().unwrap_or_default();
                    let notnull = r.get(2).map(|v| v == "t" || v == "true").unwrap_or(false);
                    let pk = r.get(3).map(|v| v == "t" || v == "true").unwrap_or(false);
                    Some((field, ty, notnull, pk))
                })
                .collect())
        }
    }
}

/// 表列表（mysql/mariadb + postgresql）
pub fn tables(service_id: &str, port: u16, db: &str) -> Result<Vec<String>, String> {
    guard_table_or_db(db)?;
    match family_ok(service_id)? {
        "mysql" => {
            let out = mysql_db_run(port, db, "SHOW TABLES")?;
            Ok(out.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        }
        _ => pg_tables(port, db),
    }
}

/// 行数
pub fn table_count(service_id: &str, port: u16, db: &str, table: &str) -> Result<u64, String> {
    guard_table_or_db(db)?;
    guard_table(table)?;
    match family_ok(service_id)? {
        "mysql" => {
            let out = mysql_db_run(port, db, &format!("SELECT COUNT(*) FROM [{table}]"))?;
            out.lines()
                .next()
                .and_then(|l| l.trim().parse().ok())
                .ok_or_else(|| "行数解析失败".to_string())
        }
        _ => pg_table_count(port, db, table),
    }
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
    guard_table_or_db(db)?;
    guard_table(table)?;
    match family_ok(service_id)? {
        "mysql" => {
            let limit = limit.clamp(1, ROW_LIMIT);
            let out = mysql_db_run(port, db, &format!("SELECT * FROM [{table}] LIMIT {limit} OFFSET {offset}"))?;
            Ok(parse_tsv_table(&out))
        }
        _ => pg_table_rows(port, db, table, limit, offset),
    }
}

fn guard_table_or_db(name: &str) -> Result<(), String> {
    if !valid_identifier(name) {
        return Err(format!("非法库名: {name}"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// PostgreSQL 分支：psql --csv（psql 12+），迷你 RFC4180 解析
// ---------------------------------------------------------------------------

/// 迷你 CSV 行解析（纯函数）：双引号包裹 + "" 转义；不跨行（psql 每行一条记录，
/// 字段内换行经 --csv 会带引号跨行——逐字符状态机支持跨行字段）
pub fn parse_csv_line_stream(text: &str) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = vec![vec![]];
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                cur.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => {
                    rows.last_mut().unwrap().push(cur.clone());
                    cur.clear();
                }
                '\r' => {}
                '\n' => {
                    rows.last_mut().unwrap().push(cur.clone());
                    cur.clear();
                    rows.push(vec![]);
                }
                _ => cur.push(c),
            }
        }
    }
    // 尾行（无换行结尾）
    if !cur.is_empty() || rows.last().is_some_and(|r| !r.is_empty()) {
        rows.last_mut().unwrap().push(cur);
    }
    // 丢弃全空尾行（空 vec 或 [""]）
    while rows
        .last()
        .is_some_and(|r| r.is_empty() || (r.len() == 1 && r[0].is_empty()))
    {
        rows.pop();
    }
    rows
}

fn pg_csv(port: u16, db: &str, sql: &str) -> Result<TableRows, String> {
    let out = crate::db::pg_run(port, &["--csv", "-d", db, "-c", sql])?;
    let mut rows = parse_csv_line_stream(&out);
    if rows.is_empty() {
        return Ok(TableRows { columns: vec![], rows: vec![] });
    }
    let columns = rows.remove(0);
    Ok(TableRows { columns, rows })
}

fn pg_tables(port: u16, db: &str) -> Result<Vec<String>, String> {
    let t = pg_csv(
        port,
        db,
        "SELECT tablename FROM pg_tables WHERE schemaname='public' ORDER BY tablename",
    )?;
    Ok(t.rows.iter().filter_map(|r| r.first().cloned()).collect())
}

fn pg_table_count(port: u16, db: &str, table: &str) -> Result<u64, String> {
    let t = pg_csv(port, db, &format!("SELECT COUNT(*) FROM \"{table}\""))?;
    t.rows
        .first()
        .and_then(|r| r.first())
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| "行数解析失败".to_string())
}

fn pg_table_rows(port: u16, db: &str, table: &str, limit: u32, offset: u32) -> Result<TableRows, String> {
    let limit = limit.clamp(1, ROW_LIMIT);
    pg_csv(port, db, &format!("SELECT * FROM \"{table}\" LIMIT {limit} OFFSET {offset}"))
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
        assert!(family_ok("mysql").is_ok());
        assert!(family_ok("mariadb").is_ok());
        assert!(family_ok("postgresql").is_ok());
        assert!(family_ok("redis").is_err());
        assert!(guard_table("users; DROP TABLE x").is_err());
        assert!(guard_table("users").is_ok());
        assert!(guard_table_or_db("app_db").is_ok());
        assert!(guard_table_or_db("a b").is_err());
    }

    #[test]
    fn test_parse_csv_line_stream() {
        // 普通行
        let rows = parse_csv_line_stream("a,b,c\n1,2,3\n");
        assert_eq!(rows, vec![vec!["a", "b", "c"], vec!["1", "2", "3"]]);
        // 引号包裹 + 逗号 + "" 转义
        let rows = parse_csv_line_stream("name,note\n\"Smith, J.\",\"say \"\"hi\"\"\"\n");
        assert_eq!(rows[1], vec!["Smith, J.", "say \"hi\""]);
        // 引号内跨行字段
        let rows = parse_csv_line_stream("a,b\n\"line1\nline2\",z\n");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1][0], "line1\nline2");
        // 尾行无换行 + 全空行丢弃
        let rows = parse_csv_line_stream("x,y\n1,2");
        assert_eq!(rows.len(), 2);
        let rows = parse_csv_line_stream("a,b\n\n");
        assert_eq!(rows.len(), 1);
        // 空输入
        assert!(parse_csv_line_stream("").is_empty());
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

#[tauri::command(async)]
pub fn db_table_schema(
    service_id: String,
    port: u16,
    name: String,
    table: String,
) -> Result<Vec<(String, String, bool, bool)>, String> {
    table_schema(&service_id, port, &name, &table)
}
