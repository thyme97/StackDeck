//! 磁盘缓存/大文件扫描（F11）：开发者缓存目录聚合 + 大文件 Top N。
//! 只读浏览（复制路径 / Finder 显示），不做删除。条目与深度上限防卡顿。

#[derive(Debug, Clone, serde::Serialize)]
pub struct DirEntryInfo {
    pub path: String,
    pub class: String, // caches | logs | brew | npm | xcode | simulator
    pub size: u64,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BigFile {
    pub path: String,
    pub size: u64,
    pub class: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskOverview {
    pub dirs: Vec<DirEntryInfo>,
    pub top_files: Vec<BigFile>,
}

const MAX_ENTRIES: usize = 60_000;
const MAX_DEPTH: u32 = 6;
const TOP_N: usize = 30;

/// 候选目录（class 标签 + 展示名）
pub fn candidate_dirs() -> Vec<(String, &'static str)> {
    let home = std::env::var("HOME").unwrap_or_default();
    vec![
        ("~/Library/Caches", "caches"),
        ("~/Library/Logs", "logs"),
        ("~/.npm", "npm"),
        ("~/Library/Developer/Xcode/DerivedData", "xcode"),
        ("~/Library/Developer/CoreSimulator/Caches", "simulator"),
    ]
    .into_iter()
    .map(|(p, c)| (p.replacen('~', &home, 1), c))
    .collect()
}

/// 递归统计：返回 (size, truncated, 大文件收集器)；条目超限即截断
fn walk(
    dir: &std::path::Path,
    class: &str,
    depth: u32,
    entries: &mut usize,
    top: &mut Vec<BigFile>,
) -> (u64, bool) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (0, false);
    };
    let mut total = 0u64;
    let mut truncated = false;
    for e in rd.flatten() {
        *entries += 1;
        if *entries > MAX_ENTRIES || depth > MAX_DEPTH {
            truncated = true;
            break;
        }
        let Ok(md) = e.metadata() else { continue };
        if md.is_dir() {
            if !e.file_type().map(|t| !t.is_symlink()).unwrap_or(false) {
                continue;
            }
            let (sz, tr) = walk(&e.path(), class, depth + 1, entries, top);
            total += sz;
            truncated |= tr;
        } else if md.is_file() {
            total += md.len();
            if md.len() > 50 * 1024 * 1024 {
                top.push(BigFile {
                    path: e.path().to_string_lossy().into_owned(),
                    size: md.len(),
                    class: class.to_string(),
                });
            }
        }
    }
    (total, truncated)
}

/// 归并各目录 top 列表并截取全局 Top N（纯函数）
pub fn merge_top(mut lists: Vec<BigFile>, n: usize) -> Vec<BigFile> {
    lists.sort_by(|a, b| b.size.cmp(&a.size).then(a.path.cmp(&b.path)));
    lists.truncate(n);
    lists
}

/// 全量概览（一次点击后台算完）
pub fn overview() -> DiskOverview {
    let mut dirs = vec![];
    let mut all_top = vec![];
    for (path, class) in candidate_dirs() {
        let p = std::path::PathBuf::from(&path);
        if !p.is_dir() {
            continue;
        }
        let mut entries = 0usize;
        let mut top = vec![];
        let (size, truncated) = walk(&p, class, 0, &mut entries, &mut top);
        all_top.extend(top);
        dirs.push(DirEntryInfo {
            path,
            class: class.to_string(),
            size,
            truncated,
        });
    }
    DiskOverview {
        dirs,
        top_files: merge_top(all_top, TOP_N),
    }
}

// ---------- 安全清理（F12）：移到废纸篓 ----------

/// 路径白名单校验（纯函数）：必须在候选缓存目录之内（且不是目录本身）
pub fn is_under_candidates(path: &str) -> bool {
    candidate_dirs()
        .iter()
        .any(|(root, _)| path != *root && path.starts_with(&format!("{root}/")))
}

/// osascript 移到废纸篓脚本（纯函数，可断言）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn trash_script(path: &str) -> String {
    format!("tell application \"Finder\" to delete POSIX file \"{path}\"")
}

/// WIN-TRASH：回收站脚本（Microsoft.VisualBasic SendToRecycleBin；纯函数 mac 可测）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_win_trash_script(path: &str) -> String {
    // 单引号包路径防 PS 解析歧义；路径内单引号按 PS 规则翻倍（char::from(39) 规避字面量转义）
    let p = path.replace(char::from(39), "''");
    format!(
        "Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory('{}', 'OnlyErrorDialogs', 'SendToRecycleBin')",
        p
    )
}

/// WIN-TRASH：单路径移入废纸篓/回收站（mac=osascript Finder / win=PowerShell 回收站）
fn trash_one(path: &str) -> std::io::Result<std::process::Output> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &build_win_trash_script(path)])
            .output()
    }
    #[cfg(not(target_os = "windows"))]
    {
        crate::util::run_capture("/usr/bin/osascript", &["-e", &trash_script(path)])
    }
}

/// 多选移到废纸篓：逐个执行，返回 (成功释放字节, 失败路径)
#[tauri::command(async)]
pub fn disk_trash(paths: Vec<String>) -> Result<(u64, Vec<String>), String> {
    let mut freed = 0u64;
    let mut failed = vec![];
    for p in &paths {
        if !is_under_candidates(p) {
            failed.push(format!("{p}（不在缓存白名单内）"));
            continue;
        }
        let meta = std::fs::metadata(p)
            .map(|m| {
                if m.is_dir() {
                    crate::diagnostics::dir_size(&std::path::PathBuf::from(p))
                } else {
                    m.len()
                }
            })
            .unwrap_or(0);
        let out = trash_one(p).map_err(|e| format!("执行失败: {e}"))?;
        if out.status.success() {
            freed += meta;
        } else {
            failed.push(format!(
                "{p}（{}）",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
    }
    Ok((freed, failed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_win_trash_script() {
        let s = build_win_trash_script("C:\\Temp\\cache");
        assert!(s.contains("DeleteDirectory('C:\\Temp\\cache'"), "{s}");
        assert!(s.contains("SendToRecycleBin"));
        let q = build_win_trash_script("C:\\it's");
        assert!(q.contains("it''s"), "{q}");
    }

    #[test]
    fn test_trash_whitelist() {
        let (root, _) = candidate_dirs()[0].clone();
        assert!(is_under_candidates(&format!(
            "{root}/Homebrew/api/x.tar.gz"
        )));
        assert!(!is_under_candidates(&root)); // 目录本身
        assert!(!is_under_candidates("/etc/passwd"));
        assert!(!is_under_candidates(&format!("{}-evil/x", root))); // 前缀相近不同目录
        let script = trash_script("/a b/x.tar.gz");
        assert!(script.contains("Finder") && script.contains("/a b/x.tar.gz"));
    }

    #[test]
    fn test_merge_top() {
        let a = BigFile {
            path: "/a".into(),
            size: 100,
            class: "caches".into(),
        };
        let b = BigFile {
            path: "/b".into(),
            size: 300,
            class: "logs".into(),
        };
        let c = BigFile {
            path: "/c".into(),
            size: 200,
            class: "npm".into(),
        };
        let top = merge_top(vec![a.clone(), b.clone(), c.clone()], 2);
        assert_eq!(top.len(), 2);
        assert_eq!(top[0].path, "/b");
        assert_eq!(top[1].path, "/c");
        // 空列表
        assert!(merge_top(vec![], 5).is_empty());
        // n 大于长度
        assert_eq!(merge_top(vec![a], 5).len(), 1);
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn test_candidate_dirs_absolute() {
        let dirs = candidate_dirs();
        assert!(!dirs.is_empty());
        // ~/Library/Caches 排第一且为绝对路径
        assert!(dirs[0].0.starts_with('/'));
        assert!(dirs[0].0.ends_with("Library/Caches"));
        assert_eq!(dirs[0].1, "caches");
        // 无 "~" 残留
        assert!(dirs.iter().all(|(p, _)| !p.contains('~')));
    }
}

#[tauri::command(async)]
pub fn disk_overview() -> DiskOverview {
    overview()
}
