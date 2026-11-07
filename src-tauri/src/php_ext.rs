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

/// 托管 conf.d ini 通用路径：scan_dir（或 loaded ini 的父目录）/conf.d/<file>
fn confd_ini_path(scan_dir: Option<&str>, loaded_ini: Option<&str>, file: &str) -> Option<PathBuf> {
    if let Some(dir) = scan_dir {
        return Some(Path::new(dir).join("conf.d").join(file));
    }
    let ini = loaded_ini?;
    let parent = Path::new(ini).parent()?;
    Some(parent.join("conf.d").join(file))
}

/// 扩展托管 ini 路径
pub fn managed_ini_path(scan_dir: Option<&str>, loaded_ini: Option<&str>) -> Option<PathBuf> {
    confd_ini_path(scan_dir, loaded_ini, "stackdeck-extensions.ini")
}

/// 调优托管 ini 路径（M6，与扩展托管同目录、不同名）
pub fn tuning_ini_path(scan_dir: Option<&str>, loaded_ini: Option<&str>) -> Option<PathBuf> {
    confd_ini_path(scan_dir, loaded_ini, "stackdeck-tuning.ini")
}

// ---------------------------------------------------------------------------
// 运行参数调优（M6）：只写托管 stackdeck-tuning.ini，绝不改用户 php.ini
// ---------------------------------------------------------------------------

/// 可调参数白名单：键 + 默认值提示
pub const TUNING_KEYS: &[(&str, &str)] = &[
    ("memory_limit", "256M"),
    ("upload_max_filesize", "64M"),
    ("post_max_size", "64M"),
    ("max_execution_time", "120"),
];

const TUNING_HEADER: &str =
    "#; Managed by StackDeck — 运行参数调优（内存/上传/超时），请勿手工编辑；删除行恢复 php.ini 默认\n";

/// 调优值合法性（纯函数）：字节类 = 数字+可选 K/M/G 后缀；时间类 = 纯数字；两者均可 -1
pub fn valid_tuning_value(key: &str, val: &str) -> bool {
    if val == "-1" {
        return true;
    }
    if val.is_empty() {
        return false;
    }
    let all_digits = val.chars().all(|c| c.is_ascii_digit());
    match key {
        "max_execution_time" => all_digits,
        _ => {
            let trimmed = match val.chars().last() {
                Some('K' | 'M' | 'G' | 'k' | 'm' | 'g') => &val[..val.len() - 1],
                _ => val,
            };
            !trimmed.is_empty() && trimmed.chars().all(|ch| ch.is_ascii_digit())
        }
    }
}

/// 解析托管 ini 的 key=value 行（纯函数；忽略注释与空行）
pub fn parse_managed_kv(content: &str) -> Vec<(String, String)> {
    content
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with(';') || l.starts_with('#') {
                return None;
            }
            let (k, v) = l.split_once('=')?;
            Some((k.trim().to_string(), v.trim().to_string()))
        })
        .collect()
}

/// 探测 php 运行时：绝对路径 + loaded ini + scan dir
fn php_runtime() -> Option<(String, Option<String>, Option<String>)> {
    let bin = crate::util::find_binary("php", true)?;
    let bin_str = bin.to_string_lossy().into_owned();
    let ini_out = run_php(&bin_str, &["--ini"]).unwrap_or_default();
    let (loaded_ini, scan_dir) = parse_ini_info(&ini_out);
    Some((bin_str, loaded_ini, scan_dir))
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TuningEntry {
    pub key: String,
    /// 当前生效值（php -r ini_get）
    pub value: String,
    /// 是否由 StackDeck 托管 ini 设置
    pub managed: bool,
    /// 默认值提示
    pub hint: String,
}

/// 当前调优参数：生效值 + 托管标记
#[tauri::command(async)]
pub fn php_tuning_get() -> Result<Vec<TuningEntry>, String> {
    let Some((bin, loaded_ini, scan_dir)) = php_runtime() else {
        return Err("未找到 php，请先安装并启动 PHP 服务".into());
    };
    let managed: Vec<(String, String)> =
        tuning_ini_path(loaded_ini.as_deref(), scan_dir.as_deref())
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|c| parse_managed_kv(&c))
            .unwrap_or_default();
    let mut out = vec![];
    for (key, hint) in TUNING_KEYS {
        let value = run_php(&bin, &["-r", &format!("echo (string) ini_get(\"{key}\");")])
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        let managed = managed.iter().any(|(k, _)| k == key);
        out.push(TuningEntry {
            key: (*key).into(),
            value,
            managed,
            hint: (*hint).into(),
        });
    }
    Ok(out)
}

/// 写入调优托管 ini（白名单键 + 值校验；值传空串 = 从托管中移除该键，恢复 php.ini 默认）
#[tauri::command(async)]
pub fn php_tuning_set(values: std::collections::HashMap<String, String>) -> Result<String, String> {
    let Some((_, loaded_ini, scan_dir)) = php_runtime() else {
        return Err("未找到 php，请先安装并启动 PHP 服务".into());
    };
    let Some(path) = tuning_ini_path(loaded_ini.as_deref(), scan_dir.as_deref()) else {
        return Err("无法定位 ini 扫描目录（conf.d）".into());
    };
    // 本次未提交的既有托管键原样保留
    let old = std::fs::read_to_string(&path)
        .map(|c| parse_managed_kv(&c))
        .unwrap_or_default();
    let mut kept: Vec<(String, String)> = old
        .into_iter()
        .filter(|(k, _)| !values.contains_key(k))
        .collect();
    for (k, v) in &values {
        if !TUNING_KEYS.iter().any(|(tk, _)| tk == k) {
            return Err(format!("不支持的调优参数: {k}"));
        }
        let v = v.trim();
        if v.is_empty() {
            continue; // 空 = 移除该键
        }
        if !valid_tuning_value(k, v) {
            return Err(format!(
                "{k} 的值不合法: {v}（字节类如 256M，时间类为秒数，均可 -1）"
            ));
        }
        kept.retain(|(ek, _)| ek != k);
        kept.push((k.clone(), v.to_string()));
    }
    kept.sort();
    let mut content = String::from(TUNING_HEADER);
    for (k, v) in &kept {
        content.push_str(&format!("{k}={v}\n"));
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建 conf.d 失败: {e}"))?;
    }
    std::fs::write(&path, &content).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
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

const MANAGED_HEADER: &str =
    "#; Managed by StackDeck — 此文件由 StackDeck 扩展管理维护，请勿手工编辑\n";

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
    let managed_content = managed_path
        .as_deref()
        .and_then(read_text)
        .unwrap_or_default();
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
    let Some(managed) = report
        .managed_path
        .strip_prefix("")
        .filter(|s| !s.is_empty())
    else {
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
        let loaded = report.loaded.iter().any(|m| module_matches(m, name));
        let note = if loaded {
            format!("{name} 已在托管 ini 中（此前已加载）")
        } else {
            format!(
                "{name} 已写入 stackdeck-extensions.ini，CLI 立即生效；Web（php-fpm）需重启 PHP 后生效"
            )
        };
        Ok((true, note))
    } else {
        let elsewhere = report.ini_sources.iter().any(|(n, f)| {
            normalize_ext(n) == normalize_ext(name) && !f.ends_with("stackdeck-extensions.ini")
        });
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
    fn test_valid_tuning_value() {
        assert!(valid_tuning_value("memory_limit", "256M"));
        assert!(valid_tuning_value("memory_limit", "1G"));
        assert!(valid_tuning_value("memory_limit", "-1"));
        assert!(!valid_tuning_value("memory_limit", "256X"));
        assert!(!valid_tuning_value("memory_limit", ""));
        assert!(!valid_tuning_value("max_execution_time", "30s"));
        assert!(valid_tuning_value("max_execution_time", "300"));
    }

    #[test]
    fn test_parse_managed_kv() {
        let kv = parse_managed_kv("; c\n\nmemory_limit=512M\nmax_execution_time = 300\n");
        assert_eq!(kv.len(), 2);
        assert_eq!(kv[0], ("memory_limit".into(), "512M".into()));
        assert_eq!(kv[1], ("max_execution_time".into(), "300".into()));
    }

    #[test]
    #[cfg(not(target_os = "windows"))]
    fn test_tuning_ini_path() {
        let p = tuning_ini_path(Some("/opt/homebrew/etc/php/8.3"), None).unwrap();
        assert!(p.to_string_lossy().ends_with("conf.d/stackdeck-tuning.ini"));
        let q = tuning_ini_path(None, Some("/etc/php.ini")).unwrap();
        assert!(q.to_string_lossy().ends_with("conf.d/stackdeck-tuning.ini"));
        assert!(tuning_ini_path(None, None).is_none());
    }

    #[test]
    fn test_parse_modules() {
        let out = "[PHP Modules]\nbcmath\nCalendar\ncurl\n\n[Zend Modules]\nZend OPcache\nXdebug\n";
        let m = parse_modules(out);
        assert_eq!(
            m,
            vec!["bcmath", "Calendar", "curl", "Zend OPcache", "Xdebug"]
        );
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
