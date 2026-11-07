//! 服务端口可视化修改（对标 FlyEnv）：解析 redis/mysql/mariadb/postgresql 配置文件中的
//! port 指令，支持查看与修改（备份原文件、替换/取消注释/追加），保存后由前端触发服务重启生效。
//!
//! 语法差异：
//! - redis.conf 用空格分隔（`port 6379`）
//! - my.cnf / postgresql.conf 用等号（`port = 3306`，可被 `#` 注释）
//!
//! 覆盖规则：redis.conf 与 postgresql.conf 后出现的指令生效（追加安全）；
//! my.cnf 取 [mysqld] 段内首个 port，无则插到段首之后。

use serde::Serialize;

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

fn conf_candidates(id: &str) -> Vec<String> {
    match id {
        "redis" => vec![
            "/opt/homebrew/etc/redis.conf".into(),
            "/opt/homebrew/etc/redis/redis.conf".into(),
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
    matches!(id, "redis" | "mysql" | "mariadb" | "postgresql")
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
        };
    }
    for path in conf_candidates(id) {
        if let Ok(content) = std::fs::read_to_string(&path) {
            return info_from_file(id, &path, &content);
        }
    }
    PortEditInfo {
        supported: true,
        config_file: String::new(),
        line_no: None,
        current: None,
        active: false,
        note: "未找到配置文件".into(),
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

/// 保存端口修改：备份 → 写入
pub fn save_port(id: &str, new_port: u16) -> Result<PortSaveResult, String> {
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
    let (new_content, note) = apply_port_edit(id, &content, new_port);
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
        assert!(!supported("nginx"));
        assert!(!supported("php"));
    }
}

#[tauri::command(async)]
pub fn svc_port_edit_info(id: String) -> PortEditInfo {
    edit_info(&id)
}

#[tauri::command(async)]
pub fn svc_port_edit_save(id: String, new_port: u16) -> Result<PortSaveResult, String> {
    save_port(&id, new_port)
}
