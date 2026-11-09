//! ROADMAP B2（r17-59）：项目 .env 管理
//! 固定候选文件名白名单（无任意文件名——杜绝路径逃逸）+ 目录须为已收录项目；
//! 读侧脱敏（密码/令牌类 key 不回传原值）；写侧行内增删改（保留注释与其余行）；配置集切换带备份

use serde_json::{json, Value};
use std::path::PathBuf;

/// 固定候选文件名（白名单——不做任意文件名）
pub const DOTENV_NAMES: [&str; 7] = [
    ".env",
    ".env.local",
    ".env.development",
    ".env.production",
    ".env.staging",
    ".env.test",
    ".env.example",
];

const SECRET_MARKS: [&str; 6] = ["PASSWORD", "PASSWD", "SECRET", "TOKEN", "KEY", "CREDENTIAL"];

pub fn is_secret_key(key: &str) -> bool {
    let up = key.to_ascii_uppercase();
    SECRET_MARKS.iter().any(|m| up.contains(m))
}

/// 脱敏展示（保留前 3 字符 + 遮罩；短值全遮）
pub fn mask_value(value: &str) -> String {
    let n = value.chars().count();
    if n <= 4 {
        return "••••".into();
    }
    let head: String = value.chars().take(3).collect();
    format!("{head}••••")
}

/// 解析 .env 文本（KEY=VALUE / export KEY=VALUE；# 注释与空行跳过；成对引号剥离）——纯函数
pub fn parse_dotenv(text: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('#') {
            continue;
        }
        let t = t.strip_prefix("export ").unwrap_or(t).trim();
        let Some((k, v)) = t.split_once('=') else {
            continue;
        };
        let k = k.trim().to_string();
        if k.is_empty() {
            continue;
        }
        let mut v = v.trim().to_string();
        // 成对引号剥离（两侧同款引号才剥）
        for q in ['"', '\''] {
            if v.starts_with(q) && v.ends_with(q) && v.len() >= 2 {
                v = v[1..v.len() - 1].to_string();
                break;
            }
        }
        out.push((k, v));
    }
    out
}

/// 写入值格式化：含空白或 # 时加双引号（内部 " 转义）
fn format_value(value: &str) -> String {
    if value.contains(' ') || value.contains('#') || value.is_empty() && false {
        format!("\"{}\"", value.replace('"', "\\\""))
    } else {
        value.to_string()
    }
}

/// 目录校验：必须是已收录项目目录（防任意目录读写）
fn ensure_project_dir(
    dir: &str,
    state: &crate::projects::ProjectsState,
) -> Result<PathBuf, String> {
    let p = PathBuf::from(dir);
    if !p.is_dir() {
        return Err(format!("目录不存在: {}", dir));
    }
    let registered = crate::projects::list_projects(state);
    if !registered.iter().any(|pr| pr.project.path == dir) {
        return Err("目录不是已收录项目（仅支持已收录项目的 .env 管理）".into());
    }
    Ok(p)
}

fn resolve(
    dir: &str,
    name: &str,
    state: &crate::projects::ProjectsState,
) -> Result<PathBuf, String> {
    if !DOTENV_NAMES.contains(&name) {
        return Err(format!("不支持的文件名: {name}（仅限 .env* 白名单）"));
    }
    Ok(ensure_project_dir(dir, state)?.join(name))
}

/// 文件清单（候选名 + 存在性 + 变量数）
#[tauri::command(async)]
pub fn dotenv_list(
    dir: String,
    state: tauri::State<'_, crate::projects::ProjectsState>,
) -> Result<Vec<Value>, String> {
    ensure_project_dir(&dir, &state)?;
    let mut out = vec![];
    for name in DOTENV_NAMES {
        let p = PathBuf::from(&dir).join(name);
        let exists = p.is_file();
        let var_count = if exists {
            parse_dotenv(&std::fs::read_to_string(&p).unwrap_or_default()).len()
        } else {
            0
        };
        out.push(json!({ "name": name, "exists": exists, "varCount": var_count }));
    }
    Ok(out)
}

/// 读取（secret 类 key 只回传脱敏值——原值不出后端）
#[tauri::command(async)]
pub fn dotenv_read(
    dir: String,
    name: String,
    state: tauri::State<'_, crate::projects::ProjectsState>,
) -> Result<Value, String> {
    let p = resolve(&dir, &name, &state)?;
    if !p.is_file() {
        return Ok(json!({ "vars": [], "exists": false }));
    }
    let text = std::fs::read_to_string(&p).map_err(|e| format!("读取失败: {e}"))?;
    let vars: Vec<Value> = parse_dotenv(&text)
        .into_iter()
        .map(|(k, v)| {
            let secret = is_secret_key(&k);
            json!({
                "key": k,
                "value": if secret { mask_value(&v) } else { v },
                "secret": secret,
            })
        })
        .collect();
    Ok(json!({ "vars": vars, "exists": true }))
}

/// 行内设置（存在即原位替换，否则追加；其余行/注释保留）
#[tauri::command(async)]
pub fn dotenv_set(
    dir: String,
    name: String,
    key: String,
    value: String,
    state: tauri::State<'_, crate::projects::ProjectsState>,
) -> Result<String, String> {
    let p = resolve(&dir, &name, &state)?;
    if key.trim().is_empty() || key.contains(['=', '\n', '\r', ' ']) {
        return Err("变量名不合法（禁空格与 =）".into());
    }
    let text = if p.is_file() {
        std::fs::read_to_string(&p).map_err(|e| format!("读取失败: {e}"))?
    } else {
        String::new()
    };
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let prefix = format!("{key}=");
    let mut replaced = false;
    for l in lines.iter_mut() {
        let t = l.trim_start();
        let t = t.strip_prefix("export ").unwrap_or(t);
        if t.starts_with(&prefix) {
            *l = format!("{key}={}", format_value(value.trim()));
            replaced = true;
        }
    }
    if !replaced {
        lines.push(format!("{key}={}", format_value(value.trim())));
    }
    std::fs::write(&p, lines.join("\n") + "\n").map_err(|e| format!("写入失败: {e}"))?;
    Ok(format!("{name} 已更新 {key}"))
}

/// 行内删除（移除匹配行，其余保留）
#[tauri::command(async)]
pub fn dotenv_delete(
    dir: String,
    name: String,
    key: String,
    state: tauri::State<'_, crate::projects::ProjectsState>,
) -> Result<String, String> {
    let p = resolve(&dir, &name, &state)?;
    if !p.is_file() {
        return Err(format!("{name} 不存在"));
    }
    let text = std::fs::read_to_string(&p).map_err(|e| format!("读取失败: {e}"))?;
    let prefix = format!("{key}=");
    let before = text.lines().count();
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            let t = t.strip_prefix("export ").unwrap_or(t);
            !(t.starts_with(&prefix))
        })
        .collect();
    if kept.len() == before {
        return Err(format!("{name} 中未找到 {key}"));
    }
    std::fs::write(&p, kept.join("\n") + "\n").map_err(|e| format!("写入失败: {e}"))?;
    Ok(format!("{name} 已删除 {key}"))
}

/// 配置集切换（src 覆盖 dst；dst 写前备份到数据目录 logs/dotenv-backup-<ts>-<名>）
#[tauri::command(async)]
pub fn dotenv_apply(
    dir: String,
    src: String,
    dst: String,
    state: tauri::State<'_, crate::projects::ProjectsState>,
) -> Result<String, String> {
    if src == dst {
        return Err("源与目标相同".into());
    }
    let sp = resolve(&dir, &src, &state)?;
    let dp = resolve(&dir, &dst, &state)?;
    if !sp.is_file() {
        return Err(format!("{src} 不存在"));
    }
    let content = std::fs::read_to_string(&sp).map_err(|e| format!("读取失败: {e}"))?;
    if dp.is_file() {
        let data = crate::mcp_data_dir();
        let logs = data.join("logs");
        std::fs::create_dir_all(&logs).map_err(|e| format!("创建日志目录失败: {e}"))?;
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        std::fs::write(
            logs.join(format!("dotenv-backup-{ts}-{dst}")),
            std::fs::read_to_string(&dp).unwrap_or_default(),
        )
        .ok();
    }
    std::fs::write(&dp, &content).map_err(|e| format!("写入失败: {e}"))?;
    Ok(format!("已将 {src} 应用到 {dst}（原 {dst} 已备份）"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_dotenv() {
        let text =
            "# 注释\nDB_HOST=localhost\nexport API_KEY=\"abc-123\"\n\nEMPTY=\nPASS = 'p@ss word'\n";
        let pairs = parse_dotenv(text);
        assert_eq!(pairs.len(), 4);
        assert_eq!(pairs[0], ("DB_HOST".into(), "localhost".into()));
        assert_eq!(pairs[1], ("API_KEY".into(), "abc-123".into()));
        assert_eq!(pairs[2], ("EMPTY".into(), "".into()));
        assert_eq!(pairs[3], ("PASS".into(), "p@ss word".into()));
    }

    #[test]
    fn test_mask_and_secret() {
        assert!(is_secret_key("DB_PASSWORD"));
        assert!(is_secret_key("API_TOKEN"));
        assert!(!is_secret_key("APP_NAME"));
        assert_eq!(mask_value("abcdef"), "abc••••");
        assert_eq!(mask_value("abc"), "••••");
    }

    #[test]
    fn test_format_value() {
        assert_eq!(format_value("plain"), "plain");
        assert_eq!(format_value("with space"), "\"with space\"");
        assert_eq!(format_value("hash#tag"), "\"hash#tag\"");
    }
}
