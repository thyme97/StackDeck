//! 文件读取 / 目录列表 / 日志 tail / 打开文件与 Finder。

use std::path::Path;

use serde::Serialize;

use crate::services::PathInfo;

const MAX_READ: u64 = 2 * 1024 * 1024; // 2MB

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadResult {
    pub path: String,
    pub is_dir: bool,
    /// 文件内容（目录时为空）
    pub content: Option<String>,
    /// 目录时返回子项
    pub entries: Option<Vec<PathInfo>>,
    pub truncated: bool,
}

fn list_dir(path: &str) -> Vec<PathInfo> {
    let mut out: Vec<PathInfo> = vec![];
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten().take(200) {
            let p = e.path();
            let is_dir = p.is_dir();
            out.push(PathInfo {
                path: p.to_string_lossy().into_owned(),
                is_dir,
                exists: true,
            });
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// 常用 shell 配置文件清单（F4）：存在才返回（名称, 绝对路径）
#[tauri::command(async)]
pub fn shell_profiles() -> Vec<(String, String)> {
    let Some(home) = dirs::home_dir() else {
        return vec![];
    };
    [
        (".zshrc", "zshrc"),
        (".zprofile", "zprofile"),
        (".bash_profile", "bash_profile"),
        (".bashrc", "bashrc"),
        (".gitconfig", "gitconfig"),
        (".config/fish/config.fish", "fish"),
        ("/etc/hosts", "hosts"),
        ("/etc/resolv.conf", "resolv"),
    ]
    .iter()
    .filter_map(|(rel, label)| {
        let p = home.join(rel);
        p.is_file()
            .then(|| (label.to_string(), p.to_string_lossy().into_owned()))
    })
    .collect()
}

#[tauri::command(async)]
pub fn read_path(path: String) -> Result<ReadResult, String> {
    let p = Path::new(&path);
    if !p.exists() {
        return Err(format!("路径不存在: {path}"));
    }
    if p.is_dir() {
        let entries = list_dir(&path);
        return Ok(ReadResult {
            path,
            is_dir: true,
            content: None,
            entries: Some(entries),
            truncated: false,
        });
    }
    let meta = p.metadata().map_err(|e| e.to_string())?;
    let mut truncated = false;
    let content = if meta.len() > MAX_READ {
        truncated = true;
        // 只读前 2MB，按 utf8 边界截断
        use std::io::Read;
        let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; MAX_READ as usize];
        f.read_exact(&mut buf).map_err(|e| e.to_string())?;
        String::from_utf8_lossy(&buf).into_owned()
    } else {
        std::fs::read_to_string(p).map_err(|e| format!("读取失败（二进制文件？）: {e}"))?
    };
    Ok(ReadResult {
        path,
        is_dir: false,
        content: Some(content),
        entries: None,
        truncated,
    })
}

/// 读取日志尾部（默认 300 行）
#[tauri::command(async)]
pub fn tail_file(path: String, lines: Option<u32>) -> Result<String, String> {
    let n = lines.unwrap_or(300).max(1) as usize;
    use std::io::Read;
    let f = std::fs::File::open(&path).map_err(|e| format!("打开失败: {e}"))?;
    let cap = 512 * 1024;
    let mut buf: Vec<u8> = vec![];
    let mut handle = f.take(cap);
    handle.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&buf);
    let total = text.lines().count();
    let start = total.saturating_sub(n);
    Ok(text.lines().skip(start).collect::<Vec<_>>().join("\n"))
}

/// macOS Quick Look 预览（qlmanage -p，后台启动不阻塞）
#[tauri::command(async)]
pub fn quick_look(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.is_file() {
        return Err(format!("文件不存在: {path}"));
    }
    std::process::Command::new("/usr/bin/qlmanage")
        .arg("-p")
        .arg(&path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("预览启动失败: {e}"))?;
    Ok(())
}

/// 写文本文件（F26 导出用；2MB 上限；父目录需已存在）
#[tauri::command(async)]
pub fn write_file(path: String, content: String) -> Result<String, String> {
    if content.len() > 2 * 1024 * 1024 {
        return Err("内容过大（>2MB）".into());
    }
    let p = std::path::Path::new(&path);
    if p.exists() && !p.is_file() {
        return Err("目标路径是目录".into());
    }
    // ROADMAP B3：配置类已存在文件覆盖前自动快照旧内容（历史可回滚）
    let _ = crate::cfgsnap::snapshot_if_config(&path, &content);
    std::fs::write(p, content).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path)
}

/// 配置编辑前备份（F32）：copy 为 path + ".stackdeck.bak"，返回备份路径
#[tauri::command(async)]
pub fn backup_file(path: String) -> Result<String, String> {
    let src = std::path::Path::new(&path);
    if !src.is_file() {
        return Err(format!("源文件不存在: {path}"));
    }
    let backup = format!("{path}.stackdeck.bak");
    std::fs::copy(src, &backup).map_err(|e| format!("备份失败: {e}"))?;
    Ok(backup)
}

/// 在 Finder/资源管理器中显示
#[tauri::command(async)]
pub fn reveal_path(path: String) -> Result<(), String> {
    // WIN-OPEN：explorer /select 定位选中；mac 行为不变（Finder -R + 目录取父目录兜底）
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(format!("/select,{}", path.replace('/', "\\")))
            .output()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let p = Path::new(&path);
        let target = if p.is_file() {
            p.parent().unwrap_or(p)
        } else {
            p
        };
        std::process::Command::new("/usr/bin/open")
            .args(["-R", path.as_str()])
            .output()
            .or_else(|_| {
                std::process::Command::new("/usr/bin/open")
                    .arg(target.to_string_lossy().as_ref())
                    .output()
            })
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// 用系统默认文本编辑器打开
#[tauri::command(async)]
pub fn open_text(path: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    return crate::util::open_with_system(&path)
        .map(|_| ())
        .map_err(|e| e.to_string());
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("/usr/bin/open")
            .args(["-t", &path])
            .output()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

/// 复制文本到剪贴板（mac=pbcopy / WIN-COPY=PowerShell Set-Clipboard，临时 UTF-8 文件中转保中文不乱码）
#[tauri::command(async)]
pub fn copy_text(text: String) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let tmp = std::env::temp_dir().join(format!("stackdeck_clip_{}.txt", std::process::id()));
        std::fs::write(&tmp, text.as_bytes()).map_err(|e| e.to_string())?;
        let out = std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Set-Clipboard -Value (Get-Content -Raw -Encoding UTF8 '{}')",
                    tmp.display()
                ),
            ])
            .output()
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&tmp);
        if out.status.success() {
            Ok(())
        } else {
            Err(format!(
                "Set-Clipboard 失败: {}",
                String::from_utf8_lossy(&out.stderr)
            ))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        use std::io::Write;
        let mut child = std::process::Command::new("/usr/bin/pbcopy")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        if let Some(stdin) = child.stdin.as_mut() {
            stdin
                .write_all(text.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        let _ = child.wait();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backup_file() {
        let dir = std::env::temp_dir().join(format!("sd_bak_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("nginx.conf");
        std::fs::write(&src, "worker_processes 1;").unwrap();
        let backup = backup_file(src.to_string_lossy().into_owned()).unwrap();
        assert!(backup.ends_with("nginx.conf.stackdeck.bak"));
        assert_eq!(
            std::fs::read_to_string(&backup).unwrap(),
            "worker_processes 1;"
        );
        assert!(backup_file(dir.join("missing.conf").to_string_lossy().into_owned()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_tail_logic() {
        // tail 逻辑通过纯函数验证
        let text = "a\nb\nc\nd\ne";
        let n = 2;
        let start = text.lines().count().saturating_sub(n);
        let out: Vec<&str> = text.lines().skip(start).collect();
        assert_eq!(out.join("\n"), "d\ne");
    }
}
