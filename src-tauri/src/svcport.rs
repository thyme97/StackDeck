//! 服务端口可视化修改（对标 FlyEnv）：解析 redis/mysql/mariadb/postgresql/nginx 配置文件中的
//! 端口指令，支持查看与修改（备份原文件、替换/取消注释/追加），保存后由前端触发服务重启生效。
//!
//! 语法差异：
//! - redis.conf 用空格分隔（`port 6379`）
//! - my.cnf / postgresql.conf 用等号（`port = 3306`，可被 `#` 注释）
//! - nginx.conf 用 listen 指令（`listen 8092;` / `listen [::]:8092;` / `listen 443 ssl;`），
//!   同一端口常 ipv4/ipv6 成对出现——保存按旧端口成对替换，ssl 等参数原样保留
//!
//! 覆盖规则：redis.conf 与 postgresql.conf 后出现的指令生效（追加安全）；
//! my.cnf 取 [mysqld] 段内首个 port，无则插到段首之后。

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListenInfo {
    /// 行号（1 基）
    pub line_no: usize,
    pub port: u16,
    /// false = 被 # 注释（nginx 模板常见）
    pub active: bool,
    /// 原始行（UI 展示地址形态）
    pub raw: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortEditInfo {
    pub supported: bool,
    pub config_file: String,
    /// 现有 port 行行号（1 基；None=文件中无 port 行，保存时追加/插入）
    pub line_no: Option<usize>,
    pub current: Option<u16>,
    /// 现有行是否生效（未被注释）
    pub active: bool,
    pub note: String,
    /// nginx：全部 listen 行（含注释形态）；其余服务恒空
    #[serde(default)]
    pub listens: Vec<ListenInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortSaveResult {
    pub ok: bool,
    pub config_file: String,
    pub backup_file: String,
    pub note: String,
}

/// 解析一行 port 指令：返回 (端口, 是否生效)。兼容 `port 6379` / `port=3306` / `#port = 3306`
pub fn parse_port_line(line: &str) -> Option<(u16, bool)> {
    let t = line.trim();
    let (active, body) = match t.strip_prefix('#') {
        Some(rest) => (false, rest.trim()),
        None => (true, t),
    };
    if active && (body.starts_with('#') || body.len() > 32) {
        return None;
    }
    // 归一：把空格/制表符分隔或等号分隔都拆出来
    let mut it = body
        .split(|c: char| c == '=' || c.is_whitespace())
        .filter(|s| !s.is_empty());
    let key = it.next()?;
    if !key.eq_ignore_ascii_case("port") {
        return None;
    }
    let val = it.next()?;
    if it.next().is_some() {
        return None; // port 后还跟别的 token，不是纯端口行
    }
    let port: u16 = val.parse().ok().filter(|p| *p > 0)?;
    Some((port, active))
}

/// 解析一行 nginx listen 指令：返回 (端口, 是否生效)。
/// 兼容 `listen 8092;` / `listen [::]:8092;` / `listen 127.0.0.1:80;` /
/// `listen 443 ssl;` / `listen somename:8080;` 与 `#    listen 8000;` 注释形态。
/// 非 listen 指令行（含注释里的 "listening on ..." 文案）返回 None。
pub fn parse_listen_line(line: &str) -> Option<(u16, bool)> {
    let t = line.trim();
    let (active, body) = match t.strip_prefix('#') {
        Some(rest) => (false, rest.trim()),
        None => (true, t),
    };
    // 必须以 listen 指令开头（后跟空白），排除注释文案 "listening on ..." 等
    let rest = body
        .strip_prefix("listen")
        .filter(|r| r.is_empty() || r.starts_with(char::is_whitespace))?;
    let addr = rest.trim().trim_end_matches(';').trim();
    if addr.is_empty() || addr.contains('=') {
        return None;
    }
    // 端口取首个地址 token 的冒号后段：
    // [::]:8092 → 8092 · 127.0.0.1:80 → 80 · 8092 → 8092 · somename:8080 → 8080 · 443 → 443
    let first = addr.split_whitespace().next()?;
    let port_str = first.rsplit(':').next()?;
    let port: u16 = port_str.parse().ok().filter(|p| *p > 0)?;
    Some((port, active))
}

/// 地址 token 的端口段替换（保留 host 形态；[::] 纯 ipv6 无端口等特殊形态原样保留）
fn replace_addr_port(addr: &str, new_port: u16) -> String {
    match addr.rfind(':') {
        Some(pos) if addr[pos + 1..].parse::<u16>().is_ok() => {
            format!("{}{new_port}", &addr[..pos + 1])
        }
        _ => {
            // 纯端口直接换；其余（[::] 等）原样保留
            if addr.parse::<u16>().is_ok() {
                new_port.to_string()
            } else {
                addr.to_string()
            }
        }
    }
}

/// 将 listen 指令行中的端口替换为新端口（保留缩进/地址形态/ssl 等参数/结尾分号）。
/// 非 listen 行原样返回（纯函数）。
pub fn replace_listen_port(line: &str, new_port: u16) -> String {
    if parse_listen_line(line).is_none() {
        return line.to_string();
    }
    let trimmed = line.trim_end();
    let trailing = &line[trimmed.len()..];
    let (semi, stmt) = match trimmed.strip_suffix(';') {
        Some(s) => (";", s),
        None => ("", trimmed),
    };
    let stmt_trim = stmt.trim_start();
    let indent = &stmt[..stmt.len() - stmt_trim.len()];
    let rest = &stmt_trim["listen".len()..];
    let rest_trim = rest.trim_start();
    let lead_ws = &rest[..rest.len() - rest_trim.len()];
    let ws_pos = rest_trim
        .find(char::is_whitespace)
        .unwrap_or(rest_trim.len());
    let (addr, params) = rest_trim.split_at(ws_pos);
    let new_addr = replace_addr_port(addr, new_port);
    format!("{indent}listen{lead_ws}{new_addr}{params}{semi}{trailing}")
}

/// nginx：把 conf 中所有监听 old_port 的生效 listen 行改为 new_port
/// （ipv4/ipv6 同端口成对替换，ssl 等参数保留）。返回 (新内容, 替换行数)。
pub fn apply_nginx_port_edit(content: &str, old_port: u16, new_port: u16) -> (String, usize) {
    let mut count = 0usize;
    let mut out: Vec<String> = Vec::new();
    for line in content.lines() {
        if let Some((p, true)) = parse_listen_line(line) {
            if p == old_port {
                out.push(replace_listen_port(line, new_port));
                count += 1;
                continue;
            }
        }
        out.push(line.to_string());
    }
    let mut s = out.join("\n");
    if content.ends_with('\n') {
        s.push('\n');
    }
    (s, count)
}

fn conf_candidates(id: &str) -> Vec<String> {
    match id {
        "redis" => vec![
            "/opt/homebrew/etc/redis.conf".into(),
            "/opt/homebrew/etc/redis/redis.conf".into(),
        ],
        "nginx" => vec![
            "/opt/homebrew/etc/nginx/nginx.conf".into(),
            crate::util::expand_home("~/scoop/apps/nginx/current/conf/nginx.conf"),
        ],
        "mysql" | "mariadb" => vec!["/opt/homebrew/etc/my.cnf".into()],
        "postgresql" => {
            // 版本目录 glob：postgresql@17 → /opt/homebrew/var/postgresql@17/postgresql.conf
            let mut out = vec![];
            if let Ok(rd) = std::fs::read_dir("/opt/homebrew/var") {
                let mut dirs: Vec<_> = rd
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .map(|n| n.to_string_lossy().starts_with("postgresql"))
                            .unwrap_or(false)
                    })
                    .collect();
                dirs.sort();
                for d in dirs {
                    let f = d.join("postgresql.conf");
                    if f.is_file() {
                        out.push(f.to_string_lossy().to_string());
                    }
                }
            }
            out
        }
        _ => vec![],
    }
}

pub fn supported(id: &str) -> bool {
    matches!(id, "redis" | "mysql" | "mariadb" | "postgresql" | "nginx")
}

fn info_from_file(id: &str, path: &str, content: &str) -> PortEditInfo {
    let mut found: Option<(usize, u16, bool)> = None;
    for (i, line) in content.lines().enumerate() {
        if let Some((port, active)) = parse_port_line(line) {
            // redis/pg 后者生效：一直取最后一个匹配；my.cnf 理想是 [mysqld] 段内首个，
            // 但 my.cnf 极少有多 port 行，取最后一个在两种场景都安全
            found = Some((i + 1, port, active));
        }
    }
    let note = match (&found, id) {
        (None, "mysql") | (None, "mariadb") => {
            "配置文件中无 port 行：保存时将插入 [mysqld] 段".into()
        }
        (None, _) => "配置文件中无 port 行：保存时将追加到文件末尾".into(),
        (Some((_, _, false)), _) => "现有 port 行被注释：保存时将取消注释并写入新端口".into(),
        (Some(_), _) => "保存时将替换该行并自动备份原文件".into(),
    };
    PortEditInfo {
        supported: true,
        config_file: path.into(),
        line_no: found.as_ref().map(|(n, _, _)| *n),
        current: found.map(|(_, p, _)| p),
        active: found.map(|(_, _, a)| a).unwrap_or(false),
        note,
        listens: Vec::new(),
    }
}

/// nginx 信息：解析全部 listen 行（含注释形态，UI 只编辑生效行）；
/// current 取首个生效 listen。同端口 ipv4/ipv6 成对，保存时成对替换。
fn info_from_nginx(path: &str, content: &str) -> PortEditInfo {
    let mut listens: Vec<ListenInfo> = Vec::new();
    for (i, line) in content.lines().enumerate() {
        if let Some((port, active)) = parse_listen_line(line) {
            listens.push(ListenInfo {
                line_no: i + 1,
                port,
                active,
                raw: line.trim().to_string(),
            });
        }
    }
    let current = listens.iter().find(|l| l.active).map(|l| l.port);
    let note = match current {
        Some(_) => "保存时将替换所有监听该端口的 listen 行（含 [::] ipv6 形态）并自动备份".into(),
        None => "配置文件中无生效 listen 行：请检查 include 的站点配置".into(),
    };
    PortEditInfo {
        supported: true,
        config_file: path.into(),
        line_no: listens.iter().find(|l| l.active).map(|l| l.line_no),
        current,
        active: current.is_some(),
        note,
        listens,
    }
}

/// 读取端口编辑信息
pub fn edit_info(id: &str) -> PortEditInfo {
    if !supported(id) {
        return PortEditInfo {
            supported: false,
            config_file: String::new(),
            line_no: None,
            current: None,
            active: false,
            note: String::new(),
            listens: Vec::new(),
        };
    }
    for path in conf_candidates(id) {
        if let Ok(content) = std::fs::read_to_string(&path) {
            return if id == "nginx" {
                info_from_nginx(&path, &content)
            } else {
                info_from_file(id, &path, &content)
            };
        }
    }
    PortEditInfo {
        supported: true,
        config_file: String::new(),
        line_no: None,
        current: None,
        active: false,
        note: "未找到配置文件".into(),
        listens: Vec::new(),
    }
}

/// 生成替换行：redis 用空格，其余用等号（带空格）
pub fn build_port_line(id: &str, port: u16) -> String {
    if id == "redis" {
        format!("port {port}")
    } else {
        format!("port = {port}")
    }
}

/// 在内容中应用端口修改：返回 (新内容, 说明)
pub fn apply_port_edit(id: &str, content: &str, new_port: u16) -> (String, String) {
    let newline = build_port_line(id, new_port);
    let lines: Vec<&str> = content.lines().collect();
    // 找最后一个 port 行（含注释）
    let mut target: Option<usize> = None;
    for (i, line) in lines.iter().enumerate() {
        if parse_port_line(line).is_some() {
            target = Some(i);
        }
    }
    if let Some(idx) = target {
        let mut out = lines.clone();
        out[idx] = &newline;
        let note = if lines[idx].trim_start().starts_with('#') {
            "已取消注释并写入新端口"
        } else {
            "已替换端口行"
        };
        return (out.join("\n") + "\n", note.to_string());
    }
    // 无 port 行：my.cnf 插入 [mysqld] 段内，其他追加末尾
    if id == "mysql" || id == "mariadb" {
        if let Some(sec) = lines
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case("[mysqld]"))
        {
            let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
            out.insert(sec + 1, newline);
            return (out.join("\n") + "\n", "已插入 [mysqld] 段".to_string());
        }
        let mut out = content.to_string();
        if !out.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        out.push_str("[mysqld]\n");
        out.push_str(&newline);
        out.push('\n');
        return (out, "已追加 [mysqld] 段并写入".to_string());
    }
    let mut out = content.to_string();
    if !out.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    out.push_str(&newline);
    out.push('\n');
    (out, "已追加到文件末尾".to_string())
}

/// 保存端口修改：备份 → 写入。
/// nginx 需传 old_port（按旧端口成对替换 listen 行）；其余服务忽略。
pub fn save_port(id: &str, old_port: Option<u16>, new_port: u16) -> Result<PortSaveResult, String> {
    if !supported(id) {
        return Err(format!("服务 {id} 不支持端口修改"));
    }
    if new_port == 0 {
        return Err("端口范围 1-65535".into());
    }
    let info = edit_info(id);
    if info.config_file.is_empty() {
        return Err(info.note);
    }
    let content =
        std::fs::read_to_string(&info.config_file).map_err(|e| format!("读取失败: {e}"))?;
    let (new_content, note) = if id == "nginx" {
        let old = old_port.ok_or_else(|| "nginx 修改端口需指定原端口".to_string())?;
        if old == new_port {
            return Err("新端口与原端口相同".into());
        }
        let (out, n) = apply_nginx_port_edit(&content, old, new_port);
        if n == 0 {
            return Err(format!("配置文件中未找到监听 {old} 的 listen 行"));
        }
        (out, format!("已替换 {n} 行 listen（ipv4/ipv6 成对）"))
    } else {
        let (out, note) = apply_port_edit(id, &content, new_port);
        (out, note)
    };
    let backup = format!("{}.stackdeck-bak", info.config_file);
    std::fs::write(&backup, &content).map_err(|e| format!("备份失败: {e}"))?;
    std::fs::write(&info.config_file, new_content).map_err(|e| format!("写入失败: {e}"))?;
    Ok(PortSaveResult {
        ok: true,
        config_file: info.config_file,
        backup_file: backup,
        note: format!("{note}，重启服务后生效"),
    })
}

/// 从配置文件内容解析真实端口（生效行，去重保序）——服务页展示与静态候选对齐用
pub fn config_ports_from(id: &str, content: &str) -> Vec<u16> {
    if !supported(id) {
        return Vec::new();
    }
    let mut out: Vec<u16> = Vec::new();
    for line in content.lines() {
        let parsed = if id == "nginx" {
            parse_listen_line(line)
        } else {
            parse_port_line(line)
        };
        if let Some((p, true)) = parsed {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// 读取服务的配置文件真实端口；无候选文件/读取失败返回空（纯展示辅助，非权威探活源）
pub fn config_ports(id: &str) -> Vec<u16> {
    if !supported(id) {
        return Vec::new();
    }
    for path in conf_candidates(id) {
        if let Ok(content) = std::fs::read_to_string(&path) {
            return config_ports_from(id, &content);
        }
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_port_line() {
        assert_eq!(parse_port_line("port 6379"), Some((6379, true)));
        assert_eq!(parse_port_line("port 6380 "), Some((6380, true)));
        assert_eq!(parse_port_line("port=3306"), Some((3306, true)));
        assert_eq!(parse_port_line("port = 3306"), Some((3306, true)));
        assert_eq!(parse_port_line("  port = 5432  "), Some((5432, true)));
        assert_eq!(parse_port_line("#port = 5432"), Some((5432, false)));
        assert_eq!(parse_port_line("# port = 5432"), Some((5432, false)));
        assert_eq!(parse_port_line("#port 6379"), Some((6379, false)));
        // 非端口行
        assert_eq!(parse_port_line("bind 127.0.0.1"), None);
        assert_eq!(parse_port_line("portable yes"), None);
        assert_eq!(parse_port_line("port 6379 extra"), None);
        assert_eq!(parse_port_line("port 0"), None);
        assert_eq!(parse_port_line("port"), None);
        assert_eq!(parse_port_line("port abc"), None);
        assert_eq!(parse_port_line(""), None);
    }

    #[test]
    fn test_build_port_line() {
        assert_eq!(build_port_line("redis", 6380), "port 6380");
        assert_eq!(build_port_line("mysql", 3307), "port = 3307");
        assert_eq!(build_port_line("postgresql", 5433), "port = 5433");
    }

    #[test]
    fn test_apply_replace_active() {
        let conf = "bind 127.0.0.1\nport 6379\ndaemonize no\n";
        let (out, note) = apply_port_edit("redis", conf, 6380);
        assert!(out.contains("port 6380"));
        assert!(!out.contains("port 6379"));
        assert!(out.contains("daemonize no"));
        assert_eq!(note, "已替换端口行");
    }

    #[test]
    fn test_apply_uncomment() {
        let conf = "[mysqld]\n#port = 3306\nmax_connections=100\n";
        let (out, note) = apply_port_edit("mysql", conf, 3307);
        assert!(out.contains("port = 3307"));
        assert!(!out.contains("#port"));
        assert_eq!(note, "已取消注释并写入新端口");
    }

    #[test]
    fn test_apply_insert_mysqld_section() {
        let conf = "[client]\nuser=root\n\n[mysqld]\nmax_connections=100\n";
        let (out, note) = apply_port_edit("mysql", conf, 3307);
        // 插在 [mysqld] 之后的下一行
        let pos_sec = out.find("[mysqld]").unwrap();
        let pos_port = out.find("port = 3307").unwrap();
        assert!(pos_port > pos_sec);
        assert!(out.find("\n").map(|_| true).unwrap());
        assert_eq!(note, "已插入 [mysqld] 段");
    }

    #[test]
    fn test_apply_append_no_section() {
        let conf = "key_buffer_size=16M\n";
        let (out, note) = apply_port_edit("mysql", conf, 3307);
        assert!(out.contains("[mysqld]"));
        assert!(out.contains("port = 3307"));
        assert_eq!(note, "已追加 [mysqld] 段并写入");
    }

    #[test]
    fn test_apply_append_pg() {
        let conf = "max_connections = 100\n#listen_addresses = 'localhost'\n";
        let (out, note) = apply_port_edit("postgresql", conf, 5433);
        assert!(out.trim_end().ends_with("port = 5433"));
        assert_eq!(note, "已追加到文件末尾");
    }

    #[test]
    fn test_supported() {
        assert!(supported("redis"));
        assert!(supported("mariadb"));
        assert!(supported("nginx"));
        assert!(!supported("php"));
    }

    /// FB：nginx listen 行解析（样例取自实机 nginx.conf——8092 手改端口 +
    /// ipv6 成对行 + 模板注释行）
    #[test]
    fn test_parse_listen_line() {
        assert_eq!(
            parse_listen_line("        listen       8092;"),
            Some((8092, true))
        );
        assert_eq!(parse_listen_line("\tlisten [::]:8092;"), Some((8092, true)));
        assert_eq!(parse_listen_line("listen 127.0.0.1:80;"), Some((80, true)));
        assert_eq!(parse_listen_line("listen 443 ssl;"), Some((443, true)));
        assert_eq!(
            parse_listen_line("listen 0.0.0.0:8000 default_server;"),
            Some((8000, true))
        );
        assert_eq!(
            parse_listen_line("listen somename:8080;"),
            Some((8080, true))
        );
        // 注释形态（nginx 模板预置）
        assert_eq!(
            parse_listen_line("#    listen       8000;"),
            Some((8000, false))
        );
        assert_eq!(
            parse_listen_line("#    listen       443 ssl;"),
            Some((443, false))
        );
        // 非 listen 指令行：注释文案 "listening on ..." 不误匹配
        assert_eq!(
            parse_listen_line("# proxy the PHP scripts to Apache listening on 127.0.0.1:80"),
            None
        );
        assert_eq!(parse_listen_line("server_name example.com;"), None);
        assert_eq!(parse_listen_line("listen"), None);
        assert_eq!(parse_listen_line("listen ;"), None);
        assert_eq!(parse_listen_line("listen [::];"), None); // 无端口段（默认 80，罕见形态不编辑）
        assert_eq!(parse_listen_line("listen unix:/tmp/nginx.sock;"), None);
    }

    /// FB：listen 行端口替换保留缩进/地址形态/参数/分号
    #[test]
    fn test_replace_listen_port() {
        assert_eq!(
            replace_listen_port("        listen       8092;", 8093),
            "        listen       8093;"
        );
        assert_eq!(
            replace_listen_port("\tlisten [::]:8092;", 8093),
            "\tlisten [::]:8093;"
        );
        assert_eq!(
            replace_listen_port("listen 443 ssl;", 8443),
            "listen 8443 ssl;"
        );
        assert_eq!(
            replace_listen_port("listen 0.0.0.0:8000 default_server;", 8001),
            "listen 0.0.0.0:8001 default_server;"
        );
        // 非 listen 行原样返回
        assert_eq!(
            replace_listen_port("server_name a.com;", 80),
            "server_name a.com;"
        );
    }

    /// FB：nginx 保存按旧端口成对替换（ipv4+ipv6 两行一起改）
    #[test]
    fn test_apply_nginx_port_edit_pair() {
        let conf = "server {\n        listen       8092;\n\tlisten [::]:8092;\n}\n";
        let (out, n) = apply_nginx_port_edit(conf, 8092, 8093);
        assert_eq!(n, 2);
        assert!(out.contains("listen       8093;"));
        assert!(out.contains("[::]:8093;"));
        assert!(!out.contains("8092"));
        // 443 ssl 行不受影响
        let conf2 = "listen 8092;\nlisten 443 ssl;\n";
        let (out2, n2) = apply_nginx_port_edit(conf2, 8092, 8093);
        assert_eq!(n2, 1);
        assert!(out2.contains("listen 443 ssl;"));
        // 无匹配行数 0
        assert_eq!(apply_nginx_port_edit(conf, 7000, 8093).1, 0);
    }

    /// FB：config_ports_from——nginx listen 与四服务 port 指令统一解析（生效行去重）
    #[test]
    fn test_config_ports_from() {
        let nginx = "listen 8092;\nlisten [::]:8092;\n#listen 8000;\nlisten 443 ssl;\n";
        assert_eq!(config_ports_from("nginx", nginx), vec![8092, 443]);
        let redis = "bind 127.0.0.1\nport 6379\ndaemonize no\n";
        assert_eq!(config_ports_from("redis", redis), vec![6379]);
        let mycnf = "[mysqld]\nport=3307\n";
        assert_eq!(config_ports_from("mysql", mycnf), vec![3307]);
        assert_eq!(config_ports_from("nginx", "# nothing"), Vec::<u16>::new());
        assert_eq!(config_ports_from("php", "port 9000"), Vec::<u16>::new()); // 不支持的服务
    }
}

#[tauri::command(async)]
pub fn svc_port_edit_info(id: String) -> PortEditInfo {
    edit_info(&id)
}

#[tauri::command(async)]
pub fn svc_port_edit_save(
    id: String,
    old_port: Option<u16>,
    new_port: u16,
) -> Result<PortSaveResult, String> {
    save_port(&id, old_port, new_port)
}
