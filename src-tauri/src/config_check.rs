//! 服务配置校验（F35）：nginx -t / mysqld --validate-config，find_binary 兜底。
//! 改完配置即验，避免重启才发现语法错。

use crate::util::{find_binary, run_capture};

/// 校验命令映射（纯函数）：服务 id → (二进制名, 参数)
pub fn check_cmd(id: &str) -> Option<(&'static str, Vec<&'static str>)> {
    match id {
        "nginx" => Some(("nginx", vec!["-t"])),
        "mysql" | "mariadb" => Some(("mysqld", vec!["--validate-config"])),
        _ => None,
    }
}

#[derive(Debug, serde::Serialize)]
pub struct CheckResult {
    pub ok: bool,
    pub output: String,
}

/// 执行校验（输出 tail 20 行；不支持的服务返回 Err）
pub fn check_config(id: &str) -> Result<CheckResult, String> {
    let (bin, args) = check_cmd(id).ok_or_else(|| format!("{id} 不支持配置校验"))?;
    let path = find_binary(bin, false)
        .map(|p| p.to_string_lossy().into_owned())
        .or_else(|| {
            let fallback = format!("/opt/homebrew/opt/{id}/bin/{bin}");
            std::path::Path::new(&fallback)
                .is_file()
                .then_some(fallback)
        })
        .ok_or_else(|| format!("未找到 {bin}，无法校验"))?;
    let mut argv: Vec<String> = vec![path.clone()];
    argv.extend(args.iter().map(|a| a.to_string()));
    let refs: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();
    let out = run_capture(refs[0], &refs[1..]).map_err(|e| format!("启动失败: {e}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(20);
    Ok(CheckResult {
        ok: out.status.success(),
        output: lines[start..].join("\n"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_cmd_mapping() {
        assert_eq!(check_cmd("nginx"), Some(("nginx", vec!["-t"])));
        assert_eq!(
            check_cmd("mysql"),
            Some(("mysqld", vec!["--validate-config"]))
        );
        assert_eq!(
            check_cmd("mariadb"),
            Some(("mysqld", vec!["--validate-config"]))
        );
        assert_eq!(check_cmd("redis"), None);
        assert_eq!(check_cmd(""), None);
    }

    #[test]
    fn test_check_config_unsupported() {
        assert!(check_config("redis").is_err());
        assert!(check_config("nonexistent-svc").is_err());
    }
}

#[tauri::command(async)]
pub fn service_config_check(id: String) -> Result<CheckResult, String> {
    check_config(&id)
}
