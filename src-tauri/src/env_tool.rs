//! .env 文件编辑器（P2，Laravel Herd / 日常工作流）。
//!
//! 设计：
//! - 解析/更新是纯函数（保留注释与原始顺序，round-trip 可测）
//! - 保存走备份写入：`<path>.stackdeck-bak` 后覆盖原文件
//! - 值中原样保留引号前缀/后缀（不改写用户的引号风格），只替换值本身

/// 一行 .env：键值 / 注释 / 空行
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvEntry {
    pub kind: String, // entry | comment | blank
    pub key: String,
    pub value: String,
    /// entry 行行尾注释（不含引号内 #）
    pub comment: Option<String>,
    /// 键名疑似敏感（PASSWORD/SECRET/TOKEN/KEY…，前端默认掩码）
    #[serde(default)]
    pub secret: bool,
}

/// 解析一行（纯函数）：返回 (kind, key, value, 行尾注释)
pub fn parse_line(raw: &str) -> EnvEntry {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return EnvEntry {
            kind: "blank".into(),
            key: String::new(),
            value: String::new(),
            comment: None,
            secret: false,
        };
    }
    if trimmed.starts_with('#') {
        return EnvEntry {
            kind: "comment".into(),
            key: String::new(),
            value: trimmed.to_string(),
            comment: None,
            secret: false,
        };
    }
    // 去掉可选 export 前缀
    let body = trimmed.strip_prefix("export ").unwrap_or(trimmed);
    let Some(eq) = body.find('=') else {
        // 无 = 的行按注释处理（异常行原样保留）
        return EnvEntry {
            kind: "comment".into(),
            key: String::new(),
            value: trimmed.to_string(),
            comment: None,
            secret: false,
        };
    };
    let key = body[..eq].trim().to_string();
    let secret = is_secret_key(&key);
    let rest = body[eq + 1..].trim();
    // 行尾注释：# 在引号之外（简单策略：值本身含 # 且被引号包裹时不算注释）
    let (value, comment) = split_inline_comment(rest);
    EnvEntry {
        kind: "entry".into(),
        key,
        value,
        comment,
        secret,
    }
}

/// 值 + 行尾注释拆分（引号内的 # 不是注释）
fn split_inline_comment(rest: &str) -> (String, Option<String>) {
    let bytes = rest.as_bytes();
    let mut in_quote: Option<u8> = None;
    for (i, &c) in bytes.iter().enumerate() {
        match in_quote {
            Some(q) if c == q => in_quote = None,
            Some(_) => {}
            None if c == b'"' || c == b'\'' => in_quote = Some(c),
            None if c == b'#' => {
                let v = rest[..i].trim().to_string();
                let cmt = rest[i..].trim().to_string();
                return (v, Some(cmt));
            }
            None => {}
        }
    }
    (rest.trim().to_string(), None)
}

/// 解析整个 .env 内容
pub fn parse_env(content: &str) -> Vec<EnvEntry> {
    content.lines().map(parse_line).collect()
}

/// 用 (key → new_value) 更新内容（纯函数）：保留其余行原样（含注释/空行/顺序），
/// 键不存在时忽略（新增走 append_entries）
pub fn update_values(content: &str, updates: &[(String, String)]) -> String {
    if updates.is_empty() {
        return content.to_string();
    }
    let mut out = String::with_capacity(content.len() + 64);
    for line in content.lines() {
        let e = parse_line(line);
        if e.kind == "entry" {
            if let Some((_, v)) = updates.iter().find(|(k, _)| *k == e.key) {
                let inline = e
                    .comment
                    .as_ref()
                    .map(|c| format!(" {c}"))
                    .unwrap_or_default();
                out.push_str(&format!("{}={}{}\n", e.key, v, inline));
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    // 原文件不以换行结尾时不追加
    if !content.is_empty() && !content.ends_with('\n') {
        out.pop();
    }
    out
}

/// 追加新键值（纯函数）：文件已有同名键则跳过；自动补前导空行
pub fn append_entries(content: &str, new: &[(String, String)]) -> String {
    let mut out = content.to_string();
    let existing: std::collections::HashSet<String> = content
        .lines()
        .filter_map(|l| {
            let e = parse_line(l);
            (e.kind == "entry").then_some(e.key)
        })
        .collect();
    for (k, v) in new {
        if existing.contains(k.as_str()) {
            continue;
        }
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if out.ends_with("\n\n") {
            // 已有空行不再加
        } else if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!("{k}={v}\n"));
    }
    out
}

/// 键是否疑似敏感（前端默认掩码提示同一套规则）
pub fn is_secret_key(key: &str) -> bool {
    let u = key.to_uppercase();
    [
        "PASSWORD",
        "SECRET",
        "TOKEN",
        "API_KEY",
        "APP_KEY",
        "PRIVATE",
        "CREDENTIAL",
    ]
    .iter()
    .any(|w| u.contains(w))
}

fn write_with_backup(path: &str, content: &str) -> Result<(), String> {
    let p = std::path::Path::new(path);
    if !p.is_file() {
        return Err(format!("文件不存在: {path}"));
    }
    let bak = p.with_file_name(format!(
        "{}.stackdeck-bak",
        p.file_name().unwrap_or_default().to_string_lossy()
    ));
    std::fs::copy(p, &bak).map_err(|e| format!("备份失败: {e}"))?;
    std::fs::write(p, content).map_err(|e| format!("写入失败: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_line() {
        let e = parse_line("DB_HOST=localhost");
        assert_eq!(e.kind, "entry");
        assert_eq!(e.key, "DB_HOST");
        assert_eq!(e.value, "localhost");
        assert!(!e.secret);
        assert!(parse_line("DB_PASSWORD=x").secret);
        let e = parse_line("KEY=\"v a l\" # note");
        assert_eq!(e.value, "\"v a l\"");
        assert_eq!(e.comment.as_deref(), Some("# note"));
        let e = parse_line("URL=http://x/#frag");
        assert_eq!(e.value, "http://x/"); // 引号外 # 按注释拆（URL 场景建议加引号，规则从简）
        let e = parse_line("URL=\"http://x/#frag\"");
        assert_eq!(e.value, "\"http://x/#frag\""); // 引号内 # 保留
        assert_eq!(parse_line("# c").kind, "comment");
        assert_eq!(parse_line("").kind, "blank");
        let e = parse_line("export PATH=/bin");
        assert_eq!(e.key, "PATH");
        assert_eq!(e.value, "/bin");
    }

    #[test]
    fn test_update_preserves_comments_and_order() {
        let src = "# db\nHOST=127.0.0.1\n\n# api\nTOKEN=abc # rotate\n";
        let out = update_values(src, &[("TOKEN".into(), "xyz".into())]);
        assert!(
            out.contains("# db\nHOST=127.0.0.1\n\n# api\nTOKEN=xyz # rotate\n"),
            "{out}"
        );
        // 原样往返：无关内容不变
        let out2 = update_values(src, &[("NOPE".into(), "1".into())]);
        assert_eq!(out2, src);
        // 尾行无换行
        let out3 = update_values("A=1\nB=2", &[("B".into(), "3".into())]);
        assert_eq!(out3, "A=1\nB=3");
    }

    #[test]
    fn test_append_entries() {
        let out = append_entries(
            "A=1\n",
            &[("A".into(), "9".into()), ("B".into(), "2".into())],
        );
        assert!(out.contains("A=1\n\nB=2\n"), "{out}");
        assert!(!out.contains("A=9"));
        let out2 = append_entries("", &[("K".into(), "v".into())]);
        assert_eq!(out2, "K=v\n");
    }

    #[test]
    fn test_is_secret_key() {
        assert!(is_secret_key("DB_PASSWORD"));
        assert!(is_secret_key("APP_KEY"));
        assert!(is_secret_key("GITHUB_TOKEN"));
        assert!(!is_secret_key("DB_HOST"));
    }

    #[test]
    fn test_real_file_roundtrip() {
        let dir = std::env::temp_dir().join(format!("stackdeck-env-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join(".env");
        std::fs::write(&p, "A=1\n# keep\nB=2\n").unwrap();
        let path = p.to_string_lossy().into_owned();
        let content = std::fs::read_to_string(&path).unwrap();
        let updated = update_values(&content, &[("B".into(), "three".into())]);
        write_with_backup(&path, &updated).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "A=1\n# keep\nB=three\n"
        );
        assert!(dir.join(".env.stackdeck-bak").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tauri::command(async)]
pub fn env_parse_text(content: String) -> Vec<EnvEntry> {
    parse_env(&content)
}

#[tauri::command(async)]
pub fn env_file_save(
    path: String,
    updates: Vec<(String, String)>,
    append: Vec<(String, String)>,
) -> Result<String, String> {
    let content = std::fs::read_to_string(&path).map_err(|e| format!("读取失败: {e}"))?;
    let mut out = update_values(&content, &updates);
    out = append_entries(&out, &append);
    // 内容无变化也不落盘（避免无谓备份）
    if out == content {
        return Ok(out);
    }
    write_with_backup(&path, &out)?;
    Ok(out)
}
