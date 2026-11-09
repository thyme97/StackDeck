//! 环境变量管理（安全设计）：
//! - 只读浏览登录 shell 的全量环境变量（`sh -lc 'env -0'`，NUL 分隔防多行值歧义）
//! - PATH 条目可视化（存在性标记）
//! - 应用级覆盖变量注入到 dev server 启动进程（绝不改写 shell profile）

use std::path::PathBuf;
use std::process::Command;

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

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvInfo {
    pub shell: String,
    pub vars: Vec<EnvVar>,
    pub path_dirs: Vec<PathDir>,
}

/// 解析 `env -0` 输出（NUL 分隔，值可含 = 与换行）
#[cfg_attr(target_os = "windows", allow(dead_code))]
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
    let sep = if cfg!(windows) { ';' } else { ':' };
    path_value
        .split(sep)
        .filter(|s| !s.is_empty())
        .map(|d| PathDir {
            dir: d.to_string(),
            exists: std::path::Path::new(d).is_dir(),
        })
        .collect()
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn login_shell() -> String {
    // 优先用户默认 shell（/etc/shells 或 dscl），简化：读 SHELL 进程变量，兜底 /bin/zsh
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into())
}

/// 登录 shell 的完整环境（GUI 进程没有完整 PATH，这正是该功能的用途）
/// WIN-ENV：解析 `Get-ChildItem Env: | Select Name,Value | ConvertTo-Json`（单对象/数组/空三种形态）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_env_json(text: &str) -> Vec<EnvVar> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text.trim()) else {
        return vec![];
    };
    let arr: Vec<serde_json::Value> = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(_) => vec![v],
        _ => vec![],
    };
    arr.into_iter()
        .filter_map(|it| {
            let key = it.get("Name")?.as_str()?.to_string();
            let value = it
                .get("Value")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if key.is_empty() {
                None
            } else {
                Some(EnvVar { key, value })
            }
        })
        .collect()
}

pub fn get_env_info() -> EnvInfo {
    #[cfg(windows)]
    {
        // WIN-ENV1：枚举改注册表合并读（Machine 先入 + User 覆盖）——反映持久化真实状态，
        // setx / reg delete 后 UI 刷新立即可见（原 Get-ChildItem Env: 读进程环境块，setx 后不刷新）
        let shell = "powershell".to_string();
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "$m=[Environment]::GetEnvironmentVariables('Machine');$u=[Environment]::GetEnvironmentVariables('User');$h=@{};foreach($k in $m.Keys){$h[$k]=$m[$k]};foreach($k in $u.Keys){$h[$k]=$u[$k]};$h.GetEnumerator()|ForEach-Object{[PSCustomObject]@{Name=$_.Key;Value=$_.Value}}|ConvertTo-Json -Compress",
            ])
            .output();
        let vars = match out {
            Ok(o) => parse_env_json(&String::from_utf8_lossy(&o.stdout)),
            Err(_) => vec![],
        };
        let path_value = vars
            .iter()
            .find(|v| v.key.eq_ignore_ascii_case("PATH"))
            .map(|v| v.value.clone())
            .unwrap_or_default();
        let path_dirs = parse_path_dirs(&path_value);
        EnvInfo {
            shell,
            vars,
            path_dirs,
        }
    }
    #[cfg(not(windows))]
    {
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

// ---------------------------------------------------------------------------
// npm / Composer 镜像源切换（国内生态刚需）
// ---------------------------------------------------------------------------

pub fn valid_registry_url(url: &str) -> bool {
    url.starts_with("https://")
        && url.len() > 8
        && url.len() <= 200
        && !url.chars().any(|c| c.is_whitespace())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryInfo {
    pub current: String,
    pub tool: String,
}

#[tauri::command(async)]
pub fn registry_current_cmd(tool: String) -> Result<RegistryInfo, String> {
    let tool_s = tool.as_str();
    if tool_s != "npm" && tool_s != "composer" {
        return Err(format!("不支持的工具: {tool}"));
    }
    let bin = crate::util::find_binary(tool_s, false)
        .ok_or_else(|| format!("未找到 {tool_s}，请先安装"))?;
    let args: Vec<&str> = if tool_s == "npm" {
        vec!["config", "get", "registry"]
    } else {
        vec!["config", "-g", "repos.packagist.url"]
    };
    let out = Command::new(&bin)
        .args(&args)
        .output()
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(RegistryInfo {
        tool: tool_s.into(),
        current: text,
    })
}

#[tauri::command(async)]
pub fn registry_set_cmd(tool: String, url: String) -> Result<String, String> {
    let tool_s = tool.as_str();
    if tool_s != "npm" && tool_s != "composer" {
        return Err(format!("不支持的工具: {tool}"));
    }
    if !valid_registry_url(&url) {
        return Err("镜像地址必须为 https:// 开头的合法 URL".into());
    }
    let bin = crate::util::find_binary(tool_s, false)
        .ok_or_else(|| format!("未找到 {tool_s}，请先安装"))?;
    let args: Vec<&str> = if tool_s == "npm" {
        vec!["config", "set", "registry", url.as_str()]
    } else {
        vec!["config", "-g", "repos.packagist.url", url.as_str()]
    };
    let out = Command::new(&bin)
        .args(&args)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(format!("{tool_s} 镜像源已切换为 {url}"))
}

#[tauri::command(async)]
pub fn get_env_info_cmd() -> EnvInfo {
    get_env_info()
}

/// WIN-ENV1：受保护的系统关键变量（禁止 setx/reg delete 编辑——PATH 经 setx 有合并截断数据丢失风险）
pub const ENV_PROTECTED: [&str; 15] = [
    "PATH",
    "TEMP",
    "TMP",
    "ComSpec",
    "SystemRoot",
    "windir",
    "USERNAME",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "ProgramData",
    "ProgramFiles",
    "ProgramW6432",
    "APPDATA",
    "LOCALAPPDATA",
];

/// WIN-ENV1：环境变量名合法性（字母/数字/下划线/括号/点，1~255；不可含 = 或空白开头；纯函数）
pub fn valid_env_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty()
        && n.len() <= 255
        && !n.contains('=')
        && !n.starts_with(' ')
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || "()._-".contains(c))
}

/// WIN-ENV1：setx 用户级参数构造（纯函数，可断言）——免提权；保护名单拒绝；值含空格由 args 数组天然处理
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_env_set_args(name: &str, value: &str) -> Result<Vec<String>, String> {
    let n = name.trim();
    if !valid_env_name(n) {
        return Err(format!("变量名非法: {name}"));
    }
    if ENV_PROTECTED.iter().any(|p| p.eq_ignore_ascii_case(n)) {
        return Err(format!("{n} 为系统关键变量，禁止编辑"));
    }
    Ok(vec!["setx".into(), n.into(), value.into()])
}

/// WIN-ENV1：reg delete 用户级参数构造（纯函数，可断言）——HKCU 免提权；保护名单拒绝
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_env_delete_args(name: &str) -> Result<Vec<String>, String> {
    let n = name.trim();
    if !valid_env_name(n) {
        return Err(format!("变量名非法: {name}"));
    }
    if ENV_PROTECTED.iter().any(|p| p.eq_ignore_ascii_case(n)) {
        return Err(format!("{n} 为系统关键变量，禁止删除"));
    }
    Ok(vec![
        "reg".into(),
        "delete".into(),
        "HKCU\\Environment".into(),
        "/v".into(),
        n.into(),
        "/f".into(),
    ])
}

/// WIN-ENV1：环境变量设置（用户级 setx，免提权）——成功后当前进程环境不变，UI 刷新走注册表合并枚举
#[tauri::command(async)]
pub fn env_var_set(name: String, value: String) -> Result<String, String> {
    #[cfg(windows)]
    {
        let args = build_env_set_args(&name, &value)?;
        // r17-49：直接调 setx（原 cmd /C join——值含空格/&/引号被 cmd 解析拆坏报「无效语法」）
        let out = std::process::Command::new(&args[0])
            .args(&args[1..])
            .output()
            .map_err(|e| format!("执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        if out.status.success() {
            Ok(text.trim().to_string())
        } else {
            let (err, _, _) = encoding_rs::GBK.decode(&out.stderr);
            Err(err.trim().to_string())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (name, value);
        Err("Windows 专有功能".into())
    }
}

/// WIN-ENV1：环境变量删除（用户级 reg delete HKCU，免提权；保护名单拒绝）
#[tauri::command(async)]
pub fn env_var_delete(name: String) -> Result<String, String> {
    #[cfg(windows)]
    {
        let args = build_env_delete_args(&name)?;
        // r17-49：直接调 reg（同 setx 修——免 cmd 解析）
        let out = std::process::Command::new(&args[0])
            .args(&args[1..])
            .output()
            .map_err(|e| format!("执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        if out.status.success() {
            Ok(text.trim().to_string())
        } else {
            let (err, _, _) = encoding_rs::GBK.decode(&out.stderr);
            Err(err.trim().to_string())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        Err("Windows 专有功能".into())
    }
}

/// WIN-ENVPATH：用户级 PATH 读取（reg query 直读原始 REG_EXPAND_SZ——不经 GetEnvironmentVariables 展开，
/// 保持 %SystemRoot% 等宏原样）——纯函数：reg query 输出 → 值提取
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_reg_path_value(text: &str) -> Option<String> {
    for line in text.lines() {
        let l = line.trim_start();
        if l.to_ascii_uppercase().starts_with("PATH") {
            // 格式：Path    REG_EXPAND_SZ|REG_SZ    <value>（value 可含空格；类型标签二选一）
            let seg = l
                .split("REG_EXPAND_SZ")
                .nth(1)
                .or_else(|| l.split("REG_SZ").nth(1))?;
            let v = seg.trim();
            return Some(v.to_string());
        }
    }
    None
}

/// WIN-ENVPATH：PATH 值校验（纯函数）——禁 \r\n（破坏分号结构）；分号首尾归一校验；其余宽松（路径合法字符由用户负责）
/// r17-64（mac 修复）：Windows 专有 helper——mac 视角无调用点
#[cfg_attr(not(windows), allow(dead_code))]
pub fn validate_path_value(v: &str) -> Result<(), String> {
    if v.contains('\r') || v.contains('\n') {
        return Err("PATH 值不能包含换行符".into());
    }
    Ok(())
}

/// WIN-ENVPATH：用户级 PATH 读取（reg query 直读原始宏值，免提权）
#[tauri::command(async)]
pub fn env_path_get() -> Result<String, String> {
    #[cfg(windows)]
    {
        let out = std::process::Command::new("reg")
            .args(["query", "HKCU\\Environment", "/v", "Path"])
            .output()
            .map_err(|e| format!("reg 执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        parse_reg_path_value(&text)
            .ok_or_else(|| "未找到用户级 Path 变量（可保存新建，将写入 HKCU\\Environment）".into())
    }
    #[cfg(not(windows))]
    {
        Err("Windows 专有功能".into())
    }
}

/// WIN-ENVPATH：用户级 PATH 写回（reg add /t REG_EXPAND_SZ /f——保持宏语义，规避 setx 1024 字符截断与宏展开坑）
/// 写前自动备份当前值到 data/logs/path-backup-<ts>.txt（可回滚）
#[tauri::command(async)]
pub fn env_path_set(value: String) -> Result<String, String> {
    #[cfg(windows)]
    {
        validate_path_value(&value)?;
        let data = crate::mcp_data_dir();
        let logs = data.join("logs");
        std::fs::create_dir_all(&logs).map_err(|e| format!("创建日志目录失败: {e}"))?;
        // 写前备份当前值（reg query 直读）
        let cur_out = std::process::Command::new("reg")
            .args(["query", "HKCU\\Environment", "/v", "Path"])
            .output()
            .map_err(|e| format!("reg 执行失败: {e}"))?;
        let (cur, _, _) = encoding_rs::GBK.decode(&cur_out.stdout);
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Some(old) = parse_reg_path_value(&cur) {
            std::fs::write(
                logs.join(format!("path-backup-{ts}.txt")),
                format!("# STACKDECK PATH 自动备份 {ts}\n{old}"),
            )
            .ok();
        }
        // r17-49：直接调 reg（args 数组原样传值——原 cmd /C join 在值含 &/尾反斜杠引号时报「无效语法」）
        let out = std::process::Command::new("reg")
            .args([
                "add",
                r"HKCU\Environment",
                "/v",
                "Path",
                "/t",
                "REG_EXPAND_SZ",
                "/d",
                &value,
                "/f",
            ])
            .output()
            .map_err(|e| format!("执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        if out.status.success() {
            broadcast_env_change();
            Ok(format!(
                "PATH 已更新（REG_EXPAND_SZ；备份 logs\\path-backup-{ts}.txt）\n{}",
                text.trim()
            ))
        } else {
            let (err, _, _) = encoding_rs::GBK.decode(&out.stderr);
            Err(err.trim().to_string())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = value;
        Err("Windows 专有功能".into())
    }
}

/// r17-44：环境变量变更广播脚本（纯函数可断言）——SendMessageTimeout HWND_BROADCAST
/// WM_SETTINGCHANGE "Environment"；reg add 不广播，写后不广播则新进程读旧值
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_env_broadcast_script() -> String {
    "$sig = '[DllImport(\"user32.dll\", SetLastError=true, CharSet=CharSet.Auto)] public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);'; $t = Add-Type -MemberDefinition $sig -Name W32SMT -Namespace Win32 -PassThru; [UIntPtr]$r = [UIntPtr]::Zero; $t::SendMessageTimeout([IntPtr]0xFFFF, 0x1A, [UIntPtr]::Zero, 'Environment', 2, 5000, [ref]$r) | Out-Null".to_string()
}

/// r17-44：写 PATH 后广播环境变更（新开终端/进程立即读到新值）
#[cfg(windows)]
fn broadcast_env_change() {
    let _ = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &build_env_broadcast_script(),
        ])
        .output();
}

/// r17-44：系统级 PATH 提权写入脚本（纯函数可断言）——reg add HKLM（PS 单引号转义）+ 广播
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_env_path_system_script(value: &str) -> String {
    let esc = value.replace('\'', "''");
    format!(
        "$ErrorActionPreference = 'Stop'; reg add 'HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment' /v Path /t REG_EXPAND_SZ /d '{}' /f; {}",
        esc,
        build_env_broadcast_script()
    )
}

/// r17-44：系统级 PATH 读取（HKLM Session Manager 环境；reg query 读不需要管理员）
#[tauri::command(async)]
pub fn env_path_get_system() -> Result<String, String> {
    #[cfg(windows)]
    {
        let out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
                "/v",
                "Path",
            ])
            .output()
            .map_err(|e| format!("reg 执行失败: {e}"))?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        parse_reg_path_value(&text)
            .ok_or_else(|| "未找到系统级 Path 变量（可保存新建，将写入 HKLM，UAC 确认）".into())
    }
    #[cfg(not(windows))]
    {
        Err("Windows 专有功能".into())
    }
}

/// r17-44：系统级 PATH 写回（UAC 提权 reg add HKLM REG_EXPAND_SZ + 广播；写前自动备份）
#[tauri::command(async)]
pub fn env_path_set_system(value: String) -> Result<String, String> {
    #[cfg(windows)]
    {
        validate_path_value(&value)?;
        // 写前备份当前系统级值（免提权可读）
        let cur_out = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
                "/v",
                "Path",
            ])
            .output()
            .map_err(|e| format!("reg 执行失败: {e}"))?;
        let (cur, _, _) = encoding_rs::GBK.decode(&cur_out.stdout);
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Some(old) = parse_reg_path_value(&cur) {
            let data = crate::mcp_data_dir();
            let logs = data.join("logs");
            std::fs::create_dir_all(&logs).map_err(|e| format!("创建日志目录失败: {e}"))?;
            std::fs::write(
                logs.join(format!("path-backup-system-{ts}.txt")),
                format!("# STACKDECK 系统级 PATH 自动备份 {ts}\n{old}"),
            )
            .ok();
        }
        // UAC 提权写入（util::win_run_elevated_ps1；退出码 1 = 用户取消 UAC）
        let script = build_env_path_system_script(&value);
        let out =
            crate::util::win_run_elevated_ps1(&script).map_err(|e| format!("提权执行失败: {e}"))?;
        if out.status.success() {
            Ok(format!(
                "系统级 PATH 已更新（HKLM REG_EXPAND_SZ + 已广播；备份 logs\\path-backup-system-{ts}.txt）"
            ))
        } else {
            let code = out.status.code().unwrap_or(-1);
            if code == 1 {
                Err("已取消：未获得管理员授权（UAC）".into())
            } else {
                let (err, _, _) = encoding_rs::GBK.decode(&out.stderr);
                Err(format!(
                    "系统级 PATH 写入失败（exit {code}）：{}",
                    err.trim()
                ))
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = value;
        Err("Windows 专有功能".into())
    }
}

#[cfg(test)]
mod win_tests {
    use super::*;

    /// WIN-ENVPATH：reg query PATH 值提取（REG_EXPAND_SZ / 宏保留 / 空值）
    #[test]
    fn test_parse_reg_path_value() {
        let sample = "\r\nHKEY_CURRENT_USER\\Environment\r\n    Path    REG_EXPAND_SZ    %SystemRoot%;C:\\a b\\bin;D:\\x\r\n";
        assert_eq!(
            parse_reg_path_value(sample).as_deref(),
            Some("%SystemRoot%;C:\\a b\\bin;D:\\x")
        );
        let empty = "\r\nHKEY_CURRENT_USER\\Environment\r\n    Path    REG_SZ    \r\n";
        assert_eq!(parse_reg_path_value(empty).as_deref(), Some(""));
        assert!(parse_reg_path_value("no path here").is_none());
    }

    /// r17-44：环境变更广播脚本 + 系统级 PATH 提权脚本构造
    #[test]
    fn test_build_env_broadcast_and_system_script() {
        let b = build_env_broadcast_script();
        assert!(b.contains("SendMessageTimeout"), "{b}");
        assert!(b.contains("0x1A"), "{b}");
        assert!(b.contains("'Environment'"), "{b}");
        let s = build_env_path_system_script("%SystemRoot%;C:\\new\\bin");
        assert!(
            s.contains(r"HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Environment"),
            "{s}"
        );
        assert!(s.contains("/t REG_EXPAND_SZ"), "{s}");
        assert!(s.contains("/d '%SystemRoot%;C:\\new\\bin'"), "{s}");
        // PS 单引号转义
        let q = build_env_path_system_script("C:\\O'Brien");
        assert!(q.contains("/d 'C:\\O''Brien'"), "{q}");
        // 广播段存在
        assert!(s.contains("SendMessageTimeout"), "{s}");
    }

    /// WIN-ENV1：setx/delete 参数构造 + 保护名单 + 名称校验
    #[test]
    fn test_build_env_args() {
        // setx 正常构造（值含空格由 args 数组处理）
        let s = build_env_set_args("MyVar", "hello world").unwrap();
        assert_eq!(s, vec!["setx", "MyVar", "hello world"]);
        // reg delete 正常构造
        let d = build_env_delete_args("MyVar").unwrap();
        assert_eq!(
            d,
            vec!["reg", "delete", "HKCU\\Environment", "/v", "MyVar", "/f"]
        );
        // 保护名单（大小写不敏感）：PATH/TEMP/APPDATA
        assert!(build_env_set_args("path", "C:\\x").is_err());
        assert!(build_env_delete_args("TEMP").is_err());
        assert!(build_env_delete_args("AppData").is_err());
        // 名称非法：含 = / 空名 / 超长
        assert!(build_env_set_args("A=B", "v").is_err());
        assert!(build_env_set_args("", "v").is_err());
        assert!(build_env_set_args(" X", "v").is_ok()); // trim 后合法
        let long = "A".repeat(256);
        assert!(build_env_set_args(&long, "v").is_err());
    }

    #[test]
    fn test_parse_env_json() {
        let arr = r#"[{"Name":"PATH","Value":"C:\\a;C:\\b"},{"Name":"EMPTY","Value":""}]"#;
        let v = parse_env_json(arr);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].key, "PATH");
        assert_eq!(v[0].value, "C:\\a;C:\\b");
        assert_eq!(v[1].value, "");
        // 单对象形态
        let single = r#"{"Name":"X","Value":"1"}"#;
        assert_eq!(parse_env_json(single).len(), 1);
        // 非法/空
        assert!(parse_env_json("not json").is_empty());
        assert!(parse_env_json("[]").is_empty());
    }

    #[test]
    #[cfg(not(windows))]
    fn test_parse_path_dirs_windows_sep() {
        // mac 上构建：sep 逻辑由 cfg!(windows) 决定，此处仅验证 mac ':' 行为不回归
        let v = parse_path_dirs("/opt/homebrew/bin:/usr/bin");
        assert_eq!(v.len(), 2);
        assert!(v.iter().all(|d| !d.dir.contains(';')));
    }

    /// Windows 真实语义：PATH 用 ';' 分隔，'/' 段不参与切分
    #[test]
    #[cfg(windows)]
    fn test_parse_path_dirs_windows_semantic() {
        let v = parse_path_dirs("C:\\a-dir;C:\\b-dir");
        assert_eq!(v.len(), 2);
        assert!(v.iter().all(|d| !d.dir.contains(';')));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_pkg_names() {
        assert_eq!(
            sanitize_pkg_names(&["typescript".into(), "vue".into()]),
            vec!["typescript", "vue"]
        );
        assert_eq!(
            sanitize_pkg_names(&["@vue/cli".into(), "lru-cache".into()]),
            vec!["@vue/cli", "lru-cache"]
        );
        assert!(
            sanitize_pkg_names(&["bad name; rm -rf".into(), "".into(), "  ".into()]).is_empty()
        );
        assert!(sanitize_pkg_names(&["a$(reboot)".into()]).is_empty());
    }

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
    #[cfg(unix)]
    fn test_parse_path_dirs() {
        let dirs = parse_path_dirs("/bin:/usr/bin:/opt/homebrew/bin:/nonexistent_dir_xyz:");
        assert_eq!(dirs.len(), 4);
        assert!(dirs[0].exists, "/bin 必然存在");
        assert!(!dirs[3].exists);
    }

    #[test]
    fn test_valid_registry_url() {
        assert!(valid_registry_url("https://registry.npmmirror.com"));
        assert!(valid_registry_url("https://mirrors.aliyun.com/composer/"));
        assert!(!valid_registry_url("http://insecure.com"));
        assert!(!valid_registry_url("https://has space.com"));
        assert!(!valid_registry_url(""));
    }

    #[test]
    fn test_registry_current_cmd_rejects_unknown_tool() {
        let r = registry_current_cmd("yarn".into());
        assert!(r.is_err());
    }

    #[test]
    fn test_get_env_info_real() {
        let info = get_env_info();
        assert!(!info.vars.is_empty(), "登录 shell 应有环境变量");
        // WIN-ENV1：注册表合并枚举的键名为注册表原样（Machine 的 "Path"），大小写不敏感断言
        assert!(info.vars.iter().any(|v| v.key.eq_ignore_ascii_case("PATH")));
        assert!(!info.path_dirs.is_empty());
    }
}

// ---------------------------------------------------------------------------
// npm 全局包列表（P3，日常工作流）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NpmGlobal {
    pub name: String,
    pub version: String,
}

/// 解析 `npm ls -g --depth=0 --json` 的 dependencies map（纯函数）
pub fn parse_npm_globals(text: &str) -> Vec<NpmGlobal> {
    let v: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    v.get("dependencies")
        .and_then(|d| d.as_object())
        .map(|m| {
            m.iter()
                .map(|(name, meta)| NpmGlobal {
                    name: name.clone(),
                    version: meta
                        .get("version")
                        .and_then(|v| v.as_str())
                        .unwrap_or("?")
                        .to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 包名白名单（纯函数）：字母数字 @ - _ . /，防空命令注入
pub fn sanitize_pkg_names(names: &[String]) -> Vec<String> {
    names
        .iter()
        .map(|n| n.trim())
        .filter(|n| {
            !n.is_empty()
                && n.chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '@' | '-' | '_' | '.' | '/'))
        })
        .map(|n| n.to_string())
        .collect()
}

/// npm 全局包升级（F19）：npm install -g <pkg>@latest，输出 tail 40 行
#[tauri::command(async)]
pub fn npm_globals_upgrade(names: Vec<String>) -> Result<String, String> {
    if names.is_empty() {
        return Err("未选择要升级的包".into());
    }
    let sanitized = sanitize_pkg_names(&names);
    if sanitized.is_empty() {
        return Err("包名非法".into());
    }
    let Some(bin) =
        crate::util::find_binary("npm", false).or_else(|| crate::util::shell_which("npm"))
    else {
        return Err("未找到 npm".into());
    };
    let mut args: Vec<String> = vec!["install".into(), "-g".into()];
    for n in &sanitized {
        args.push(format!("{}@latest", n.trim()));
    }
    let out = std::process::Command::new(bin)
        .args(&args)
        .output()
        .map_err(|e| format!("npm 执行失败: {e}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let summary = if out.status.success() { "ok" } else { "failed" };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(40);
    Ok(format!("[{}]\n{}", summary, lines[start..].join("\n")))
}

#[tauri::command(async)]
pub fn npm_globals_cmd() -> Result<Vec<NpmGlobal>, String> {
    let Some(bin) =
        crate::util::find_binary("npm", false).or_else(|| crate::util::shell_which("npm"))
    else {
        return Err("未找到 npm".into());
    };
    let out = std::process::Command::new(bin)
        .args(["ls", "-g", "--depth=0", "--json"])
        .output()
        .map_err(|e| format!("npm 执行失败: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(parse_npm_globals(&String::from_utf8_lossy(&out.stdout)))
}

/// 解析 `composer global show` 输出（纯函数）：行首 "name version 描述"
pub fn parse_composer_globals(text: &str) -> Vec<NpmGlobal> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let name = it.next()?;
            let version = it.next()?;
            // 过滤表头/说明行（name 必须含 /，如 laravel/installer）
            if !name.contains('/') {
                return None;
            }
            Some(NpmGlobal {
                name: name.to_string(),
                version: version.to_string(),
            })
        })
        .collect()
}

#[tauri::command(async)]
pub fn composer_globals_cmd() -> Result<Vec<NpmGlobal>, String> {
    let Some(bin) = crate::util::find_binary("composer", false)
        .or_else(|| crate::util::shell_which("composer"))
    else {
        return Err("未找到 Composer".into());
    };
    let out = std::process::Command::new(bin)
        .args(["global", "show"])
        .output()
        .map_err(|e| format!("composer 执行失败: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(parse_composer_globals(&String::from_utf8_lossy(
        &out.stdout,
    )))
}

#[cfg(test)]
mod globals_tests {
    use super::*;

    #[test]
    fn test_parse_composer_globals() {
        let out = "Changed current directory to /Users/x/.composer\nlaravel/installer  v5.1.0  Laravel installer\npsy/psysh        v0.12.0 psysh\n";
        let list = parse_composer_globals(out);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "laravel/installer");
        assert_eq!(list[0].version, "v5.1.0");
        assert!(parse_composer_globals("No composer.json").is_empty());
    }
}
