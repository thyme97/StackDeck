//! MongoDB 浏览器（B3，只读）：mongosh 子进程 EJSON 查询。
//! 输出约定：script 内 `print('###' + JSON.stringify(...))`，解析按 ### 前缀切行，
//! 规避 mongosh --quiet 仍可能输出的日志行；无 mongosh 时友好报错。

use crate::util::{find_binary, run_capture};

fn mongosh_bin() -> Option<String> {
    find_binary("mongosh", false).map(|p| p.to_string_lossy().into_owned())
}

fn run_mongosh(port: u16, script: &str) -> Result<String, String> {
    let Some(bin) = mongosh_bin() else {
        return Err("未找到 mongosh（brew install mongosh）".into());
    };
    let out = run_capture(
        &bin,
        &[
            "--quiet",
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--eval",
            script,
        ],
    )
    .map_err(|e| format!("mongosh 启动失败: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(if err.trim().is_empty() {
            "查询失败".into()
        } else {
            err.trim().to_string()
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// 从 mongosh 输出提取 "###" 前缀后的 JSON（纯函数：无标记返回 Err）
pub fn extract_json_line(text: &str) -> Result<&str, String> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("###"))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "mongosh 输出无结果标记".into())
}

/// 文档列表 → 表格（列 = 键并集，单元格 = 标量直显/对象数组 stringify；纯函数）
pub fn docs_to_table(docs: &[serde_json::Value]) -> crate::db_browser::TableRows {
    let mut columns: Vec<String> = vec![];
    for d in docs {
        if let Some(obj) = d.as_object() {
            for k in obj.keys() {
                if !columns.iter().any(|c| c == k) {
                    columns.push(k.clone());
                }
            }
        }
    }
    let rows = docs
        .iter()
        .map(|d| {
            columns
                .iter()
                .map(|c| match d.get(c) {
                    None | Some(serde_json::Value::Null) => String::new(),
                    Some(serde_json::Value::String(s)) => s.clone(),
                    Some(other) => other.to_string(),
                })
                .collect::<Vec<String>>()
        })
        .collect();
    crate::db_browser::TableRows { columns, rows }
}

/// 库列表
pub fn list_dbs(port: u16) -> Result<Vec<String>, String> {
    let out = run_mongosh(
        port,
        r##"print('###' + JSON.stringify(db.adminCommand({listDatabases: 1}).databases.map(d => d.name)))"##,
    )?;
    let json = extract_json_line(&out)?;
    serde_json::from_str(json).map_err(|e| format!("解析失败: {e}"))
}

/// 集合列表
pub fn list_collections(port: u16, db: &str) -> Result<Vec<String>, String> {
    if !crate::db::valid_db_name(db) {
        return Err(format!("非法库名: {db}"));
    }
    let out = run_mongosh(
        port,
        &format!(
            r##"print('###' + JSON.stringify(db.getSiblingDB("{db}").getCollectionNames()))"##
        ),
    )?;
    let json = extract_json_line(&out)?;
    serde_json::from_str(json).map_err(|e| format!("解析失败: {e}"))
}

/// 集合文档数
pub fn collection_count(port: u16, db: &str, coll: &str) -> Result<u64, String> {
    if !crate::db::valid_db_name(db) {
        return Err(format!("非法库名: {db}"));
    }
    let out = run_mongosh(
        port,
        &format!(
            r##"print('###' + JSON.stringify(db.getSiblingDB("{db}").getCollection("{coll}").countDocuments()))"##
        ),
    )?;
    let json = extract_json_line(&out)?;
    json.parse::<u64>().map_err(|e| format!("解析失败: {e}"))
}

/// 文档分页（只读 find）
pub fn collection_docs(
    port: u16,
    db: &str,
    coll: &str,
    limit: u32,
    offset: u32,
) -> Result<crate::db_browser::TableRows, String> {
    if !crate::db::valid_db_name(db) {
        return Err(format!("非法库名: {db}"));
    }
    let limit = limit.clamp(1, 200);
    let out = run_mongosh(
        port,
        &format!(
            r##"print('###' + JSON.stringify(db.getSiblingDB("{db}").getCollection("{coll}").find().skip({offset}).limit({limit}).toArray()))"##
        ),
    )?;
    let json = extract_json_line(&out)?;
    let docs: Vec<serde_json::Value> =
        serde_json::from_str(json).map_err(|e| format!("解析失败: {e}"))?;
    Ok(docs_to_table(&docs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_json_line() {
        let text = "Current Mongosh Log id:    1\n### [\"admin\",\"myapp\"]\n";
        assert_eq!(extract_json_line(text).unwrap(), "[\"admin\",\"myapp\"]");
        assert!(extract_json_line("no marker").is_err());
        assert!(extract_json_line("###").is_err());
    }

    #[test]
    fn test_docs_to_table() {
        let docs = vec![
            serde_json::json!({"_id": {"$oid": "abc"}, "name": "Alice", "score": 90}),
            serde_json::json!({"name": "Bob", "tags": ["x", "y"]}),
        ];
        let t = docs_to_table(&docs);
        assert_eq!(t.columns, vec!["_id", "name", "score", "tags"]);
        assert_eq!(t.rows[0], vec!["{\"$oid\":\"abc\"}", "Alice", "90", ""]);
        assert_eq!(t.rows[1], vec!["", "Bob", "", "[\"x\",\"y\"]"]);
        let t = docs_to_table(&[]);
        assert!(t.columns.is_empty() && t.rows.is_empty());
    }

    // 真机 e2e（需本机 mongosh + mongodb）：cargo test -- --ignored
    #[test]
    #[ignore]
    fn test_mongosh_real() {
        let dbs = list_dbs(27017).unwrap();
        assert!(!dbs.is_empty());
    }
}

#[tauri::command(async)]
pub fn mongo_dbs(port: u16) -> Result<Vec<String>, String> {
    list_dbs(port)
}

#[tauri::command(async)]
pub fn mongo_collections(port: u16, name: String) -> Result<Vec<String>, String> {
    list_collections(port, &name)
}

#[tauri::command(async)]
pub fn mongo_count(port: u16, name: String, collection: String) -> Result<u64, String> {
    collection_count(port, &name, &collection)
}

#[tauri::command(async)]
pub fn mongo_docs(
    port: u16,
    name: String,
    collection: String,
    limit: u32,
    offset: u32,
) -> Result<crate::db_browser::TableRows, String> {
    collection_docs(port, &name, &collection, limit, offset)
}
