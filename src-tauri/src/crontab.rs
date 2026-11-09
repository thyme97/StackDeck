//! 用户 crontab 读写（crontab 命令本身无需 sudo）。

/// 解析/校验交给前端即可；这里只负责读写。
pub(crate) fn crontab_bin() -> &'static str {
    "/usr/bin/crontab"
}

#[tauri::command(async)]
pub fn get_crontab() -> Result<String, String> {
    // F 组文案中性化（r17-2 建议）：Windows 无 crontab，给用户/AI 客户端友好指引而非 os error 原文
    #[cfg(target_os = "windows")]
    {
        Err("Windows 暂不支持 crontab：计划任务请使用「计划任务」页的 schtasks 只读清单".into())
    }
    #[cfg(not(target_os = "windows"))]
    {
        // r17-70：铁律收口——mac 侧 native 快命令同样接超时（跨平台统一第 4 波）
        let out = crate::util::run_capture_timeout(
            crontab_bin(),
            ["-l"].as_slice(),
            std::time::Duration::from_secs(10),
        )
        .ok_or_else(|| "crontab 超时（10s）".to_string())?;
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        if out.status.success() {
            Ok(text)
        } else {
            let err = String::from_utf8_lossy(&out.stderr);
            // 当前用户没有 crontab 时返回空文本而不是报错
            if err.contains("no crontab") {
                Ok(String::new())
            } else {
                Err(err.trim().to_string())
            }
        }
    }
}

/// WIN-W5：Windows 计划任务条目（schtasks 只读清单）
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchTaskInfo {
    pub name: String,
    pub next_run: String,
    pub status: String,
}

/// WIN-W5：解析 `schtasks /query /fo csv /nh` 输出 → 任务列表（跳过表头行；字段引号边界切分）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_schtasks_csv(text: &str) -> Vec<SchTaskInfo> {
    let mut out = vec![];
    for line in text.lines() {
        let l = line.trim();
        if !l.starts_with('"') {
            continue;
        }
        // 各剥一个引号（trim_end_matches 会剥掉空尾字段引号，破坏分隔符——见坑册 CSV 条）
        let Some(inner) = l.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
            continue;
        };
        let f: Vec<&str> = inner.split("\",\"").collect();
        if f.len() < 3 || f[0] == "TaskName" {
            continue; // 表头守卫
        }
        out.push(SchTaskInfo {
            name: f[0].to_string(),
            next_run: f[1].to_string(),
            status: f[2].to_string(),
        });
    }
    out
}

/// WIN-W5b：用户侧任务判定（\Microsoft\ 前缀为系统内置——r15 实测 369 条中占绝大多数，避免一次塞满列表）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_user_task(name: &str) -> bool {
    !name.to_ascii_lowercase().starts_with("\\microsoft\\")
}

/// WIN-W5：计划任务查询。r15 实测：zh-CN Windows 的 schtasks 输出走系统代码页（CP936/GBK），
/// chcp 65001 包装无效——按 GBK 解码（ASCII 内容不受影响，其他语区英文输出同样兼容）
#[cfg(windows)]
fn schtasks_list_inner() -> Vec<SchTaskInfo> {
    // r17-68：计划任务页挂载路径——接超时（schtasks 枚举在低配机可达数秒）
    let out = crate::util::run_capture_timeout(
        "schtasks",
        ["/query", "/fo", "csv", "/nh"].as_slice(),
        std::time::Duration::from_secs(10),
    );
    // r17-69（mac 自查修复）：run_capture_timeout 返回 Option——原 Ok/Err 匹配是 cfg(windows) 盲区编译错
    match out {
        Some(o) => {
            let (text, _, _) = encoding_rs::GBK.decode(&o.stdout);
            parse_schtasks_csv(&text)
                .into_iter()
                .filter(|t| is_user_task(&t.name))
                .collect()
        }
        None => vec![],
    }
}

/// WIN-W5：Windows 计划任务只读清单（mac 返回空——前端 isWin 才调用）
#[tauri::command(async)]
pub fn schtasks_list() -> Vec<SchTaskInfo> {
    #[cfg(windows)]
    {
        schtasks_list_inner()
    }
    #[cfg(not(windows))]
    {
        vec![]
    }
}

/// WIN-CRNE：schtasks 操作参数构造（纯函数，可断言）——Windows 计划任务编辑器命令层第一小步
/// action: run / end / enable / disable / delete；系统任务（\Microsoft\ 前缀）一律拒绝；
/// delete 带 /F 防 zh-CN 交互确认（y/n）在无窗口环境挂死
#[cfg_attr(not(windows), allow(dead_code))] // TODO(CRNE UI 接线后移除)：命令层先于前端按钮启用
pub fn build_schtasks_args(action: &str, name: &str) -> Result<Vec<String>, String> {
    if !is_user_task(name) {
        return Err("系统任务受保护，不可操作（\\Microsoft\\ 前缀）".into());
    }
    let (cmd, extra): (&'static str, Option<&'static str>) = match action {
        "run" => ("/run", None),
        "end" => ("/end", None),
        "enable" => ("/change", Some("/enable")),
        "disable" => ("/change", Some("/disable")),
        "delete" => ("/delete", None),
        _ => {
            return Err(format!(
                "未知操作: {action}（允许 run/end/enable/disable/delete）"
            ))
        }
    };
    let mut v = vec![cmd.to_string(), "/TN".to_string(), name.to_string()];
    if let Some(e) = extra {
        v.push(e.to_string());
    }
    if action == "delete" {
        v.push("/F".to_string());
    }
    Ok(v)
}

/// WIN-CRNE：计划任务操作（run/end/enable/disable/delete）——UI 按钮接线在后续轮（需 mock 验证）
#[tauri::command(async)]
pub fn schtasks_task_action(action: String, name: String) -> Result<String, String> {
    #[cfg(windows)]
    {
        let args = build_schtasks_args(&action, &name)?;
        // r17-68：用户动作路径接超时（15s——schtasks 动作偶发慢；UAC 提权重试在 win_run_elevated_ps1 内，等用户交互刻意不限时）
        let out =
            crate::util::run_capture_timeout("schtasks", &args, std::time::Duration::from_secs(15))
                .ok_or_else(|| "schtasks 超时（15s）".to_string())?;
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
        let _ = (action, name);
        Err("Windows 专有功能".into())
    }
}

/// WIN-CRNE2：schtasks 新建任务参数构造（纯函数，可断言）
/// schedule: minutes（每 N 分钟）/ hourly（每 N 小时）/ daily（每天 HH:MM）/ weekly（每周 DDD HH:MM）
/// /TR 值整体套引号（schtasks 含空格命令的经典截断坑）；/F 覆盖同名防交互挂死
#[cfg_attr(not(windows), allow(dead_code))]
pub fn build_schtasks_create_args(
    name: &str,
    command: &str,
    schedule: &str,
    modifier: u32,
    time: &str,
    day: &str,
) -> Result<Vec<String>, String> {
    if !is_user_task(name) {
        return Err("系统任务受保护，不可操作（\\Microsoft\\ 前缀）".into());
    }
    let command = command.trim();
    if command.is_empty() {
        return Err("命令不能为空".into());
    }
    if name.trim().is_empty() {
        return Err("任务名不能为空".into());
    }
    let valid_time = |t: &str| {
        let parts: Vec<&str> = t.split(':').collect();
        if parts.len() != 2 {
            return false;
        }
        let (Ok(h), Ok(m)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) else {
            return false;
        };
        h < 24 && m < 60
    };
    let sched: Vec<String> = match schedule {
        "minutes" => {
            if modifier == 0 || modifier > 1439 {
                return Err("分钟间隔须在 1~1439 之间".into());
            }
            vec![
                "/SC".into(),
                "MINUTE".into(),
                "/MO".into(),
                modifier.to_string(),
            ]
        }
        "hourly" => {
            if modifier == 0 || modifier > 23 {
                return Err("小时间隔须在 1~23 之间".into());
            }
            vec![
                "/SC".into(),
                "HOURLY".into(),
                "/MO".into(),
                modifier.to_string(),
            ]
        }
        "daily" => {
            if !valid_time(time) {
                return Err(format!("时间格式非法: {time}（应为 HH:MM）"));
            }
            vec!["/SC".into(), "DAILY".into(), "/ST".into(), time.into()]
        }
        "weekly" => {
            const DAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
            if !DAYS.contains(&day.to_ascii_uppercase().as_str()) {
                return Err(format!(
                    "星期非法: {day}（允许 MON/TUE/WED/THU/FRI/SAT/SUN）"
                ));
            }
            if !valid_time(time) {
                return Err(format!("时间格式非法: {time}（应为 HH:MM）"));
            }
            vec![
                "/SC".into(),
                "WEEKLY".into(),
                "/D".into(),
                day.to_ascii_uppercase(),
                "/ST".into(),
                time.into(),
            ]
        }
        _ => return Err(format!("未知调度类型: {schedule}")),
    };
    let mut v = Vec::with_capacity(sched.len() + 6);
    v.push("/Create".into());
    v.push("/TN".into());
    v.push(name.trim().into());
    v.push("/TR".into());
    v.push(format!("\"{}\"", command));
    v.extend(sched);
    v.push("/F".into());
    Ok(v)
}

/// WIN-CRNE2-UAC：args 拼 PowerShell 脚本行（schtasks + 单引号包裹参数；内嵌 ' 转义 ''；纯函数）
/// 供非提权会话「拒绝访问」时的 UAC 提权重试（win_run_elevated_ps1 同 WIN-MKCERT 模式）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn schtasks_elevated_script(args: &[String]) -> String {
    let quoted: Vec<String> = args
        .iter()
        .map(|a| format!("'{}'", a.replace('\'', "''")))
        .collect();
    format!("schtasks {}", quoted.join(" "))
}

/// WIN-CRNE2：计划任务新建——UI 表单接线（Crontab.vue「＋ 新建任务」）
/// 非提权会话「拒绝访问」时自动走 UAC 提权重试（实机发现：内置 Administrator 非提权 token 下 schtasks /Create 被拒）
#[tauri::command(async)]
pub fn schtasks_task_create(
    name: String,
    command: String,
    schedule: String,
    modifier: u32,
    time: String,
    day: String,
) -> Result<String, String> {
    #[cfg(windows)]
    {
        let args = build_schtasks_create_args(&name, &command, &schedule, modifier, &time, &day)?;
        // r17-68：同上——新建任务用户动作接超时
        let out =
            crate::util::run_capture_timeout("schtasks", &args, std::time::Duration::from_secs(15))
                .ok_or_else(|| "schtasks 超时（15s）".to_string())?;
        let (text, _, _) = encoding_rs::GBK.decode(&out.stdout);
        if out.status.success() {
            return Ok(text.trim().to_string());
        }
        let (err, _, _) = encoding_rs::GBK.decode(&out.stderr);
        let err = err.trim().to_string();
        if err.contains("拒绝访问") {
            // UAC 提权重试（用户在弹窗确认；exit 1 = 用户取消）
            let script = schtasks_elevated_script(&args);
            let elev =
                crate::util::win_run_elevated_ps1(&script).map_err(|e| format!("执行失败: {e}"))?;
            if elev.status.success() {
                return Ok("计划任务已创建（管理员授权）".into());
            }
            if elev.status.code() == Some(1) {
                return Err("已取消：未获得管理员授权（UAC）".into());
            }
            let (eout, _, _) = encoding_rs::GBK.decode(&elev.stderr);
            return Err(format!("创建失败（提权）: {}", eout.trim()));
        }
        Err(err)
    }
    #[cfg(not(windows))]
    {
        let _ = (name, command, schedule, modifier, time, day);
        Err("Windows 专有功能".into())
    }
}

/// 非法 cron 行号（J3：1-based；跳过注释/@简写/环境变量行，校验前 5 段）
pub fn invalid_cron_lines(content: &str) -> Vec<usize> {
    let mut out = vec![];
    for (i, line) in content.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with('@') {
            continue;
        }
        let fields: Vec<&str> = l.split_whitespace().collect();
        if fields.len() < 5 {
            continue;
        }
        if crate::cron_expr::parse_cron(&fields[..5].join(" ")).is_err() {
            out.push(i + 1);
        }
    }
    out
}

/// 保存前语法校验（J3 命令）
#[tauri::command(async)]
pub fn crontab_validate(content: String) -> Vec<usize> {
    invalid_cron_lines(&content)
}

/// 快照目录（H12）
fn cron_snapshots_dir() -> std::path::PathBuf {
    crate::mcp_data_dir().join("cron-snapshots")
}

/// 快照文件名白名单：cron-<unix秒>.txt
pub fn valid_snapshot_name(name: &str) -> bool {
    let Some(rest) = name
        .strip_prefix("cron-")
        .and_then(|r| r.strip_suffix(".txt"))
    else {
        return false;
    };
    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
}

/// 保存前快照当前 crontab（H12）：非空且与将要写入的内容不同才存，滚动保留 5 份
fn snapshot_before_save(new_content: &str) {
    let Ok(current) = get_crontab() else { return };
    if current.trim().is_empty() || current == new_content {
        return;
    }
    let dir = cron_snapshots_dir();
    let _ = std::fs::create_dir_all(&dir);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let _ = std::fs::write(dir.join(format!("cron-{ts}.txt")), &current);
    let _ = crate::diagnostics::prune_prefixed(&dir, "cron-", ".txt", 5);
}

/// CRN-1：最新快照 mtime（unix 秒；目录空/不存在 None）
pub fn latest_snapshot_mtime() -> Option<u64> {
    let dir = cron_snapshots_dir();
    let mut latest: Option<u64> = None;
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if !valid_snapshot_name(&e.file_name().to_string_lossy()) {
            continue;
        }
        if let Ok(md) = e.metadata() {
            if let Ok(t) = md.modified() {
                if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                    let s = d.as_secs();
                    if latest.map(|l| s > l).unwrap_or(true) {
                        latest = Some(s);
                    }
                }
            }
        }
    }
    latest
}

/// CRN-1：手动立即快照当前 crontab（体检修复动作用；滚动保留 5 份）
#[tauri::command(async)]
pub fn cron_snapshot_manual() -> Result<String, String> {
    let current = get_crontab()?;
    if current.trim().is_empty() {
        return Err("当前 crontab 为空，无需备份".into());
    }
    let dir = cron_snapshots_dir();
    let _ = std::fs::create_dir_all(&dir);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = format!("cron-{ts}.txt");
    std::fs::write(dir.join(&name), &current).map_err(|e| format!("写快照失败: {e}"))?;
    let _ = crate::diagnostics::prune_prefixed(&dir, "cron-", ".txt", 5);
    Ok(name)
}

/// 快照列表（H12）：文件名倒序（新→旧）
#[tauri::command(async)]
pub fn cron_snapshots_list() -> Vec<String> {
    let dir = cron_snapshots_dir();
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| valid_snapshot_name(n))
        .collect();
    names.sort();
    names.reverse();
    names
}

/// 快照内容（H12）
#[tauri::command(async)]
pub fn cron_snapshot_content(name: String) -> Result<String, String> {
    if !valid_snapshot_name(&name) {
        return Err(format!("非法快照名: {name}"));
    }
    std::fs::read_to_string(cron_snapshots_dir().join(&name))
        .map_err(|e| format!("读取快照失败: {e}"))
}

/// 恢复快照（H12）：当前 crontab 会先被快照（恢复本身可再撤销），随后走 save_crontab 通道写入
#[tauri::command(async)]
pub fn cron_snapshot_restore(name: String) -> Result<String, String> {
    let content = cron_snapshot_content(name.clone())?;
    snapshot_before_save(&content);
    save_crontab(content)?;
    Ok(name)
}

#[tauri::command(async)]
pub fn save_crontab(content: String) -> Result<serde_json::Value, String> {
    // F 组文案中性化：Windows 无 crontab 可写（schtasks 清单只读），防御性早返回
    #[cfg(target_os = "windows")]
    {
        let _ = &content;
        Err(
            "Windows 暂不支持 crontab 编辑：计划任务请使用「计划任务」页查看 schtasks 只读清单"
                .into(),
        )
    }
    #[cfg(not(target_os = "windows"))]
    {
        snapshot_before_save(&content);
        crate::settings::record_service_event(
            &crate::mcp_data_dir(),
            "crontab",
            "save",
            "config",
            true,
        );
        if content.lines().count() > 2000 {
            return Err("crontab 行数过多，拒绝写入".into());
        }
        let tmp =
            std::env::temp_dir().join(format!("stackdeck_crontab_{}.tmp", std::process::id()));
        std::fs::write(&tmp, &content).map_err(|e| e.to_string())?;
        // r17-68→70：写入动作同样接超时
        let out = crate::util::run_capture_timeout(
            crontab_bin(),
            [tmp.to_string_lossy().as_ref()].as_slice(),
            std::time::Duration::from_secs(10),
        )
        .ok_or_else(|| "crontab 写入超时（10s）".to_string())?;
        let _ = std::fs::remove_file(&tmp);
        if out.status.success() {
            Ok(serde_json::json!({ "ok": true, "output": "crontab 已保存" }))
        } else {
            let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(format!("保存失败: {msg}"))
        }
    }
}

/// 批量下次触发（F39）：每个表达式返回下一次触发 Unix 秒（解析失败为 null）
#[tauri::command(async)]
pub fn cron_next_batch(exprs: Vec<String>) -> Vec<Option<u64>> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    exprs
        .iter()
        .map(|e| {
            let expr = e.trim();
            let expr = expr.split('#').next().unwrap_or("").trim();
            let fields: Vec<&str> = expr.split_whitespace().collect();
            if fields.len() < 5 {
                return None;
            }
            let five = fields[..5].join(" ");
            crate::cron_expr::cron_next(&five, now, 1)
                .ok()
                .and_then(|v| v.first().copied())
        })
        .collect()
}

#[tauri::command(async)]
pub fn describe_cron(exprs: Vec<String>) -> Vec<String> {
    exprs.iter().map(|e| describe_cron_expr(e.trim())).collect()
}

pub fn describe_cron_expr(expr: &str) -> String {
    let expr = expr.trim();
    // 去掉行内注释部分
    let expr = expr.split('#').next().unwrap_or("").trim();
    // crontab 行可能带命令（前 5 字段为表达式，其余是命令）——只取前 5 字段
    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() < 5 {
        return String::new();
    }
    let (m, h, d, mon, w) = (fields[0], fields[1], fields[2], fields[3], fields[4]);
    // 常见特例
    let special = match (m, h, d, mon, w) {
        ("*", "*", "*", "*", "*") => Some("每分钟"),
        ("0", "*", "*", "*", "*") => Some("每小时第 0 分钟"),
        ("0", "2", "*", "*", "*") => Some("每天 02:00"),
        ("0", "0", "*", "*", "*") => Some("每天 00:00"),
        ("0", "9", "*", "*", "1") => Some("每周一 09:00"),
        ("0", "0", "1", "*", "*") => Some("每月 1 号 00:00"),
        ("*/1", "*", "*", "*", "*") => Some("每分钟"),
        ("*/5", "*", "*", "*", "*") => Some("每 5 分钟"),
        _ => None,
    };
    if let Some(s) = special {
        return s.to_string();
    }
    let field_desc = |name: &str, f: &str| {
        if f == "*" {
            format!("{name}:任意")
        } else {
            format!("{name}:{f}")
        }
    };
    format!(
        "{} · {} · {} · {} · {}",
        field_desc("分", m),
        field_desc("时", h),
        field_desc("日", d),
        field_desc("月", mon),
        field_desc("周", w),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WIN-CRNE2-UAC：提权脚本拼接——单引号包裹 + 内嵌 ' 转义 ''
    #[test]
    fn test_schtasks_elevated_script() {
        let args = vec![
            "/Create".to_string(),
            "/TN".to_string(),
            "\\MyTask".to_string(),
            "/TR".to_string(),
            "\"cmd /c echo hi\"".to_string(),
        ];
        let s = schtasks_elevated_script(&args);
        assert!(
            s.starts_with("schtasks '/Create' '/TN' '\\MyTask' '/TR'"),
            "{s}"
        );
        assert!(s.contains("'\"cmd /c echo hi\"'"), "{s}");
        // 内嵌单引号转义
        let s2 = schtasks_elevated_script(&["/TN".to_string(), "It's".to_string()]);
        assert!(s2.contains("'It''s'"), "{s2}");
    }

    /// WIN-CRNE2：新建任务参数构造——4 调度类型 / 校验拒绝（系统名/空命令/非法区间/非法时间星期）/ TR 引号 / F 开关
    #[test]
    fn test_build_schtasks_create_args() {
        let mins = build_schtasks_create_args(
            "\\Laravel",
            "php artisan schedule:run",
            "minutes",
            15,
            "",
            "",
        )
        .unwrap();
        assert_eq!(
            mins,
            vec![
                "/Create",
                "/TN",
                "\\Laravel",
                "/TR",
                "\"php artisan schedule:run\"",
                "/SC",
                "MINUTE",
                "/MO",
                "15",
                "/F"
            ]
        );
        let hourly = build_schtasks_create_args("\\X", "cmd", "hourly", 2, "", "").unwrap();
        assert!(hourly.contains(&"/SC".to_string()) && hourly.contains(&"HOURLY".to_string()));
        let daily = build_schtasks_create_args("\\X", "cmd", "daily", 0, "09:30", "").unwrap();
        assert!(daily.contains(&"DAILY".to_string()) && daily.contains(&"09:30".to_string()));
        let weekly = build_schtasks_create_args("\\X", "cmd", "weekly", 0, "08:00", "mon").unwrap();
        assert!(weekly.contains(&"WEEKLY".to_string()) && weekly.contains(&"MON".to_string()));
        // 拒绝类
        assert!(build_schtasks_create_args("\\Microsoft\\X", "cmd", "minutes", 5, "", "").is_err());
        assert!(build_schtasks_create_args("\\X", "  ", "minutes", 5, "", "").is_err());
        assert!(build_schtasks_create_args("\\X", "cmd", "minutes", 0, "", "").is_err());
        assert!(build_schtasks_create_args("\\X", "cmd", "daily", 0, "25:00", "").is_err());
        assert!(build_schtasks_create_args("\\X", "cmd", "weekly", 0, "08:00", "FUNDAY").is_err());
        assert!(build_schtasks_create_args("\\X", "cmd", "cron-like", 0, "", "").is_err());
    }

    /// WIN-CRNE：操作参数构造——5 动作 / 系统任务拒绝 / 未知动作 / delete 强制开关
    #[test]
    fn test_build_schtasks_args() {
        let run = build_schtasks_args("run", "\\MyBackup").unwrap();
        assert_eq!(run, vec!["/run", "/TN", "\\MyBackup"]);
        let disable = build_schtasks_args("disable", "\\MyBackup").unwrap();
        assert_eq!(disable, vec!["/change", "/TN", "\\MyBackup", "/disable"]);
        let del = build_schtasks_args("delete", "\\MyBackup").unwrap();
        assert_eq!(del, vec!["/delete", "/TN", "\\MyBackup", "/F"]);
        for a in ["end", "enable"] {
            assert!(build_schtasks_args(a, "\\X").is_ok());
        }
        // 系统任务拒绝（\Microsoft\ 前缀保护）
        assert!(build_schtasks_args("delete", "\\Microsoft\\Windows\\Scan").is_err());
        // 未知动作
        assert!(build_schtasks_args("format-c", "\\X").is_err());
    }

    #[test]
    fn test_parse_schtasks_csv() {
        let sample = "\"TaskName\",\"Next Run Time\",\"Status\"\r\n\"\\Microsoft\\Windows\\Scan\",\"2026/11/7 3:12:00\",\"就绪\"\r\n\"\\Backup\",\"N/A\",\"已禁用\"\r\n";
        let list = parse_schtasks_csv(sample);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "\\Microsoft\\Windows\\Scan");
        assert_eq!(list[0].next_run, "2026/11/7 3:12:00");
        assert_eq!(list[0].status, "就绪");
        assert_eq!(list[1].status, "已禁用");
        assert!(parse_schtasks_csv("garbage").is_empty());
        assert!(parse_schtasks_csv("").is_empty());
    }

    #[test]
    fn test_is_user_task() {
        assert!(is_user_task("\\AMDInstallLauncher"));
        assert!(is_user_task("\\StackDeckNightlyBackup"));
        assert!(!is_user_task(
            "\\Microsoft\\Windows\\UpdateOrchestrator\\Schedule Scan"
        ));
        assert!(!is_user_task("\\MICROSOFT\\Windows\\X")); // 大小写不敏感
    }

    #[test]
    fn test_invalid_cron_lines() {
        let raw = "*/5 * * * * ok\n99 * * * * bad\n# c\n@daily at\n0 25 * * * bad2\nMAILTO=x\n";
        assert_eq!(invalid_cron_lines(raw), vec![2, 5]);
        assert!(invalid_cron_lines("*/1 * * * * fine\n").is_empty());
    }

    #[test]
    fn test_valid_snapshot_name() {
        assert!(valid_snapshot_name("cron-1762060800.txt"));
        assert!(!valid_snapshot_name("cron-.txt"));
        assert!(!valid_snapshot_name("cron-12a3.txt"));
        assert!(!valid_snapshot_name("../cron-123.txt"));
        assert!(!valid_snapshot_name("cron-123.yml"));
        assert!(!valid_snapshot_name(""));
    }

    #[test]
    fn test_snapshot_roundtrip_and_prune() {
        let dir = std::env::temp_dir().join(format!("stackdeck-cron-snap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..7 {
            std::fs::write(
                dir.join(format!("cron-{:013}.txt", 1762060800 + i)),
                format!("content {i}"),
            )
            .unwrap();
        }
        std::fs::write(dir.join("other.txt"), "x").unwrap();
        let removed = crate::diagnostics::prune_prefixed(&dir, "cron-", ".txt", 5);
        assert_eq!(removed, 2);
        let mut left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| valid_snapshot_name(n))
            .collect();
        left.sort();
        assert_eq!(left.len(), 5);
        assert!(!dir.join("cron-1762060800.txt").exists());
        assert!(dir.join("other.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_describe_cron_specials() {
        assert_eq!(describe_cron_expr("* * * * *"), "每分钟");
        assert_eq!(describe_cron_expr("0 2 * * *"), "每天 02:00");
        assert_eq!(describe_cron_expr("0 9 * * 1"), "每周一 09:00");
        assert_eq!(describe_cron_expr("0 0 1 * *"), "每月 1 号 00:00");
        // 行内注释剥离
        assert_eq!(describe_cron_expr("0 2 * * * # 每日备份"), "每天 02:00");
    }

    #[test]
    fn test_describe_cron_fallback() {
        let d = describe_cron_expr("30 8 15 6 *");
        assert!(
            d.contains("日:15") && d.contains("月:6") && d.contains("时:8"),
            "{d}"
        );
        // 带命令的 crontab 行（>5 字段）正常解析表达式部分
        let d = describe_cron_expr("*/1 * * * * /Users/t/sync.sh >> /tmp/s.log 2>&1");
        assert_eq!(d, "每分钟", "{d}");
        // 特例 + 命令
        assert_eq!(
            describe_cron_expr("0 2 * * * /clean-logs.sh # 每日备份"),
            "每天 02:00"
        );
        // 字段数不足返回空
        assert_eq!(describe_cron_expr("* * * *"), "");
        assert_eq!(describe_cron_expr(""), "");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn crontab_sample_shapes() {
        // 简单冒烟：保证命令存在（macOS 必有 /usr/bin/crontab）
        assert!(std::path::Path::new("/usr/bin/crontab").exists());
    }
}
