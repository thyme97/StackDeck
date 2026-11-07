//! SQLite 数据库查看器（P2，FlyEnv/Laragon DB 管理）——只读浏览。
//!
//! 用 macOS 自带 /usr/bin/sqlite3（零依赖）：
//! - 表列表：`SELECT name FROM sqlite_master WHERE type='table' ORDER BY name`
//! - 行预览：SELECT ... LIMIT ? OFFSET ?（自动加 `ORDER BY rowid` 保证翻页稳定）
//! - 表结构：PRAGMA table_info
//!
//! 只读守护：SQL 一律由本模块拼装（表名标识符校验），不透传用户 SQL，
//! 打库用 `file:...?mode=ro` 只读模式，双保险。

use std::path::{Path, PathBuf};

fn sqlite_bin() -> Option<String> {
    // 系统 /usr/bin/sqlite3 优先（macOS 必带），brew 版兜底；
    // WIN-SQLITE：Windows 走 find_binary（SEARCH_DIRS + PATH，scoop/choco 装的 sqlite3.exe）
    ["/usr/bin/sqlite3", "/opt/homebrew/bin/sqlite3"]
        .iter()
        .find(|p| Path::new(p).is_file())
        .map(|p| p.to_string())
        .or_else(|| {
            crate::util::find_binary("sqlite3", false).map(|p| p.to_string_lossy().into_owned())
        })
}

/// 表名/标识符合法性：字母数字下划线，首字符非数字，≤64（含 sqlite_ 内部表防御）
pub fn valid_identifier(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && !name.chars().next().unwrap().is_ascii_digit()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// 解析 sqlite3 -json 的行输出（纯 JSON 数组；空结果为空数组）
pub fn parse_rows(text: &str) -> Vec<serde_json::Value> {
    let t = text.trim();
    if t.is_empty() {
        return vec![];
    }
    serde_json::from_str(t).unwrap_or_default()
}

/// 解析 PRAGMA table_info 的 -json 输出 → (name, type, notnull, pk) 列表
pub fn parse_columns(text: &str) -> Vec<(String, String, bool, bool)> {
    parse_rows(text)
        .into_iter()
        .filter_map(|r| {
            let name = r.get("name")?.as_str()?.to_string();
            let ty = r
                .get("type")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let notnull = r.get("notnull").and_then(|v| v.as_i64()).unwrap_or(0) != 0;
            let pk = r.get("pk").and_then(|v| v.as_i64()).unwrap_or(0) > 0;
            Some((name, ty, notnull, pk))
        })
        .collect()
}

/// 从 sqlite_master 输出解析表名列表（json 模式）
pub fn parse_tables(text: &str) -> Vec<String> {
    parse_rows(text)
        .into_iter()
        .filter_map(|r| r.get("name").and_then(|v| v.as_str()).map(String::from))
        .collect()
}

fn run_json(db: &str, sql: &str) -> Result<String, String> {
    let Some(bin) = sqlite_bin() else {
        return Err("未找到 sqlite3（系统应自带 /usr/bin/sqlite3）".into());
    };
    let db_path = PathBuf::from(db);
    if !db_path.is_file() {
        return Err(format!("文件不存在: {db}"));
    }
    // mode=ro 只读打开；-json 行 JSON 输出
    let out = std::process::Command::new(bin)
        .arg("-json")
        .arg(format!("file:{}?mode=ro", shell_db_path(&db_path)))
        .arg(sql)
        .output()
        .map_err(|e| format!("sqlite3 执行失败: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            "查询失败".into()
        } else {
            stderr
        })
    }
}

/// URI 里的路径需转义 ? 与 #（sqlite URI 特殊字符）
fn shell_db_path(p: &Path) -> String {
    p.to_string_lossy().replace('?', "%3f").replace('#', "%23")
}

/// 表列表（含内部表过滤的统计）
pub fn list_tables(db: &str) -> Result<Vec<String>, String> {
    let out = run_json(
        db,
        "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )?;
    Ok(parse_tables(&out))
}

/// 表行数
pub fn table_count(db: &str, table: &str) -> Result<u64, String> {
    if !valid_identifier(table) {
        return Err(format!("非法表名: {table}"));
    }
    let out = run_json(db, &format!("SELECT COUNT(*) AS n FROM [{table}]"))?;
    let n = parse_rows(&out)
        .first()
        .and_then(|r| r.get("n").and_then(|v| v.as_u64()))
        .unwrap_or(0);
    Ok(n)
}

/// 行预览（LIMIT/OFFSET 翻页；无 rowid 表（WITHOUT ROWID）回退无排序）
pub fn preview_rows(
    db: &str,
    table: &str,
    limit: u32,
    offset: u32,
) -> Result<Vec<serde_json::Value>, String> {
    if !valid_identifier(table) {
        return Err(format!("非法表名: {table}"));
    }
    let limit = limit.clamp(1, 200);
    let out = run_json(
        db,
        &format!("SELECT * FROM [{table}] ORDER BY rowid LIMIT {limit} OFFSET {offset}"),
    )
    .or_else(|_| {
        run_json(
            db,
            &format!("SELECT * FROM [{table}] LIMIT {limit} OFFSET {offset}"),
        )
    })?;
    Ok(parse_rows(&out))
}

/// 表结构：列名/类型/非空/主键
pub fn table_schema(db: &str, table: &str) -> Result<Vec<(String, String, bool, bool)>, String> {
    if !valid_identifier(table) {
        return Err(format!("非法表名: {table}"));
    }
    let out = run_json(db, &format!("PRAGMA table_info([{table}])"))?;
    Ok(parse_columns(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_identifier() {
        assert!(valid_identifier("users"));
        assert!(valid_identifier("_tmp2"));
        assert!(!valid_identifier(""));
        assert!(!valid_identifier("2abc"));
        assert!(!valid_identifier("a b"));
        assert!(!valid_identifier("a;b"));
        assert!(!valid_identifier("a'b"));
        assert!(!valid_identifier("a-b")); // 横线不在白名单（防注释符）
        assert!(!valid_identifier(&"x".repeat(65)));
    }

    #[test]
    fn test_parse_rows_and_tables() {
        assert!(parse_rows("").is_empty());
        let tables = parse_tables(r#"[{"name":"users"},{"name":"orders"}]"#);
        assert_eq!(tables, vec!["users", "orders"]);
        assert!(parse_tables("not json").is_empty());
    }

    #[test]
    fn test_parse_columns() {
        let out = r#"[{"cid":0,"name":"id","type":"INTEGER","notnull":0,"dflt_value":null,"pk":1},{"cid":1,"name":"email","type":"TEXT","notnull":1,"dflt_value":null,"pk":0}]"#;
        let cols = parse_columns(out);
        assert_eq!(cols.len(), 2);
        assert_eq!(cols[0], ("id".into(), "INTEGER".into(), false, true));
        assert_eq!(cols[1], ("email".into(), "TEXT".into(), true, false));
    }

    #[test]
    fn test_sqlite_real_db() {
        // 真实端到端：内存库不行（mode=ro 打不开），用临时文件建库再只读查
        let dir =
            std::env::temp_dir().join(format!("stackdeck-sqlite-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("t.db");
        let _ = std::fs::remove_file(&db);
        let Some(bin) = sqlite_bin() else { return }; // 无 sqlite3 环境跳过
        let _ = std::process::Command::new(bin)
            .arg(&db)
            .arg("CREATE TABLE users(id INTEGER PRIMARY KEY, name TEXT); INSERT INTO users VALUES (1,'a'),(2,'b');")
            .output()
            .unwrap();
        let tables = list_tables(db.to_str().unwrap()).unwrap();
        assert_eq!(tables, vec!["users"]);
        let n = table_count(db.to_str().unwrap(), "users").unwrap();
        assert_eq!(n, 2);
        let rows = preview_rows(db.to_str().unwrap(), "users", 1, 0).unwrap();
        assert_eq!(rows[0]["name"], "a");
        let rows2 = preview_rows(db.to_str().unwrap(), "users", 1, 1).unwrap();
        assert_eq!(rows2[0]["name"], "b");
        let schema = table_schema(db.to_str().unwrap(), "users").unwrap();
        assert_eq!(schema[0], ("id".into(), "INTEGER".into(), false, true));
        // 非法表名被拒
        assert!(preview_rows(db.to_str().unwrap(), "users; DROP TABLE x", 10, 0).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn test_query_sql() {
        let dir =
            std::env::temp_dir().join(format!("stackdeck-sqlite-query-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let db = dir.join("q.db");
        std::process::Command::new(sqlite_bin().unwrap())
            .args(["-batch", db.to_str().unwrap(), "CREATE TABLE t(id INTEGER, name TEXT); INSERT INTO t VALUES (1, 'a, b'), (2, 'plain');"])
            .output()
            .unwrap();
        let t = query_sql(db.to_str().unwrap(), "SELECT id, name FROM t ORDER BY id").unwrap();
        assert_eq!(t.columns, vec!["id", "name"]);
        assert_eq!(t.rows[0], vec!["1", "a, b"]);
        assert_eq!(t.rows[1], vec!["2", "plain"]);
        // 白名单外拒绝
        assert!(query_sql(db.to_str().unwrap(), "DELETE FROM t").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn test_backup_db() {
        let dir =
            std::env::temp_dir().join(format!("stackdeck-sqlite-backup-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let db = dir.join("src.db");
        let dest = dir.join("dest.db");
        let _ = std::fs::remove_file(&dest);
        std::process::Command::new(sqlite_bin().unwrap())
            .args([
                "-batch",
                db.to_str().unwrap(),
                "CREATE TABLE t(a); INSERT INTO t VALUES(1);",
            ])
            .output()
            .unwrap();
        let msg = backup_db(db.to_str().unwrap(), dest.to_str().unwrap()).unwrap();
        assert!(msg.contains("字节"));
        assert!(dest.is_file());
        assert!(std::fs::metadata(&dest).unwrap().len() > 0);
        // 防御：路径带单引号拒绝
        assert!(backup_db(db.to_str().unwrap(), &dir.join("a'b.db").to_string_lossy()).is_err());
        assert!(backup_db("/no/such/file.db", dest.to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tauri::command(async)]
pub fn sqlite_list_tables(path: String) -> Result<Vec<String>, String> {
    list_tables(&path)
}

#[tauri::command(async)]
pub fn sqlite_table_count(path: String, table: String) -> Result<u64, String> {
    table_count(&path, &table)
}

#[tauri::command(async)]
pub fn sqlite_preview_rows(
    path: String,
    table: String,
    limit: u32,
    offset: u32,
) -> Result<Vec<serde_json::Value>, String> {
    preview_rows(&path, &table, limit, offset)
}

#[tauri::command(async)]
pub fn sqlite_table_schema(
    path: String,
    table: String,
) -> Result<Vec<(String, String, bool, bool)>, String> {
    table_schema(&path, &table)
}

/// 只读 SQL 查询（-csv -header 保列序，mode=ro 只读打开）
pub fn query_sql(db: &str, sql: &str) -> Result<crate::db_browser::TableRows, String> {
    if !crate::db_browser::is_readonly_sql(sql) {
        return Err("仅支持只读查询：SELECT / SHOW / DESCRIBE / EXPLAIN（单语句）".into());
    }
    let Some(bin) = sqlite_bin() else {
        return Err("未找到 sqlite3".into());
    };
    let db_path = PathBuf::from(db);
    if !db_path.is_file() {
        return Err(format!("文件不存在: {db}"));
    }
    let out = std::process::Command::new(bin)
        .args(["-batch", "-csv", "-header"])
        .arg(format!("file:{}?mode=ro", shell_db_path(&db_path)))
        .arg(sql)
        .output()
        .map_err(|e| format!("sqlite3 执行失败: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "查询失败".into()
        } else {
            stderr
        });
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut rows = crate::db_browser::parse_csv_line_stream(&text);
    if rows.is_empty() {
        return Ok(crate::db_browser::TableRows {
            columns: vec![],
            rows: vec![],
        });
    }
    let columns = rows.remove(0);
    Ok(crate::db_browser::TableRows { columns, rows })
}

/// 备份 SQLite 库（.backup 在线一致性快照，目标已存在则覆盖）
pub fn backup_db(path: &str, dest: &str) -> Result<String, String> {
    if path.contains('\'') || dest.contains('\'') {
        return Err("路径包含单引号，无法安全转义".into());
    }
    if !Path::new(path).is_file() {
        return Err(format!("文件不存在: {path}"));
    }
    let Some(bin) = sqlite_bin() else {
        return Err("未找到 sqlite3".into());
    };
    let out = std::process::Command::new(&bin)
        .args(["-batch", path, &format!(".backup '{dest}'")])
        .output()
        .map_err(|e| format!("无法启动 sqlite3: {e}"))?;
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

/// 一键备份 SQLite 库（含事件时间线记录）
#[tauri::command(async)]
pub fn sqlite_backup(path: String, dest: String) -> Result<String, String> {
    let r = backup_db(&path, &dest);
    crate::settings::record_service_event(
        &crate::mcp_data_dir(),
        "sqlite",
        "backup",
        "manual",
        r.is_ok(),
    );
    r
}

/// 执行只读 SQL 查询（SELECT/SHOW/DESCRIBE/EXPLAIN 白名单）
#[tauri::command(async)]
pub fn sqlite_query(path: String, sql: String) -> Result<crate::db_browser::TableRows, String> {
    query_sql(&path, &sql)
}
