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

/// mysql 标识符反引号包裹（M127 修复：原先误用 T-SQL 的 [name] 语法，MySQL 会报语法错误）
fn mysql_ident(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

fn guard_table(table: &str) -> Result<(), String> {
    if !valid_identifier(table) {
        return Err(format!("非法表名: {table}"));
    }
    Ok(())
}

/// 表结构：列 (name, type, notnull, pk)——mysql DESCRIBE / pg information_schema
pub fn table_schema(
    service_id: &str,
    port: u16,
    db: &str,
    table: &str,
) -> Result<Vec<(String, String, bool, bool)>, String> {
    guard_table_or_db(db)?;
    guard_table(table)?;
    match family_ok(service_id)? {
        "mysql" => {
            let out = mysql_db_run(port, db, &format!("DESCRIBE {}", mysql_ident(table)))?;
            let t = parse_tsv_table(&out);
            // DESCRIBE 列序：Field Type Null Key Default Extra
            Ok(t.rows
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
            Ok(t.rows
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
            Ok(out
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect())
        }
        _ => pg_tables(port, db),
    }
}

/// 行数
pub fn table_count(
    service_id: &str,
    port: u16,
    db: &str,
    table: &str,
    filter: Option<&str>,
) -> Result<u64, String> {
    guard_table_or_db(db)?;
    guard_table(table)?;
    let family = family_ok(service_id)?;
    let where_sql = match filter {
        Some(f) if !f.trim().is_empty() => build_rows_where(service_id, port, db, table, f)?,
        _ => String::new(),
    };
    match family {
        "mysql" => {
            let out = mysql_db_run(
                port,
                db,
                &format!("SELECT COUNT(*) FROM {}{}", mysql_ident(table), where_sql),
            )?;
            out.lines()
                .next()
                .and_then(|l| l.trim().parse().ok())
                .ok_or_else(|| "行数解析失败".to_string())
        }
        _ => pg_table_count(port, db, table, &where_sql),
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
    filter: Option<&str>,
) -> Result<TableRows, String> {
    guard_table_or_db(db)?;
    guard_table(table)?;
    let family = family_ok(service_id)?;
    let where_sql = match filter {
        Some(f) if !f.trim().is_empty() => build_rows_where(service_id, port, db, table, f)?,
        _ => String::new(),
    };
    match family {
        "mysql" => {
            let limit = limit.clamp(1, ROW_LIMIT);
            let out = mysql_db_run(
                port,
                db,
                &format!(
                    "SELECT * FROM {}{} LIMIT {limit} OFFSET {offset}",
                    mysql_ident(table),
                    where_sql
                ),
            )?;
            Ok(parse_tsv_table(&out))
        }
        _ => pg_table_rows(port, db, table, limit, offset, &where_sql),
    }
}

/// 标识符按家族引用（M128）：mysql 反引号 / pg 双引号（内部双写转义）
fn quote_ident(family: &str, name: &str) -> String {
    if family == "mysql" {
        mysql_ident(name)
    } else {
        format!("\"{}\"", name.replace('"', "\"\""))
    }
}

/// LIKE 值转义（M128）：单引号双写（两家族通用，防注入/语法破坏）
fn like_value(filter: &str) -> String {
    filter.trim().replace('\'', "''")
}

/// 过滤 WHERE 片段（M128）：全列 CONCAT_WS('|') LIKE '%v%'（%/_ 为 LIKE 通配符属预期行为）
fn where_clause_for(family: &str, cols: &[String], filter: &str) -> Result<String, String> {
    if cols.is_empty() {
        return Err("无可用列".into());
    }
    if filter.trim().is_empty() {
        return Ok(String::new());
    }
    if filter.trim().chars().count() > 200 {
        return Err("过滤条件过长（≤200 字符）".into());
    }
    let quoted: Vec<String> = cols.iter().map(|c| quote_ident(family, c)).collect();
    Ok(format!(
        " WHERE CONCAT_WS('|', {}) LIKE '%{}%'",
        quoted.join(", "),
        like_value(filter)
    ))
}

/// 行过滤 WHERE（M128）：列名取自 table_schema（一次额外 DESCRIBE/information_schema 开销）
fn build_rows_where(
    service_id: &str,
    port: u16,
    db: &str,
    table: &str,
    filter: &str,
) -> Result<String, String> {
    let family = family_ok(service_id)?;
    let cols = table_schema(service_id, port, db, table)?
        .into_iter()
        .map(|(c, _, _, _)| c)
        .collect::<Vec<_>>();
    where_clause_for(family, &cols, filter)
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
        return Ok(TableRows {
            columns: vec![],
            rows: vec![],
        });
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

fn pg_table_count(port: u16, db: &str, table: &str, where_sql: &str) -> Result<u64, String> {
    let t = pg_csv(
        port,
        db,
        &format!("SELECT COUNT(*) FROM \"{table}\"{where_sql}"),
    )?;
    t.rows
        .first()
        .and_then(|r| r.first())
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| "行数解析失败".to_string())
}

fn pg_table_rows(
    port: u16,
    db: &str,
    table: &str,
    limit: u32,
    offset: u32,
    where_sql: &str,
) -> Result<TableRows, String> {
    let limit = limit.clamp(1, ROW_LIMIT);
    pg_csv(
        port,
        db,
        &format!("SELECT * FROM \"{table}\"{where_sql} LIMIT {limit} OFFSET {offset}"),
    )
}

// ---------------------------------------------------------------------------
// 一键备份（P2，Laragon/FlyEnv DB 管理）：mysqldump / pg_dump stdout 直写文件
// ---------------------------------------------------------------------------

/// 备份执行器：stdout 直接落盘（不进内存），失败/空产物清理半成品（测试用 /bin/echo 验证）
pub(crate) fn dump_to_file(bin: &str, args: &[String], dest: &str) -> Result<String, String> {
    let file = std::fs::File::create(dest).map_err(|e| format!("无法创建备份文件: {e}"))?;
    let out = std::process::Command::new(bin)
        .args(args)
        .stdout(std::process::Stdio::from(file))
        .stderr(std::process::Stdio::piped())
        .output()
        .map_err(|e| format!("无法启动 {bin}: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(dest);
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("备份失败: {}", err.trim()));
    }
    let size = std::fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        let _ = std::fs::remove_file(dest);
        return Err("备份文件为空".into());
    }
    Ok(format!("{dest}（{size} 字节）"))
}

fn mysql_backup(port: u16, db: &str, dest: &str) -> Result<String, String> {
    let Some(bin) = client_bin(&["mysqldump", "mariadb-dump"]) else {
        return Err("未找到 mysqldump 客户端".into());
    };
    let tcp: Vec<String> = vec![
        "-h127.0.0.1".into(),
        "-P".into(),
        port.to_string(),
        "-uroot".into(),
        db.to_string(),
    ];
    dump_to_file(&bin, &tcp, dest).or_else(|e| {
        // 连接类错误退 socket 模式（同浏览策略）
        if e.contains("Can't connect") || e.contains("Connection refused") {
            let sock: Vec<String> = vec!["-uroot".into(), db.to_string()];
            dump_to_file(&bin, &sock, dest)
        } else {
            Err(e)
        }
    })
}

fn pg_backup(port: u16, db: &str, dest: &str) -> Result<String, String> {
    let Some(bin) = client_bin(&["pg_dump"]) else {
        return Err("未找到 pg_dump 客户端".into());
    };
    let args: Vec<String> = vec![
        "-p".into(),
        port.to_string(),
        "-U".into(),
        crate::db::pg_user(),
        db.to_string(),
    ];
    dump_to_file(&bin, &args, dest)
}

/// 备份数据库到 dest（mysql/mariadb/postgresql）
pub fn backup_database(
    service_id: &str,
    port: u16,
    name: &str,
    dest: &str,
) -> Result<String, String> {
    guard_table_or_db(name)?;
    match family_ok(service_id)? {
        "mysql" => mysql_backup(port, name, dest),
        _ => pg_backup(port, name, dest),
    }
}

// ---------------------------------------------------------------------------
// 只读 SQL 查询执行器（P2，DevToys/FlyEnv DB 管理进阶）
// ---------------------------------------------------------------------------

/// 只读 SQL 白名单（纯函数）：仅 SELECT/SHOW/DESC(RIBE)/EXPLAIN，单语句，
/// 禁 INTO OUTFILE/DUMPFILE/@var 写出；`--` 注释行、包裹括号、结尾分号宽容
pub fn is_readonly_sql(sql: &str) -> bool {
    let mut body = sql.trim();
    loop {
        let t = body.trim_start();
        if t.starts_with("--") {
            match t.find('\n') {
                Some(i) => body = &t[i + 1..],
                None => return false, // 全是注释
            }
        } else {
            body = t;
            break;
        }
    }
    if body.is_empty() {
        return false;
    }
    let body = body.strip_prefix('(').map(str::trim_start).unwrap_or(body);
    let body = body.strip_suffix(')').map(str::trim_end).unwrap_or(body);
    let inner = body.strip_suffix(';').unwrap_or(body).trim();
    if inner.is_empty() || inner.contains(';') {
        return false;
    }
    let head = inner
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(
        head.as_str(),
        "select" | "show" | "describe" | "desc" | "explain"
    ) {
        return false;
    }
    let lower = inner.to_ascii_lowercase();
    !(lower.contains("into outfile") || lower.contains("into dumpfile") || lower.contains("into @"))
}

/// 执行只读 SQL（mysql --batch TSV / pg --csv，列名+行）
pub fn query_sql(service_id: &str, port: u16, db: &str, sql: &str) -> Result<TableRows, String> {
    guard_table_or_db(db)?;
    if !is_readonly_sql(sql) {
        return Err("仅支持只读查询：SELECT / SHOW / DESCRIBE / EXPLAIN（单语句）".into());
    }
    match family_ok(service_id)? {
        "mysql" => mysql_db_run(port, db, sql).map(|out| parse_tsv_table(&out)),
        _ => pg_csv(port, db, sql),
    }
}

#[cfg(test)]
mod filter_tests {
    use super::*;

    #[test]
    fn test_mysql_ident() {
        assert_eq!(mysql_ident("users"), "`users`");
        assert_eq!(mysql_ident("we`ird"), "`we``ird`");
    }

    #[test]
    fn test_quote_ident_families() {
        assert_eq!(quote_ident("pg", "a\"b"), "\"a\"\"b\"");
        assert_eq!(quote_ident("mysql", "a`b"), "`a``b`");
    }

    #[test]
    fn test_like_value_escape() {
        assert_eq!(like_value("  it's  "), "it''s");
        assert_eq!(like_value("abc"), "abc");
    }

    #[test]
    fn test_where_clause_for() {
        let cols = vec!["id".to_string(), "name".to_string()];
        assert_eq!(
            where_clause_for("mysql", &cols, "ali").unwrap(),
            " WHERE CONCAT_WS('|', `id`, `name`) LIKE '%ali%'"
        );
        assert_eq!(
            where_clause_for("pg", &cols, "o'neil").unwrap(),
            " WHERE CONCAT_WS('|', \"id\", \"name\") LIKE '%o''neil%'"
        );
        assert_eq!(where_clause_for("mysql", &cols, "  ").unwrap(), "");
        assert!(where_clause_for("mysql", &[], "x").is_err());
        let long = "x".repeat(201);
        assert!(where_clause_for("mysql", &cols, &long).is_err());
    }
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
    #[cfg(unix)]
    fn test_dump_to_file_ok_and_fail() {
        let dir = std::env::temp_dir().join(format!("stackdeck-dump-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let ok_dest = dir.join("ok.sql");
        let msg = dump_to_file(
            "/bin/echo",
            &["hello-dump".to_string()],
            &ok_dest.to_string_lossy(),
        )
        .unwrap();
        assert!(msg.contains("字节"));
        assert!(std::fs::read_to_string(&ok_dest)
            .unwrap()
            .contains("hello-dump"));
        // 非零退出 → Err 且无残留半成品
        let bad_dest = dir.join("bad.sql");
        assert!(dump_to_file("/usr/bin/false", &[], &bad_dest.to_string_lossy()).is_err());
        assert!(!bad_dest.exists());
        // 空产物（touch 出 0 字节）→ Err 且清理
        let empty_dest = dir.join("empty.sql");
        std::fs::File::create(&empty_dest).unwrap();
        assert!(dump_to_file("/usr/bin/true", &[], &empty_dest.to_string_lossy()).is_err());
        assert!(!empty_dest.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_backup_database_guards() {
        assert!(backup_database("redis", 6379, "x", "/tmp/x").is_err());
        assert!(backup_database("mysql", 3306, "a b", "/tmp/x").is_err());
    }

    #[test]
    fn test_is_readonly_sql() {
        assert!(is_readonly_sql("SELECT * FROM users"));
        assert!(is_readonly_sql("select 1;"));
        assert!(is_readonly_sql("(SELECT 1)"));
        assert!(is_readonly_sql("-- 查用户\nSHOW TABLES"));
        assert!(is_readonly_sql("DESCRIBE users"));
        assert!(is_readonly_sql("desc users"));
        assert!(is_readonly_sql("EXPLAIN ANALYZE SELECT 1"));
        assert!(is_readonly_sql("  \n  SELECT\n  1  "));
        // 拒绝：写操作
        assert!(!is_readonly_sql("DROP TABLE users"));
        assert!(!is_readonly_sql("INSERT INTO t VALUES(1)"));
        assert!(!is_readonly_sql("UPDATE t SET a=1"));
        assert!(!is_readonly_sql("DELETE FROM t"));
        assert!(!is_readonly_sql("CREATE TABLE x(a INT)"));
        // 拒绝：写文件 / 变量赋值（SELECT 起头伪装）
        assert!(!is_readonly_sql("SELECT * FROM t INTO OUTFILE '/tmp/x'"));
        assert!(!is_readonly_sql("SELECT * FROM t INTO DUMPFILE '/tmp/x'"));
        assert!(!is_readonly_sql("SELECT 1 INTO @a"));
        // 拒绝：多语句
        assert!(!is_readonly_sql("SELECT 1; DROP TABLE t"));
        // 拒绝：空/纯注释/纯分号
        assert!(!is_readonly_sql(""));
        assert!(!is_readonly_sql("   "));
        assert!(!is_readonly_sql("-- nothing"));
        assert!(!is_readonly_sql(";"));
        assert!(!is_readonly_sql("PRAGMA journal_mode=WAL"));
    }

    #[test]
    fn test_query_sql_guards() {
        // 家族不支持 / 非只读 SQL / 非法库名均在执行前拒绝
        assert!(query_sql("redis", 6379, "db", "SELECT 1").is_err());
        assert!(query_sql("mysql", 3306, "db", "DROP TABLE x").is_err());
        assert!(query_sql("mysql", 3306, "a b", "SELECT 1").is_err());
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
pub fn db_table_count(
    service_id: String,
    port: u16,
    name: String,
    table: String,
    filter: Option<String>,
) -> Result<u64, String> {
    table_count(&service_id, port, &name, &table, filter.as_deref())
}

#[tauri::command(async)]
pub fn db_table_rows(
    service_id: String,
    port: u16,
    name: String,
    table: String,
    limit: u32,
    offset: u32,
    filter: Option<String>,
) -> Result<TableRows, String> {
    table_rows(
        &service_id,
        port,
        &name,
        &table,
        limit,
        offset,
        filter.as_deref(),
    )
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

/// 一键备份数据库到 dest（含事件时间线记录）
#[tauri::command(async)]
pub fn db_backup(
    service_id: String,
    port: u16,
    name: String,
    dest: String,
) -> Result<String, String> {
    let r = backup_database(&service_id, port, &name, &dest);
    crate::settings::record_service_event(
        &crate::mcp_data_dir(),
        &service_id,
        "backup",
        "manual",
        r.is_ok(),
    );
    r
}

/// 执行只读 SQL（SELECT/SHOW/DESCRIBE/EXPLAIN 白名单）
#[tauri::command(async)]
pub fn db_query(
    service_id: String,
    port: u16,
    name: String,
    sql: String,
) -> Result<TableRows, String> {
    query_sql(&service_id, port, &name, &sql)
}

/// 表数据导出落盘（M71）：前端生成 CSV/JSON 内容 → 落盘 reports/ → 返回完整路径
#[tauri::command(async)]
pub fn db_table_rows_export(
    content: String,
    ext: String,
    prefix: Option<String>,
) -> Result<String, String> {
    let ext = match ext.as_str() {
        "csv" | "json" | "txt" => ext.to_string(),
        _ => return Err("ext 仅支持 csv/json/txt".into()),
    };
    if content.trim().is_empty() {
        return Err("导出内容为空".into());
    }
    let prefix = match prefix {
        Some(p)
            if p.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
                && !p.is_empty() =>
        {
            p
        }
        _ => "db-rows".into(),
    };
    let dir = crate::mcp_data_dir().join("reports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d, hh, mi, ss) = crate::diagnostics::ymd_hms(ts);
    let path = dir.join(format!(
        "{prefix}-{y:04}{m:02}{d:02}-{hh:02}{mi:02}{ss:02}.{ext}"
    ));
    std::fs::write(&path, &content).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}
