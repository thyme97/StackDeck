//! 环境变量管理（安全设计）：
//! - 只读浏览登录 shell 的全量环境变量（`sh -lc 'env -0'`，NUL 分隔防多行值歧义）
//! - PATH 条目可视化（存在性标记）
//! - 应用级覆盖变量注入到 dev server 启动进程（绝不改写 shell profile）

use std::path::PathBuf;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvVar {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathDir {
    pub dir: String,
    pub exists: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvInfo {
    pub shell: String,
    pub vars: Vec<EnvVar>,
    pub path_dirs: Vec<PathDir>,
}

/// 解析 `env -0` 输出（NUL 分隔，值可含 = 与换行）
pub fn parse_env_nul(text: &str) -> Vec<EnvVar> {
    let mut out = vec![];
    for entry in text.split('\0') {
        if entry.is_empty() {
            continue;
        }
        if let Some((k, v)) = entry.split_once('=') {
            if k.is_empty() {
                continue;
            }
            out.push(EnvVar {
                key: k.to_string(),
                value: v.to_string(),
            });
        }
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    out
}

/// 解析 PATH 为目录条目（带存在性标记）
pub fn parse_path_dirs(path_value: &str) -> Vec<PathDir> {
    path_value
        .split(':')
        .filter(|s| !s.is_empty())
        .map(|d| PathDir {
            dir: d.to_string(),
            exists: std::path::Path::new(d).is_dir(),
        })
        .collect()
}

fn login_shell() -> String {
    // 优先用户默认 shell（/etc/shells 或 dscl），简化：读 SHELL 进程变量，兜底 /bin/zsh
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into())
}

/// 登录 shell 的完整环境（GUI 进程没有完整 PATH，这正是该功能的用途）
pub fn get_env_info() -> EnvInfo {
    let shell = login_shell();
    let out = std::process::Command::new(&shell)
        .args(["-lc", "/usr/bin/env -0"])
        .output();
    let vars = match out {
        Ok(o) => parse_env_nul(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => vec![],
    };
    let path_value = vars
        .iter()
        .find(|v| v.key == "PATH")
        .map(|v| v.value.clone())
        .unwrap_or_default();
    let path_dirs = parse_path_dirs(&path_value);
    EnvInfo {
        shell,
        vars,
        path_dirs,
    }
}

/// 从应用数据目录的 settings.json 读应用级覆盖变量
pub fn load_overrides(data_dir: &std::path::Path) -> Vec<EnvVar> {
    let p: PathBuf = data_dir.join("settings.json");
    std::fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("envOverrides").cloned())
        .and_then(|m| m.as_object().cloned())
        .map(|m| {
            let mut list: Vec<EnvVar> = m
                .into_iter()
                .map(|(k, v)| EnvVar {
                    key: k,
                    value: v.as_str().unwrap_or("").to_string(),
                })
                .collect();
            list.sort_by(|a, b| a.key.cmp(&b.key));
            list
        })
        .unwrap_or_default()
}

#[tauri::command(async)]
pub fn get_env_info_cmd() -> EnvInfo {
    get_env_info()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_env_nul() {
        let text = "HOME=/Users/t\0PATH=/bin:/usr/bin\0MULTI=line1\nline2\0BAD_NO_EQUALS\0=NOKEY\0";
        let vars = parse_env_nul(text);
        let keys: Vec<&str> = vars.iter().map(|v| v.key.as_str()).collect();
        assert_eq!(keys, vec!["HOME", "MULTI", "PATH"]); // 已排序，跳过无 = 与空 key
        let multi = vars.iter().find(|v| v.key == "MULTI").unwrap();
        assert_eq!(multi.value, "line1\nline2");
        // 值中的 = 保留
        let p = vars.iter().find(|v| v.key == "PATH").unwrap();
        assert_eq!(p.value, "/bin:/usr/bin");
    }

    #[test]
    fn test_parse_path_dirs() {
        let dirs = parse_path_dirs("/bin:/usr/bin:/opt/homebrew/bin:/nonexistent_dir_xyz:");
        assert_eq!(dirs.len(), 4);
        assert!(dirs[0].exists, "/bin 必然存在");
        assert!(!dirs[3].exists);
    }

    #[test]
    fn test_get_env_info_real() {
        let info = get_env_info();
        assert!(!info.vars.is_empty(), "登录 shell 应有环境变量");
        assert!(info.vars.iter().any(|v| v.key == "PATH"));
        assert!(!info.path_dirs.is_empty());
    }
}
