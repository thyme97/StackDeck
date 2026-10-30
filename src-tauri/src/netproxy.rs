//! 系统代理开/关（P2，环境一键切换尾巴）：
//! - 状态读取：`scutil --proxy`（无需授权）
//! - 切换：`networksetup` 需要管理员授权（osascript，与 hosts 写入同模式）
//! - 关闭前把当前代理快照存 app_data/proxy-snapshot.json，恢复时用
//!
//! 网络服务名由 `networksetup -listallnetworkservices` 列出，由用户在 UI 选择。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProxyEndpoint {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProxyStatus {
    pub http: ProxyEndpoint,
    pub https: ProxyEndpoint,
    pub socks: ProxyEndpoint,
    pub bypass: Vec<String>,
}

/// 解析 `scutil --proxy` 输出（纯函数）
pub fn parse_scutil(text: &str) -> ProxyStatus {
    let get = |key: &str| -> Option<String> {
        text.lines()
            .find(|l| l.trim_start().starts_with(key))
            .and_then(|l| l.split(':').nth(1))
            .map(str::trim)
            .map(String::from)
    };
    let get_num = |key: &str| -> u16 { get(key).and_then(|v| v.parse().ok()).unwrap_or(0) };

    let endpoint = |enable_key: &str, host_key: &str, port_key: &str| -> ProxyEndpoint {
        let enabled = get(enable_key).map(|v| v == "1").unwrap_or(false);
        ProxyEndpoint {
            enabled,
            host: get(host_key).unwrap_or_default(),
            port: get_num(port_key),
        }
    };

    let bypass = text
        .lines()
        .skip_while(|l| !l.contains("ExceptionsList"))
        .skip(1)
        .take_while(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit()))
        .filter_map(|l| l.split(':').nth(1))
        .map(str::trim)
        .map(String::from)
        .collect();

    ProxyStatus {
        http: endpoint("HTTPEnable", "HTTPProxy", "HTTPPort"),
        https: endpoint("HTTPSEnable", "HTTPSProxy", "HTTPSPort"),
        socks: endpoint("SOCKSEnable", "SOCKSProxy", "SOCKSPort"),
        bypass,
    }
}

/// 列出网络服务（跳过说明行，剔除禁用 *）
pub fn parse_services(text: &str) -> Vec<String> {
    text.lines()
        .skip(1) // "An asterisk (*) denotes..."
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('*'))
        .map(String::from)
        .collect()
}

fn run_networksetup(args: &[String]) -> Result<String, String> {
    let out = std::process::Command::new("/usr/sbin/networksetup")
        .args(args)
        .output()
        .map_err(|e| format!("networksetup 执行失败: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// 管理员权限执行 networksetup（osascript 包装）
fn elevated_networksetup(args: &[String]) -> Result<(), String> {
    let cmd = format!(
        "do shell script \"/usr/sbin/networksetup {}\" with administrator privileges",
        args.iter()
            .map(|a| crate::util::shell_quote(a))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let out = std::process::Command::new("/usr/bin/osascript")
        .args(["-e", &cmd])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if msg.is_empty() { "授权失败".into() } else { msg })
    }
}

fn current_status() -> ProxyStatus {
    let out = std::process::Command::new("/usr/sbin/scutil")
        .arg("--proxy")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    parse_scutil(&out)
}

/// 应用/恢复代理：enable=true 用 host/port 开启 HTTP+HTTPS；false 恢复快照或全关
fn apply_to_service(service: &str, st: &ProxyStatus) -> Result<(), String> {
    let svc = service.to_string();
    let mut args: Vec<String> = vec![];
    let push = |args: &mut Vec<String>, s: String| args.push(s);
    if st.http.enabled {
        args.push("-setwebproxy".into());
        push(&mut args, svc.clone());
        args.push(st.http.host.clone());
        args.push(st.http.port.to_string());
    } else {
        args.push("-setwebproxy".into());
        push(&mut args, svc.clone());
        args.push("off".into());
    }
    if st.https.enabled {
        args.push("-setsecurewebproxy".into());
        push(&mut args, svc.clone());
        args.push(st.https.host.clone());
        args.push(st.https.port.to_string());
    } else {
        args.push("-setsecurewebproxy".into());
        push(&mut args, svc.clone());
        args.push("off".into());
    }
    if st.socks.enabled {
        args.push("-setsocksfirewallproxy".into());
        push(&mut args, svc.clone());
        args.push(st.socks.host.clone());
        args.push(st.socks.port.to_string());
    } else {
        args.push("-setsocksfirewallproxy".into());
        push(&mut args, svc);
        args.push("off".into());
    }
    elevated_networksetup(&args)
}

/// 系统代理状态
pub fn status() -> ProxyStatus {
    current_status()
}

/// 开启：HTTP/HTTPS 指向 host:port（socks 不动）
pub fn enable_proxy(service: &str, host: &str, port: u16) -> Result<ProxyStatus, String> {
    if host.trim().is_empty() || port == 0 {
        return Err("代理地址/端口不能为空".into());
    }
    let cur = proxy_status();
    let target = ProxyStatus {
        http: ProxyEndpoint { enabled: true, host: host.into(), port },
        https: ProxyEndpoint { enabled: true, host: host.into(), port },
        socks: cur.socks.clone(),
        bypass: cur.bypass.clone(),
    };
    apply_to_service(service, &target)?;
    // 记录关闭前的状态（首次开启时）
    let dir = crate::mcp_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("proxy-snapshot.json"), serde_json::to_string_pretty(&cur).unwrap());
    Ok(current_status())
}

/// 关闭：优先恢复快照；无快照则全关
pub fn disable_proxy(service: &str) -> Result<ProxyStatus, String> {
    let dir = crate::mcp_data_dir();
    let snap = std::fs::read_to_string(dir.join("proxy-snapshot.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<ProxyStatus>(&s).ok());
    let target = snap.unwrap_or_else(|| ProxyStatus {
        http: ProxyEndpoint { enabled: false, host: String::new(), port: 0 },
        https: ProxyEndpoint { enabled: false, host: String::new(), port: 0 },
        socks: ProxyEndpoint { enabled: false, host: String::new(), port: 0 },
        bypass: vec![],
    });
    apply_to_service(service, &target)?;
    let _ = std::fs::remove_file(dir.join("proxy-snapshot.json"));
    Ok(current_status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_scutil_off() {
        let text = "<dictionary> {\n  FTPPassive : 1\n  HTTPEnable : 0\n  HTTPPort : 0\n  HTTPProxy : \n  HTTPSEnable : 0\n  SOCKSEnable : 0\n}\n";
        let st = parse_scutil(text);
        assert!(!st.http.enabled);
        assert!(!st.https.enabled);
        assert!(!st.socks.enabled);
        assert_eq!(st.http.port, 0);
    }

    #[test]
    fn test_parse_scutil_on() {
        let text = "<dictionary> {\n  ExceptionsList : <array> {\n    0 : 127.0.0.1\n    1 : *.local\n  }\n  HTTPEnable : 1\n  HTTPPort : 7890\n  HTTPProxy : 127.0.0.1\n  HTTPSEnable : 1\n  HTTPSPort : 7890\n  HTTPSProxy : 127.0.0.1\n  SOCKSEnable : 0\n}\n";
        let st = parse_scutil(text);
        assert!(st.http.enabled);
        assert_eq!(st.http.host, "127.0.0.1");
        assert_eq!(st.http.port, 7890);
        assert!(st.https.enabled);
        assert!(!st.socks.enabled);
        assert_eq!(st.bypass, vec!["127.0.0.1", "*.local"]);
    }

    #[test]
    fn test_parse_services() {
        let text = "An asterisk (*) denotes that a network service is disabled.\nEthernet\nThunderbolt Bridge\nWi-Fi\n*Disabled USB LAN\n";
        assert_eq!(parse_services(text), vec!["Ethernet", "Thunderbolt Bridge", "Wi-Fi"]);
    }

    #[test]
    fn test_parse_scutil_partial() {
        let st = parse_scutil("");
        assert!(!st.http.enabled);
        assert_eq!(st.bypass.len(), 0);
    }
}

#[tauri::command(async)]
pub fn proxy_status() -> ProxyStatus {
    status()
}

#[tauri::command(async)]
pub fn proxy_services() -> Vec<String> {
    match run_networksetup(&["-listallnetworkservices".to_string()]) {
        Ok(out) => parse_services(&out),
        Err(_) => vec![],
    }
}

#[tauri::command(async)]
pub fn proxy_enable(service: String, host: String, port: u16) -> Result<ProxyStatus, String> {
    enable_proxy(&service, &host, port)
}

#[tauri::command(async)]
pub fn proxy_disable(service: String) -> Result<ProxyStatus, String> {
    disable_proxy(&service)
}
