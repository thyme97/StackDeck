//! PHP 扩展管理：php -m 已加载模块解析 + ini extension= 行可视化 + 托管开关。
//!
//! 设计要点：
//! - 只写自己的托管文件 `conf.d/stackdeck-extensions.ini`，绝不改用户的 php.ini / 其他 conf.d；
//! - 「已加载」以 `php -m` 为准（运行时事实），ini 行是「配置意图」，两者分开展示；
//! - GUI 无 shell PATH，php 按绝对路径探测（util::find_binary）。

use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhpExtReport {
    pub php_found: bool,
    pub bin: String,
    pub version: String,
    pub ini_path: String,
    pub scan_dir: String,
    pub managed_path: String,
    pub ext_dir: String,
    /// php -m 实际已加载
    pub loaded: Vec<String>,
    /// 所有 ini（php.ini + conf.d/*.ini + 托管文件）里 extension= 指到的名字（归一化）
    pub ini_enabled: Vec<String>,
    /// 其中由 StackDeck 托管文件启用的
    pub managed_enabled: Vec<String>,
    /// ini 名字 → 来源文件（展示「由谁启用」）
    pub ini_sources: Vec<(String, String)>,
    /// 扩展目录里存在的 .so（去掉后缀）
    pub available: Vec<String>,
}

/// 归一化扩展名用于匹配：小写、去 .so、空格→下划线（php -m 的 "PDO MySQL" → "pdo_mysql"）
pub fn normalize_ext(name: &str) -> String {
    name.trim()
        .trim_end_matches(".so")
        .trim_matches('"')
        .to_lowercase()
        .replace(' ', "_")
}

/// 解析 `php -m` 输出（跳过 [PHP Modules] / [Zend Modules] 头）
pub fn parse_modules(out: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut list = vec![];
    for line in out.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('[') {
            continue;
        }
        let key = l.to_lowercase();
        if seen.insert(key) {
            list.push(l.to_string());
        }
    }
    list
}

/// 模块名与扩展名是否指同一个东西（处理 "Zend OPcache"↔opcache、"PDO MySQL"↔pdo_mysql）
pub fn module_matches(module: &str, ext: &str) -> bool {
    let m = normalize_ext(module);
    let e = normalize_ext(ext);
    if m == e {
        return true;
    }
    m.trim_start_matches("zend_") == e
}

/// 解析 `php --ini` 输出 → (loaded_ini, scan_dir)
pub fn parse_ini_info(out: &str) -> (Option<String>, Option<String>) {
    let mut loaded = None;
    let mut scan = None;
    for line in out.lines() {
        if let Some(v) = line.strip_prefix("Loaded Configuration File:") {
            let v = v.trim();
            if !v.is_empty() && v != "(none)" {
                loaded = Some(v.to_string());
            }
        } else if let Some(v) = line.strip_prefix("Scan this dir for additional .ini files:") {
            let v = v.trim();
            if !v.is_empty() && v != "(none)" {
                scan = Some(v.to_string());
            }
        }
    }
    (loaded, scan)
}

#[derive(Debug, PartialEq)]
pub struct IniExtRef {
    pub name: String,
    pub zend: bool,
    pub line_no: usize,
}

/// 解析 ini 内容中的 extension= / zend_extension= 行（忽略 ; 注释）
pub fn parse_ini_extensions(content: &str) -> Vec<IniExtRef> {
    let mut out = vec![];
    for (i, line) in content.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with(';') || l.starts_with('#') {
            continue;
        }
        let (zend, rest) = if let Some(r) = l.strip_prefix("zend_extension") {
            (true, r)
        } else if let Some(r) = l.strip_prefix("extension") {
            (false, r)
        } else {
            continue;
        };
        let rest = rest.trim_start();
        if !rest.starts_with('=') {
            continue;
        }
        let name = rest[1..].trim().trim_matches('"').trim_matches('\'');
        if name.is_empty() || name.starts_with('/') {
            continue; // 绝对路径 .so 不进列表（非标准扩展名场景）
        }
        out.push(IniExtRef {
            name: name.to_string(),
            zend,
            line_no: i + 1,
        });
    }
    out
}

/// 托管 ini 路径：scan_dir（或 loaded ini 的父目录）/conf.d/stackdeck-extensions.ini
pub fn managed_ini_path(scan_dir: Option<&str>, loaded_ini: Option<&str>) -> Option<PathBuf> {
    if let Some(dir) = scan_dir {
        return Some(Path::new(dir).join("conf.d").join("stackdeck-extensions.ini"));
    }
    let ini = loaded_ini?;
    let parent = Path::new(ini).parent()?;
    Some(parent.join("conf.d").join("stackdeck-extensions.ini"))
}

/// 从目录列表中提取可用扩展名（*.so 去后缀）
pub fn parse_so_files(names: &[String]) -> Vec<String> {
    let mut list = vec![];
    for n in names {
        if let Some(stem) = n.strip_suffix(".so") {
            if !stem.is_empty() {
                list.push(stem.to_string());
            }
        }
    }
    list
}

const MANAGED_HEADER: &str = "#; Managed by StackDeck — 此文件由 StackDeck 扩展管理维护，请勿手工编辑\n";

/// 生成开启后的托管 ini 内容：末尾追加 `extension=<name>.so`（已存在则原样返回）
pub fn managed_enable(content: &str, name: &str) -> String {
    let want = format!("extension={}.so", name);
    let already = parse_ini_extensions(content)
        .iter()
        .any(|r| normalize_ext(&r.name) == normalize_ext(name));
    if already {
        return content.to_string();
    }
    let mut out = content.to_string();
    if !out.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    if !content.contains("Managed by StackDeck") {
        out.push_str(MANAGED_HEADER);
    }
    out.push_str(&want);
    out.push('\n');
    out
}

/// 生成关闭后的托管 ini 内容：删除 `extension=<name>.so` / `extension=<name>` 行
pub fn managed_disable(content: &str, name: &str) -> String {
    let target = normalize_ext(name);
    let mut out = String::new();
    for line in content.lines() {
        let l = line.trim();
        if let Some(r) = l.strip_prefix("extension") {
            let r = r.trim_start().strip_prefix('=').unwrap_or("").trim();
            if normalize_ext(r) == target {
                continue; // 跳过该行 = 删除
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn run_php(bin: &str, args: &[&str]) -> Option<String> {
    let out = std::process::Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

fn read_text(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

/// 汇总 PHP 扩展全景（php 未找到时 phpFound=false）
pub fn collect_report() -> PhpExtReport {
    let empty = PhpExtReport {
        php_found: false,
        bin: String::new(),
        version: String::new(),
        ini_path: String::new(),
        scan_dir: String::new(),
        managed_path: String::new(),
        ext_dir: String::new(),
        loaded: vec![],
        ini_enabled: vec![],
        managed_enabled: vec![],
        ini_sources: vec![],
        available: vec![],
    };
    let Some(bin) = crate::util::find_binary("php", true) else {
        return empty;
    };
    let bin_str = bin.to_string_lossy().to_string();
    let Some(mod_out) = run_php(&bin_str, &["-m"]) else {
        return empty;
    };
    let loaded = parse_modules(&mod_out);
    let version = run_php(&bin_str, &["-r", "echo PHP_VERSION;"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let ini_out = run_php(&bin_str, &["--ini"]).unwrap_or_default();
    let (loaded_ini, scan_dir) = parse_ini_info(&ini_out);
    let ext_dir = run_php(&bin_str, &["-r", "echo ini_get(\"extension_dir\");"])
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    // 收集所有 ini 内容：loaded php.ini + scan dir 下的 *.ini
    let mut ini_contents: Vec<(String, String)> = vec![];
    if let Some(ini) = &loaded_ini {
        if let Some(c) = read_text(Path::new(ini)) {
            ini_contents.push((ini.clone(), c));
        }
    }
    if let Some(dir) = &scan_dir {
        if let Ok(rd) = std::fs::read_dir(dir) {
            let mut paths: Vec<PathBuf> = rd
                .filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "ini").unwrap_or(false))
                .collect();
            paths.sort();
            for p in paths {
                if let Some(c) = read_text(&p) {
                    ini_contents.push((p.to_string_lossy().to_string(), c));
                }
            }
        }
    }

    let mut ini_enabled = vec![];
    let mut ini_sources = vec![];
    let mut seen = std::collections::HashSet::new();
    for (file, content) in &ini_contents {
        for r in parse_ini_extensions(content) {
            let key = normalize_ext(&r.name);
            if seen.insert(key.clone()) {
                ini_enabled.push(r.name.clone());
                ini_sources.push((r.name.clone(), file.clone()));
            }
        }
    }

    let managed_path = managed_ini_path(scan_dir.as_deref(), loaded_ini.as_deref());
    let managed_content = managed_path.as_deref().and_then(read_text).unwrap_or_default();
    let managed_enabled: Vec<String> = parse_ini_extensions(&managed_content)
        .iter()
        .map(|r| r.name.clone())
        .collect();

    let available: Vec<String> = if ext_dir.is_empty() {
        vec![]
    } else {
        match std::fs::read_dir(&ext_dir) {
            Ok(rd) => {
                let mut names: Vec<String> = rd
                    .filter_map(|e| e.ok())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect();
                names.sort();
                parse_so_files(&names)
            }
            Err(_) => vec![],
        }
    };

    PhpExtReport {
        php_found: true,
        bin: bin_str,
        version,
        ini_path: loaded_ini.unwrap_or_default(),
        scan_dir: scan_dir.unwrap_or_default(),
        managed_path: managed_path
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        ext_dir,
        loaded,
        ini_enabled,
        managed_enabled,
        ini_sources,
        available,
    }
}

/// 扩展名合法性：字母数字下划线连字符（防路径注入）
pub fn valid_ext_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '+')
}

/// 启用/停用扩展：只写托管 ini。返回 (ok, 提示)
pub fn toggle(name: &str, enable: bool) -> Result<(bool, String), String> {
    if !valid_ext_name(name) {
        return Err(format!("非法扩展名: {name}"));
    }
    let report = collect_report();
    if !report.php_found {
        return Err("未找到 PHP，请先安装".into());
    }
    let Some(managed) = report.managed_path.strip_prefix("").filter(|s| !s.is_empty()) else {
        return Err("无法定位 ini 扫描目录（conf.d）".into());
    };
    let path = Path::new(managed);
    let content = read_text(path).unwrap_or_default();
    let new_content = if enable {
        managed_enable(&content, name)
    } else {
        managed_disable(&content, name)
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建 conf.d 失败: {e}"))?;
    }
    std::fs::write(path, new_content).map_err(|e| format!("写入失败: {e}"))?;
    if enable {
        let loaded = report
            .loaded
            .iter()
            .any(|m| module_matches(m, name));
        let note = if loaded {
            format!("{name} 已在托管 ini 中（此前已加载）")
        } else {
            format!(
                "{name} 已写入 stackdeck-extensions.ini，CLI 立即生效；Web（php-fpm）需重启 PHP 后生效"
            )
        };
        Ok((true, note))
    } else {
        let elsewhere = report
            .ini_sources
            .iter()
            .any(|(n, f)| normalize_ext(n) == normalize_ext(name) && !f.ends_with("stackdeck-extensions.ini"));
        let note = if elsewhere {
            format!("{name} 已从托管 ini 移除，但 php.ini/conf.d 其他文件仍在启用它，请手动处理")
        } else {
            format!("{name} 已停用，CLI 立即生效；Web（php-fpm）需重启 PHP 后生效")
        };
        Ok((true, note))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_modules() {
        let out = "[PHP Modules]\nbcmath\nCalendar\ncurl\n\n[Zend Modules]\nZend OPcache\nXdebug\n";
        let m = parse_modules(out);
        assert_eq!(m, vec!["bcmath", "Calendar", "curl", "Zend OPcache", "Xdebug"]);
        // 空输出与重复
        assert!(parse_modules("").is_empty());
        assert_eq!(parse_modules("a\na\n"), vec!["a"]);
    }

    #[test]
    fn test_module_matches() {
        assert!(module_matches("PDO MySQL", "pdo_mysql.so"));
        assert!(module_matches("Zend OPcache", "opcache.so"));
        assert!(module_matches("curl", "curl"));
        assert!(!module_matches("curl", "redis"));
    }

    #[test]
    fn test_parse_ini_info() {
        let out = "Configuration File (php.ini) Path: /opt/homebrew/etc/php/8.3\n\
                   Loaded Configuration File:         /opt/homebrew/etc/php/8.3/php.ini\n\
                   Scan this dir for additional .ini files: /opt/homebrew/etc/php/8.3/conf.d\n\
                   Additional .ini files parsed:      /opt/homebrew/etc/php/8.3/conf.d/ext-opcache.ini\n";
        let (loaded, scan) = parse_ini_info(out);
        assert_eq!(loaded.as_deref(), Some("/opt/homebrew/etc/php/8.3/php.ini"));
        assert_eq!(scan.as_deref(), Some("/opt/homebrew/etc/php/8.3/conf.d"));
        let (l2, s2) = parse_ini_info("Loaded Configuration File: (none)\n");
        assert_eq!(l2, None);
        assert_eq!(s2, None);
    }

    #[test]
    fn test_parse_ini_extensions() {
        let ini = "; comment\nextension=redis.so\nzend_extension = \"xdebug.so\"\n\
                   extension=imagick\n;extension=disabled.so\nextension=/abs/path.so\ndisplay_errors=On\n";
        let refs = parse_ini_extensions(ini);
        assert_eq!(refs.len(), 3);
        assert_eq!(refs[0].name, "redis.so");
        assert!(!refs[0].zend);
        assert_eq!(refs[1].name, "xdebug.so");
        assert!(refs[1].zend);
        assert_eq!(refs[2].name, "imagick");
    }

    #[test]
    fn test_managed_ini_path() {
        let p = managed_ini_path(Some("/opt/homebrew/etc/php/8.3/conf.d"), None).unwrap();
        assert!(p.ends_with("conf.d/stackdeck-extensions.ini"));
        let p2 = managed_ini_path(None, Some("/opt/homebrew/etc/php/8.3/php.ini")).unwrap();
        assert!(p2.ends_with("conf.d/stackdeck-extensions.ini"));
        assert!(managed_ini_path(None, None).is_none());
    }

    #[test]
    fn test_managed_enable_disable_roundtrip() {
        let base = "; php.ini-ish\nmemory_limit=512M\n";
        let enabled = managed_enable(base, "redis");
        assert!(enabled.contains("extension=redis.so"));
        assert!(enabled.contains("Managed by StackDeck"));
        // 重复启用不重复追加
        let again = managed_enable(&enabled, "redis");
        assert_eq!(again.matches("extension=redis.so").count(), 1);
        // 关闭移除该行，保留其他内容
        let disabled = managed_disable(&enabled, "redis");
        assert!(!disabled.contains("extension=redis.so"));
        assert!(disabled.contains("memory_limit=512M"));
        // 关闭其他扩展不影响
        assert!(managed_disable(&enabled, "imagick").contains("extension=redis.so"));
    }

    #[test]
    fn test_parse_so_files() {
        let names: Vec<String> = vec!["redis.so", "imagick.so", "README", ".so", "xdebug.so"]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(parse_so_files(&names), vec!["redis", "imagick", "xdebug"]);
    }

    #[test]
    fn test_valid_ext_name() {
        assert!(valid_ext_name("redis"));
        assert!(valid_ext_name("pdo_mysql"));
        assert!(valid_ext_name("some-ext2"));
        assert!(!valid_ext_name(""));
        assert!(!valid_ext_name("../evil"));
        assert!(!valid_ext_name("a b"));
        assert!(!valid_ext_name("a;rm"));
        assert!(!valid_ext_name(&"x".repeat(65)));
    }

    #[test]
    fn test_normalize_ext() {
        assert_eq!(normalize_ext("Redis.so"), "redis");
        assert_eq!(normalize_ext("\"xdebug\""), "xdebug");
        assert_eq!(normalize_ext("PDO MySQL"), "pdo_mysql");
    }
}

#[tauri::command(async)]
pub fn php_ext_list() -> Result<PhpExtReport, String> {
    Ok(collect_report())
}

#[tauri::command(async)]
pub fn php_ext_toggle(name: String, enable: bool) -> Result<(bool, String), String> {
    toggle(&name, enable)
}
