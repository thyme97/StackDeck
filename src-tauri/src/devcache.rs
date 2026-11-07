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

/// 缓存项定义：名称、家目录相对路径（经 rel_path 平台分支）、清理 bin、清理参数（各官方文档标准用法）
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

/// WIN-DEVCACHE：家目录相对路径平台分支——Windows 缓存标准落点在 %LOCALAPPDATA%
/// （npm v7+ / pnpm / Yarn / pip / Composer 官方默认），mac 保持原相对路径。
/// r17 实测后如与真实落点有偏差按报告调整。
fn rel_path(rel: &str) -> String {
    rel_path_for(cfg!(windows), rel)
}

/// 纯函数版（测试双分支；is_win=true 即 Windows 视角）
fn rel_path_for(is_win: bool, rel: &str) -> String {
    if is_win {
        match rel {
            ".npm" => "AppData/Local/npm-cache".into(),
            "Library/pnpm/store" => "AppData/Local/pnpm/store".into(),
            "Library/Caches/Yarn" => "AppData/Local/Yarn/Cache".into(),
            "Library/Caches/pip" => "AppData/Local/pip/cache".into(),
            "Library/Caches/composer" => "AppData/Local/Composer".into(),
            other => other.into(),
        }
    } else {
        rel.into()
    }
}

/// 解析 `du -sk` 输出首行 → KB（纯函数；异常输出 = 0）
#[cfg_attr(target_os = "windows", allow(dead_code))]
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
            let dir = home.join(rel_path(rel));
            let exists = dir.is_dir();
            let size_mb = if exists {
                #[cfg(windows)]
                {
                    // Windows 无 du——std 递归求和（跳过无权限项；npm 缓存几万小文件约秒级）
                    dir_size_mb(&dir)
                }
                #[cfg(not(windows))]
                {
                    std::process::Command::new("du")
                        .arg("-sk")
                        .arg(&dir)
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                        .map(|o| parse_du_kb(&String::from_utf8_lossy(&o.stdout)) / 1024)
                        .unwrap_or(0)
                }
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

/// WIN-DEVCACHE：目录字节数递归求和 → MB（无外部依赖，Windows 无 du 的替代）
#[cfg(windows)]
fn dir_size_mb(dir: &std::path::Path) -> u64 {
    fn walk(d: &std::path::Path, acc: &mut u64) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let p = e.path();
            if ft.is_dir() {
                walk(&p, acc);
            } else if let Ok(md) = e.metadata() {
                *acc += md.len();
            }
        }
    }
    let mut bytes = 0u64;
    walk(dir, &mut bytes);
    bytes / (1024 * 1024)
}

/// 清理指定缓存（name 必须在 SPECS 内）；返回命令回显
pub fn clean(name: &str) -> Result<String, String> {
    let Some((_, _, bin, args)) = SPECS.iter().find(|(n, _, _, _)| *n == name) else {
        return Err(format!("未知缓存项: {name}"));
    };
    if crate::util::find_binary(bin, false).is_none() {
        return Err(format!("未找到 {bin}，无法清理（可直接手动删除缓存目录）"));
    }
    // Windows 的 npm/pnpm/yarn/composer 落点是 .cmd——必须经 cmd /C（PATH 解析）执行
    #[cfg(windows)]
    let out = std::process::Command::new("cmd")
        .arg("/C")
        .arg(bin)
        .args(*args)
        .output()
        .map_err(|e| format!("执行失败: {e}"))?;
    #[cfg(not(windows))]
    let out = std::process::Command::new(bin)
        .args(*args)
        .output()
        .map_err(|e| format!("执行失败: {e}"))?;
    let echo = format!("$ {} {}", bin, args.join(" "));
    if out.status.success() {
        Ok(format!(
            "{echo}\n{}",
            String::from_utf8_lossy(&out.stdout).trim()
        ))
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
    fn test_rel_path_platform() {
        // mac：原样返回；Windows：全部映射到 %LOCALAPPDATA% 布局且不含空/重复
        for (_, rel, _, _) in SPECS {
            assert_eq!(rel_path_for(false, rel), *rel);
            let win = rel_path_for(true, rel);
            assert!(win.starts_with("AppData/Local/"), "{rel} → {win}");
        }
        assert_eq!(rel_path_for(true, ".npm"), "AppData/Local/npm-cache");
        assert_eq!(
            rel_path_for(true, "Library/Caches/pip"),
            "AppData/Local/pip/cache"
        );
        // 未知 rel 透传（宽容兜底）
        assert_eq!(rel_path_for(true, "custom/dir"), "custom/dir");
    }

    #[test]
    fn test_clean_unknown() {
        assert!(clean("nope").is_err());
    }
}
