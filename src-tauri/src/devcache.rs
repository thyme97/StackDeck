//! 开发缓存维护（M3）：npm/pnpm/yarn/pip/composer 缓存大小扫描与一键清理。
//! 大小 `du -sk`（BSD/macOS）；清理用各包管理器官方命令；二进制缺失 → 拒绝清理（目录可手动删）。

use std::path::PathBuf;

#[derive(Debug, Clone, serde::Serialize)]
pub struct CacheItem {
    pub name: String,
    /// 缓存目录绝对路径
    pub path: String,
    /// 目录是否存在
    pub exists: bool,
    /// `du -sk` 换算 MB（不存在/读不到 = 0）
    pub size_mb: u64,
}

/// 缓存项定义：名称、家目录相对路径、清理 bin、清理参数（各官方文档标准用法）
const SPECS: &[(&str, &str, &str, &[&str])] = &[
    ("npm", ".npm", "npm", &["cache", "clean", "--force"]),
    ("pnpm", "Library/pnpm/store", "pnpm", &["store", "prune"]),
    ("yarn", "Library/Caches/Yarn", "yarn", &["cache", "clean"]),
    ("pip", "Library/Caches/pip", "pip3", &["cache", "purge"]),
    (
        "composer",
        "Library/Caches/composer",
        "composer",
        &["clearcache", "--no-interaction"],
    ),
];

/// 解析 `du -sk` 输出首行 → KB（纯函数；异常输出 = 0）
pub fn parse_du_kb(out: &str) -> u64 {
    out.lines()
        .next()
        .and_then(|l| l.split('\t').next())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
}

fn scan() -> Vec<CacheItem> {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"));
    SPECS
        .iter()
        .map(|(name, rel, _, _)| {
            let dir = home.join(rel);
            let exists = dir.is_dir();
            let size_mb = if exists {
                std::process::Command::new("du")
                    .arg("-sk")
                    .arg(&dir)
                    .output()
                    .ok()
                    .filter(|o| o.status.success())
                    .map(|o| parse_du_kb(&String::from_utf8_lossy(&o.stdout)) / 1024)
                    .unwrap_or(0)
            } else {
                0
            };
            CacheItem {
                name: (*name).into(),
                path: dir.to_string_lossy().into_owned(),
                exists,
                size_mb,
            }
        })
        .collect()
}

/// 清理指定缓存（name 必须在 SPECS 内）；返回命令回显
pub fn clean(name: &str) -> Result<String, String> {
    let Some((_, _, bin, args)) = SPECS.iter().find(|(n, _, _, _)| *n == name) else {
        return Err(format!("未知缓存项: {name}"));
    };
    if crate::util::find_binary(bin, false).is_none() {
        return Err(format!("未找到 {bin}，无法清理（可直接手动删除缓存目录）"));
    }
    let out = std::process::Command::new(bin)
        .args(*args)
        .output()
        .map_err(|e| format!("执行失败: {e}"))?;
    let echo = format!("$ {} {}", bin, args.join(" "));
    if out.status.success() {
        Ok(format!("{echo}\n{}", String::from_utf8_lossy(&out.stdout).trim()))
    } else {
        Err(format!(
            "{echo}\n✕ {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

#[tauri::command(async)]
pub fn devcache_scan() -> Vec<CacheItem> {
    scan()
}

#[tauri::command(async)]
pub fn devcache_clean(name: String) -> Result<String, String> {
    clean(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_du_kb() {
        assert_eq!(parse_du_kb("1024\t/Users/x/.npm\n"), 1024);
        assert_eq!(parse_du_kb("0\t/private/var/empty\n"), 0);
        assert_eq!(parse_du_kb(""), 0);
        assert_eq!(parse_du_kb("abc\t/x\n"), 0);
    }

    #[test]
    fn test_specs_unique() {
        let mut names: Vec<&str> = SPECS.iter().map(|(n, _, _, _)| *n).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SPECS.len());
    }

    #[test]
    fn test_clean_unknown() {
        assert!(clean("nope").is_err());
    }
}
