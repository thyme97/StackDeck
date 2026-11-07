//! Hosts 多方案切换（P2）：把当前 /etc/hosts 存为命名方案（开发/测试/生产），
//! 一键读回方案内容（由前端走 write_hosts 走管理员授权 + 自动备份通道）。
//! 方案文件：<app_data>/hosts-profiles/<name>.hosts

use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostsProfile {
    pub name: String,
    pub saved_at_ms: u64,
    pub entry_count: usize,
}

/// 方案名白名单：字母数字下划线连字符，1~32
pub fn valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 32
        && name
            .chars()
            .next()
            .map(|c| c.is_ascii_alphanumeric() || c == '_')
            .unwrap_or(false)
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn profiles_dir() -> std::path::PathBuf {
    crate::mcp_data_dir().join("hosts-profiles")
}

fn profile_path(name: &str) -> std::path::PathBuf {
    profiles_dir().join(format!("{name}.hosts"))
}

/// 列出全部方案（按保存时间倒序）
pub fn list_profiles() -> Vec<HostsProfile> {
    let Ok(rd) = std::fs::read_dir(profiles_dir()) else {
        return vec![];
    };
    let mut out: Vec<HostsProfile> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            let name = name.strip_suffix(".hosts")?.to_string();
            let meta = e.metadata().ok()?;
            let saved_at_ms = meta
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_millis() as u64;
            let entry_count = std::fs::read_to_string(e.path())
                .map(|c| {
                    crate::hosts::parse_hosts(&c)
                        .iter()
                        .filter(|x| x.enabled)
                        .count()
                })
                .unwrap_or(0);
            Some(HostsProfile {
                name,
                saved_at_ms,
                entry_count,
            })
        })
        .collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.saved_at_ms));
    out
}

/// 保存当前 /etc/hosts 为方案（同名覆盖）
/// M47：列全部方案内容（数据迁移用）
pub fn list_profile_contents() -> Vec<(String, String)> {
    list_profiles()
        .into_iter()
        .filter_map(|p| read_profile(&p.name).ok().map(|c| (p.name, c)))
        .collect()
}

/// M47：按内容写方案（数据迁移导入用；非法名拒绝）
pub fn save_profile_content(name: &str, content: &str) -> Result<(), String> {
    if !valid_profile_name(name) {
        return Err(format!("非法方案名: {name}"));
    }
    let dir = profiles_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    std::fs::write(profile_path(name), content).map_err(|e| format!("写入失败: {e}"))?;
    Ok(())
}

pub fn save_profile(name: &str) -> Result<HostsProfile, String> {
    if !valid_profile_name(name) {
        return Err(format!(
            "非法方案名: {name}（字母/数字/下划线/连字符，≤32）"
        ));
    }
    let raw = crate::hosts::read_hosts().raw;
    let dir = profiles_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    std::fs::write(profile_path(name), raw).map_err(|e| format!("写入失败: {e}"))?;
    list_profiles()
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| "保存后读取失败".into())
}

/// 读取方案原文（供前端 write_hosts 应用）
pub fn read_profile(name: &str) -> Result<String, String> {
    if !valid_profile_name(name) {
        return Err(format!("非法方案名: {name}"));
    }
    std::fs::read_to_string(profile_path(name)).map_err(|_| format!("方案 {name} 不存在"))
}

/// 删除方案
pub fn delete_profile(name: &str) -> Result<(), String> {
    if !valid_profile_name(name) {
        return Err(format!("非法方案名: {name}"));
    }
    std::fs::remove_file(profile_path(name)).map_err(|_| format!("方案 {name} 不存在"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_profile_name() {
        assert!(valid_profile_name("dev"));
        assert!(valid_profile_name("test-env_2"));
        assert!(valid_profile_name("_prod"));
        assert!(valid_profile_name("2dev")); // 仅文件名标签，允许数字开头
        assert!(!valid_profile_name(""));
        assert!(!valid_profile_name("a b"));
        assert!(!valid_profile_name("../evil"));
        assert!(!valid_profile_name(&"x".repeat(33)));
    }
}

#[tauri::command(async)]
pub fn hosts_profiles() -> Vec<HostsProfile> {
    list_profiles()
}

#[tauri::command(async)]
pub fn hosts_profile_save(name: String) -> Result<HostsProfile, String> {
    save_profile(&name)
}

#[tauri::command(async)]
pub fn hosts_profile_read(name: String) -> Result<String, String> {
    read_profile(&name)
}

#[tauri::command(async)]
pub fn hosts_profile_delete(name: String) -> Result<(), String> {
    delete_profile(&name)
}

/// 导入方案（J18）：直接写入内容为指定名称的方案（与导出对称，粘回即导入）
#[tauri::command(async)]
pub fn hosts_profile_import(name: String, content: String) -> Result<HostsProfile, String> {
    if !valid_profile_name(&name) {
        return Err(format!(
            "非法方案名: {name}（字母/数字/下划线/连字符，≤32）"
        ));
    }
    if content.trim().is_empty() {
        return Err("剪贴板内容为空".into());
    }
    if content.len() > 1024 * 1024 {
        return Err("内容过大（>1MB）".into());
    }
    let dir = profiles_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    std::fs::write(profile_path(&name), &content).map_err(|e| format!("写入失败: {e}"))?;
    list_profiles()
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| "导入后读取失败".into())
}

/// 读取方案内容（I3：导出/分享用）
#[tauri::command(async)]
pub fn hosts_profile_content(name: String) -> Result<String, String> {
    if !valid_profile_name(&name) {
        return Err(format!("非法方案名: {name}"));
    }
    std::fs::read_to_string(profile_path(&name)).map_err(|e| format!("读取方案失败: {e}"))
}
