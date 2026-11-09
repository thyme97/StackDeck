//! 系统信息：CPU 占用、内存、负载（零外部依赖，解析系统命令输出）。

use serde::Serialize;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SysInfo {
    pub cpu_usage: Option<f32>,
    pub mem_total: Option<u64>,
    pub mem_used: Option<u64>,
    pub load1: Option<f64>,
    pub load5: Option<f64>,
    pub load15: Option<f64>,
    /// 根卷磁盘：total/used MB + 已用百分比
    pub disk_total_mb: Option<u64>,
    pub disk_used_mb: Option<u64>,
    pub disk_used_pct: Option<f32>,
    /// 系统开机 epoch 秒（M35；总览显示运行时长）
    pub boot_secs: Option<u64>,
}

/// 解析 `sysctl -n kern.boottime` 的 sec= 秒数（纯函数）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_boottime_secs(out: &str) -> Option<u64> {
    let idx = out.find("sec = ")?; // { sec = 1730000000, usec = ... }
    let rest = &out[idx + 6..];
    let end = rest.find(',')?;
    rest[..end].trim().parse::<u64>().ok()
}

/// 系统开机时间（epoch 秒）
pub fn read_boot_secs() -> Option<u64> {
    #[cfg(windows)]
    {
        // WIN-PERF2：共享合并采样快照（原独立 spawn——Win32_OperatingSystem 是 WMI 慢查询重灾区）
        win_sys_snapshot()?.boot_secs
    }
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("/usr/sbin/sysctl")
            .args(["-n", "kern.boottime"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        parse_boottime_secs(&String::from_utf8_lossy(&out.stdout))
    }
}

/// 提取 keyword 前最近的百分比数字，如 "CPU usage: 5.20% user" & "user" → 5.20
fn pct_before(line: &str, keyword: &str) -> Option<f32> {
    let idx = line.find(keyword)?;
    let tok = line[..idx].split_whitespace().last()?;
    tok.trim_end_matches('%').parse().ok()
}

/// 解析 `top -l 1 -n 0` 中的 "CPU usage: 5.20% user, 3.10% sys, 91.70% idle"
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_cpu_usage(text: &str) -> Option<f32> {
    let line = text.lines().find(|l| l.contains("CPU usage"))?;
    let user = pct_before(line, "user")?;
    let sys = pct_before(line, "sys")?;
    Some((user + sys).clamp(0.0, 100.0))
}

/// 解析 `vm_stat` 输出 → (used_bytes, total_bytes)
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_memory(stat_text: &str, memsize: u64) -> (Option<u64>, Option<u64>) {
    let page_size: u64 = stat_text
        .lines()
        .find(|l| l.contains("page size of"))
        .and_then(|l| {
            l.split("page size of")
                .nth(1)?
                .split_whitespace()
                .next()?
                .parse()
                .ok()
        })
        .unwrap_or(16384);

    let get_pages = |key: &str| -> u64 {
        stat_text
            .lines()
            .find(|l| l.starts_with(key))
            .and_then(|l| {
                l.rsplit(' ')
                    .next()
                    .and_then(|n| n.trim_end_matches('.').parse().ok())
            })
            .unwrap_or(0)
    };

    let total = if memsize > 0 { Some(memsize) } else { None };
    // 对齐活动监控「已使用内存」：Total − (Free + Speculative + File-backed/cached)
    // 旧公式 (active+wired+compressed) 漏掉 anonymous/inactive 等应用内存，明显偏低
    let used = {
        let free = get_pages("Pages free");
        let speculative = get_pages("Pages speculative");
        let file_backed = get_pages("File-backed pages");
        let cached = (free + speculative + file_backed) * page_size;
        total.map(|t| t.saturating_sub(cached))
    };
    (used, total)
}

/// 解析 `sysctl -n vm.loadavg` → "{ 1.23 2.34 3.45 }"
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_loadavg(text: &str) -> Option<(f64, f64, f64)> {
    let inner = text.trim().trim_start_matches('{').trim_end_matches('}');
    let mut it = inner.split_whitespace();
    Some((
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    ))
}

/// 轻量 CPU/内存快照（metrics 采样线程用）：返回 (cpu%, mem%)
pub fn cpu_mem_snapshot() -> (Option<f64>, f64) {
    let cpu = read_top().map(|v| v as f64);
    let (used, total) = read_memory();
    let mem = if let (Some(u), Some(t)) = (used, total) {
        if t > 0 {
            (u as f64 / t as f64) * 100.0
        } else {
            0.0
        }
    } else {
        0.0
    };
    (cpu, mem)
}

/// WIN-W2c：解析 LoadPercentage CSV（{"LoadPercentage"} 5 {/多行取首个非空}）→ 百分比
#[allow(dead_code)]
pub fn parse_load_percentage(text: &str) -> Option<f32> {
    for (i, line) in text.lines().enumerate() {
        if i == 0 {
            continue;
        }
        let v = line.trim().trim_matches('"');
        if !v.is_empty() {
            return v.parse().ok();
        }
    }
    None
}

#[allow(dead_code)]
const LOAD_PCT_CMD: &str = "(Get-CimInstance Win32_Processor | Select-Object LoadPercentage | ConvertTo-Csv -NoTypeInformation)";

/// WIN-PERF2：合并采样脚本——一次 PowerShell 冷启动取全部指标（原 4 次 spawn 顺序执行，
/// 低配机/WMI 病态时数十秒甚至挂死且 5s 轮询持续堆叠 = 「总览永远加载不出来」+ 内存满载主因）。
/// 输出单行竖分隔：LoadPercentage|MemTotalKB|MemFreeKB|DiskUsedBytes|DiskFreeBytes|LastBootUpTime(ISO8601)
#[cfg_attr(not(windows), allow(dead_code))]
const SYS_COMBINED_CMD: &str = concat!(
    "$p=(Get-CimInstance Win32_Processor | Select-Object -First 1).LoadPercentage;",
    "$m=Get-CimInstance Win32_OperatingSystem;",
    "$d=Get-PSDrive C;",
    "$r=Get-CimInstance Win32_PerfRawData_PerfDisk_PhysicalDisk | Where-Object { $_.Name -eq '_Total' };",
    "Write-Output (\"{0}|{1}|{2}|{3}|{4}|{5}|{6}\" -f $p,$m.TotalVisibleMemorySize,$m.FreePhysicalMemory,$d.Used,$d.Free,$m.LastBootUpTime.ToString('o'),[math]::Round(($r.DiskReadBytesPerSec + $r.DiskWriteBytesPerSec)/1048576,3))"
);

/// WIN-PERF2：合并采样快照字段组（结构体避免 6 元组 type_complexity）
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Default, Debug, PartialEq)]
pub struct WinSysSnap {
    pub load_pct: Option<f32>,
    pub mem_total_mb: Option<u64>,
    pub mem_used_mb: Option<u64>,
    pub disk_total_mb: Option<u64>,
    pub disk_used_mb: Option<u64>,
    pub boot_secs: Option<u64>,
    /// r17-74：磁盘 IO 累计字节（读+写）MB——disk_io_sample 差分用（tick PS 2→1）
    pub io_mb: Option<f64>,
}

/// WIN-PERF2：合并采样单行解析（纯函数，mac 可测）——字段允许为空（单项失败不拖垮其余）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_sys_combined(line: &str) -> WinSysSnap {
    let parts: Vec<&str> = line.trim().split('|').collect();
    if parts.len() < 6 {
        return WinSysSnap::default();
    }
    // r17-74：第 7 段磁盘 IO 累计 MB（旧 6 段格式容错为 None）
    let io_mb = parts.get(6).and_then(|t| t.trim().parse::<f64>().ok());
    let load_pct = parts[0].trim().parse::<f32>().ok();
    // 内存：Total/Free KB → MB（used = total - free）
    let (mem_total_mb, mem_used_mb) = match (
        parts[1].trim().parse::<u64>().ok(),
        parts[2].trim().parse::<u64>().ok(),
    ) {
        (Some(t), Some(f)) if t >= f => (Some(t / 1024), Some((t - f) / 1024)),
        _ => (None, None),
    };
    // 磁盘：Used/Free 字节 → MB（total = used + free）
    let (disk_total_mb, disk_used_mb) = match (
        parts[3].trim().parse::<u64>().ok(),
        parts[4].trim().parse::<u64>().ok(),
    ) {
        (Some(u), Some(f)) => (Some((u + f) / 1024 / 1024), Some(u / 1024 / 1024)),
        _ => (None, None),
    };
    // 启动时间：本地 ISO8601（.ToString('o') 带时区偏移）→ epoch 秒
    let boot_secs = chrono::DateTime::parse_from_rfc3339(parts[5].trim())
        .ok()
        .map(|dt| dt.timestamp() as u64);
    WinSysSnap {
        load_pct,
        mem_total_mb,
        mem_used_mb,
        disk_total_mb,
        disk_used_mb,
        boot_secs,
        io_mb,
    }
}

/// WIN-PERF2：Windows 系统指标快照（单 spawn + 3s TTL 进程级缓存——
/// get_sysinfo 的 4 个字段读取共享一次采样；挂死由 run_capture_timeout 10s 兜底返回 None）
#[cfg(windows)]
fn win_sys_snapshot() -> Option<WinSysSnap> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, Option<WinSysSnap>)>> = Mutex::new(None);
    const TTL: Duration = Duration::from_secs(3);
    let mut slot = CACHE.lock().unwrap();
    if let Some((at, snap)) = slot.as_ref() {
        if at.elapsed() < TTL {
            return snap.clone();
        }
    }
    let snap = crate::util::run_capture_timeout(
        "powershell",
        ["-NoProfile", "-Command", SYS_COMBINED_CMD].as_slice(),
        Duration::from_secs(10),
    )
    .filter(|o| o.status.success())
    .map(|o| parse_sys_combined(&String::from_utf8_lossy(&o.stdout)));
    *slot = Some((Instant::now(), snap.clone()));
    snap
}

/// WIN-W2c：解析 DMTF 时间（yyyymmddhhmmss.frac±bias_min）→ UTC epoch 秒
#[allow(dead_code)]
pub fn parse_last_boot(text: &str) -> Option<u64> {
    let v = text.lines().filter(|l| !l.trim().is_empty()).nth(1)?;
    let v = v.trim().trim_matches('"');
    if v.len() < 14 {
        return None;
    }
    let num = |a: usize, b: usize| v[a..b].parse::<u64>().ok();
    let y = num(0, 4)? as i64;
    let m = num(4, 6)? as u32;
    let d = num(6, 8)? as u32;
    let hh = num(8, 10)?;
    let mi = num(10, 12)?;
    let ss = num(12, 14)?;
    // days_from_civil（Hinnant）：日期 → 自 1970-01-01 的天数
    let days_from_civil = |y: i64, m: u32, d: u32| -> i64 {
        let y = if m <= 2 { y - 1 } else { y };
        let era = if y >= 0 { y } else { y - 399 } / 400;
        let yoe = y - era * 400;
        let mp = (m + 9) % 12;
        let doy = (153 * mp as i64 + 2) / 5 + d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    };
    let local = (days_from_civil(y, m, d) * 86400 + (hh * 3600 + mi * 60 + ss) as i64) as u64;
    // DMTF ±bias 分钟：+480 表示 UTC+8 → UTC = local - bias
    let rest = &v[14..];
    let sign_idx = rest.find('+').or_else(|| rest.find('-'))?;
    let bias: i64 = rest[sign_idx + 1..]
        .trim_end_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .ok()?;
    let epoch = local as i64
        - if rest.as_bytes()[sign_idx] == b'+' {
            bias * 60
        } else {
            -(bias * 60)
        };
    if epoch < 0 {
        None
    } else {
        Some(epoch as u64)
    }
}

#[allow(dead_code)]
const LAST_BOOT_CMD: &str = "(Get-CimInstance Win32_OperatingSystem | Select-Object LastBootUpTime | ConvertTo-Csv -NoTypeInformation)";

fn read_top() -> Option<f32> {
    #[cfg(windows)]
    {
        // WIN-PERF2：共享合并采样快照（原独立 spawn）
        win_sys_snapshot()?.load_pct
    }
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("/usr/bin/top")
            .args(["-l", "1", "-n", "0"])
            .output()
            .ok()?;
        parse_cpu_usage(&String::from_utf8_lossy(&out.stdout))
    }
}

fn read_memory() -> (Option<u64>, Option<u64>) {
    #[cfg(windows)]
    {
        // WIN-PERF2：共享合并采样快照（原独立 spawn）；调用方约定 (used, total)
        match win_sys_snapshot() {
            Some(s) => (s.mem_used_mb, s.mem_total_mb),
            None => (None, None),
        }
    }
    #[cfg(not(windows))]
    {
        let stat = std::process::Command::new("/usr/bin/vm_stat")
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let memsize: u64 = std::process::Command::new("/usr/sbin/sysctl")
            .args(["-n", "hw.memsize"])
            .output()
            .ok()
            .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
            .unwrap_or(0);
        parse_memory(&stat, memsize)
    }
}

/// netstat -ib 解析（H11）：全接口累计收发字节（排除 lo*；同接口多协议行计数相同，按名去重）。
/// 列从行尾取：Ibytes = 倒数第 5 列、Obytes = 倒数第 2 列（有无 Address/Coll 两种行形都成立）。
#[cfg_attr(target_os = "windows", allow(dead_code))]
/// IO-1：解析 `iostat -d -c 2 disk0` 输出 → 末数据行 MB/s（采样窗口速率；表头/首行自启动均值跳过）
pub fn parse_iostat(text: &str) -> Option<f64> {
    let mut last: Option<f64> = None;
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() != 3 {
            continue; // 磁盘名行 / KB/t tps MB/s 表头行列数不同
        }
        if let Ok(v) = cols[2].parse::<f64>() {
            last = Some(v);
        }
    }
    last
}

/// IO-1：磁盘 IO 速率（mac=iostat 采样窗口 MB/s；Windows/其他 None 待后续实现）
/// WIN-IO 暖场（r17-67）：Get-Counter 首查需等性能计数器注册表暖场（实测 10-30s，低配机更久）——
/// 应用启动 5s 后后台线程空跑一次 read_disk_io（fire-and-forget），此后总览 IO 卡首查即命中暖注册表。
/// 铁律自洽：启动路径 +1 次 spawn（无人值守、离开关键路径、复用现有 10s 超时）。
#[cfg(windows)]
pub fn warm_disk_counter() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let _ = read_disk_io();
    });
}

pub fn read_disk_io() -> Option<f64> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("/usr/sbin/iostat")
            .args(["-d", "-c", "2", "disk0"])
            .output()
            .ok()?;
        parse_iostat(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(windows)]
    {
        // WIN-IO：性能计数器即时速率（Bytes/s → MB/s）；WIN-PERF2 Get-Counter 首查可达 10-30s——必须超时
        let out = crate::util::run_capture_timeout(
            "powershell",
            [
                "-NoProfile",
                "-Command",
                "(Get-Counter '\\PhysicalDisk(_Total)\\Disk Bytes/sec').CounterSamples[0].CookedValue",
            ]
            .as_slice(),
            std::time::Duration::from_secs(10),
        )?;
        if !out.status.success() {
            return None;
        }
        parse_counter_value(&String::from_utf8_lossy(&out.stdout)).map(|bps| bps / 1024.0 / 1024.0)
    }
    #[cfg(all(not(target_os = "macos"), not(windows)))]
    {
        None
    }
}

/// WIN-IO：解析计数器数值输出（去千分位逗号/空白 → f64）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_counter_value(text: &str) -> Option<f64> {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .collect();
    cleaned.parse::<f64>().ok()
}

/// IO-1：解析 `iostat -d -I -c 1 disk0` 输出 → 末行累计 MB（供前端差分，同 net_sample 模式）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_iostat_total(text: &str) -> Option<f64> {
    let mut last: Option<f64> = None;
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() != 3 {
            continue;
        }
        if let Ok(v) = cols[2].parse::<f64>() {
            last = Some(v);
        }
    }
    last
}

/// IO-1：磁盘累计 IO（MB）——mac=iostat -I；Windows/其他 None
#[tauri::command(async)]
pub fn disk_io_sample() -> Option<f64> {
    #[cfg(target_os = "macos")]
    {
        let out = std::process::Command::new("/usr/sbin/iostat")
            .args(["-d", "-I", "-c", "1", "disk0"])
            .output()
            .ok()?;
        parse_iostat_total(&String::from_utf8_lossy(&out.stdout))
    }
    #[cfg(windows)]
    {
        // r17-74：读合并采样快照的 io 字段（原独立 PS spawn——tick PS 2→1，快照 3s TTL 内共享）
        win_sys_snapshot()?.io_mb
    }
    #[cfg(all(not(target_os = "macos"), not(windows)))]
    {
        None
    }
}

pub fn parse_netstat_ib(text: &str) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    let mut seen = std::collections::HashSet::new();
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 || cols[0].starts_with("lo") {
            continue;
        }
        if !seen.insert(cols[0].to_string()) {
            continue;
        }
        if let (Ok(i), Ok(o)) = (
            cols[cols.len() - 5].parse::<u64>(),
            cols[cols.len() - 2].parse::<u64>(),
        ) {
            rx = rx.saturating_add(i);
            tx = tx.saturating_add(o);
        }
    }
    (rx, tx)
}

/// 全接口累计收发字节（netstat -ib）
pub fn read_net_totals() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        // WIN-NET4：netstat -e（原生快速命令，非 PowerShell——铁律：5s tick 采样禁 PS spawn）；
        // 输出双语（en=Bytes / zh-CN=字节）由 parse_netstat_e 容错；8s 超时兜底
        let out = crate::util::run_capture_timeout(
            "netstat",
            ["-e"].as_slice(),
            std::time::Duration::from_secs(8),
        )?;
        if !out.status.success() {
            return None;
        }
        let (rx, tx) = parse_netstat_e(&String::from_utf8_lossy(&out.stdout));
        if rx == 0 && tx == 0 {
            return None;
        }
        Some((rx, tx))
    }
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("/usr/sbin/netstat")
            .args(["-ib"])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        Some(parse_netstat_ib(&String::from_utf8_lossy(&out.stdout)))
    }
}

/// WIN-NET4：解析 `netstat -e` 接口统计 → (rx_bytes, tx_bytes)（纯函数，mac 可测）。
/// 定位「Bytes/字节」行的前两个数字列；en-US 与 zh-CN 样本都覆盖，其余 locale 首数字行兜底。
#[cfg_attr(not(windows), allow(dead_code))]
pub fn parse_netstat_e(text: &str) -> (u64, u64) {
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("Bytes") || t.starts_with("字节") {
            let nums: Vec<u64> = t
                .split_whitespace()
                .filter_map(|tok| tok.replace(',', "").parse::<u64>().ok())
                .collect();
            if nums.len() >= 2 {
                return (nums[0], nums[1]);
            }
        }
    }
    (0, 0)
}

/// 网络累计字节实时采样（F2）：前端每 tick 差分算速率
#[tauri::command(async)]
pub fn net_sample() -> Option<(u64, u64)> {
    read_net_totals()
}

pub fn read_loadavg() -> Option<(f64, f64, f64)> {
    #[cfg(windows)]
    return None; // Windows 无 loadavg 概念
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("/usr/sbin/sysctl")
            .args(["-n", "vm.loadavg"])
            .output()
            .ok()?;
        parse_loadavg(&String::from_utf8_lossy(&out.stdout))
    }
}

/// 解析 `df -k /` 数据行 → (total_mb, used_mb)（纯函数；跳过表头，第 2/3 列 KB）
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn parse_df(text: &str) -> Option<(u64, u64)> {
    let line = text
        .lines()
        .find(|l| l.starts_with("/dev/") || l.split_whitespace().last() == Some("/"))?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    if cols.len() < 3 {
        return None;
    }
    let total_kb: u64 = cols[1].parse().ok()?;
    let used_kb: u64 = cols[2].parse().ok()?;
    Some((total_kb / 1024, used_kb / 1024))
}

/// WIN-W2c：解析 `Get-CimInstance Win32_OperatingSystem | Select TotalVisibleMemorySize,FreePhysicalMemory |
/// ConvertTo-Csv -NoTypeInformation` 输出（两列 KB）→ (total, used) 字节
#[allow(dead_code)]
pub fn parse_cim_os_csv(text: &str) -> (Option<u64>, Option<u64>) {
    let mut total_kb: Option<u64> = None;
    let mut free_kb: Option<u64> = None;
    for (i, line) in text.lines().enumerate() {
        if i == 0 {
            continue; // 表头
        }
        let cols: Vec<&str> = line
            .split(',')
            .map(|c| c.trim().trim_matches('"'))
            .collect();
        if cols.len() < 2 {
            continue;
        }
        total_kb = cols[0].parse().ok();
        free_kb = cols[1].parse().ok();
        break;
    }
    match (total_kb, free_kb) {
        (Some(t), Some(f)) if t >= f => {
            let used = (t - f) * 1024;
            (Some(t * 1024), Some(used))
        }
        _ => (None, None),
    }
}

/// WIN-W2c：解析 `Get-PSDrive C | Select-Object Used,Free | ConvertTo-Csv -NoTypeInformation`（两列字节）
/// → (total_mb, used_mb, used_pct)
#[allow(dead_code)]
pub fn parse_psdrive_csv(text: &str) -> (Option<u64>, Option<u64>, Option<f32>) {
    let mut used_b: Option<u64> = None;
    let mut free_b: Option<u64> = None;
    for (i, line) in text.lines().enumerate() {
        if i == 0 {
            continue;
        }
        let cols: Vec<&str> = line
            .split(',')
            .map(|c| c.trim().trim_matches('"'))
            .collect();
        if cols.len() < 2 {
            continue;
        }
        used_b = cols[0].parse().ok();
        free_b = cols[1].parse().ok();
        break;
    }
    match (used_b, free_b) {
        (Some(u), Some(f)) if u + f > 0 => {
            let total_mb = (u + f) / 1048576;
            let used_mb = u / 1048576;
            let pct = if total_mb > 0 {
                Some((used_mb as f32 / total_mb as f32 * 100.0).clamp(0.0, 100.0))
            } else {
                None
            };
            (Some(total_mb), Some(used_mb), pct)
        }
        _ => (None, None, None),
    }
}

#[allow(dead_code)]
const CIM_OS_CMD: &str = "(Get-CimInstance Win32_OperatingSystem | Select-Object TotalVisibleMemorySize,FreePhysicalMemory | ConvertTo-Csv -NoTypeInformation)";
#[allow(dead_code)]
const PSDRIVE_CMD: &str =
    "(Get-PSDrive C | Select-Object Used,Free | ConvertTo-Csv -NoTypeInformation)";

fn read_disk() -> (Option<u64>, Option<u64>, Option<f32>) {
    #[cfg(windows)]
    {
        // WIN-PERF2：共享合并采样快照（原独立 spawn）
        match win_sys_snapshot() {
            Some(s) => {
                let pct = match (s.disk_total_mb, s.disk_used_mb) {
                    (Some(t), Some(u)) if t > 0 => {
                        Some((u as f32 / t as f32 * 100.0).clamp(0.0, 100.0))
                    }
                    _ => None,
                };
                (s.disk_total_mb, s.disk_used_mb, pct)
            }
            None => (None, None, None),
        }
    }
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("/bin/df")
            .args(["-k", "/"])
            .output()
            .ok();
        let Some((total_mb, used_mb)) =
            out.and_then(|o| parse_df(&String::from_utf8_lossy(&o.stdout)))
        else {
            return (None, None, None);
        };
        let pct = if total_mb > 0 {
            Some((used_mb as f32 / total_mb as f32 * 100.0).clamp(0.0, 100.0))
        } else {
            None
        };
        (Some(total_mb), Some(used_mb), pct)
    }
}

#[tauri::command(async)]
pub fn get_sysinfo() -> SysInfo {
    let cpu_usage = read_top();
    let (mem_used, mem_total) = read_memory();
    let load = read_loadavg();
    let (disk_total_mb, disk_used_mb, disk_used_pct) = read_disk();
    let boot_secs = read_boot_secs();
    SysInfo {
        cpu_usage,
        mem_used,
        mem_total,
        load1: load.map(|l| l.0),
        load5: load.map(|l| l.1),
        load15: load.map(|l| l.2),
        disk_total_mb,
        disk_used_mb,
        disk_used_pct,
        boot_secs,
    }
}

#[cfg(test)]
mod win_tests {
    use super::*;

    #[test]
    fn test_parse_cim_os_csv() {
        let sample = r#"TotalVisibleMemorySize","FreePhysicalMemory"
"16777216","8388608""#;
        let (total, used) = parse_cim_os_csv(sample);
        assert_eq!(total, Some(16777216 * 1024));
        assert_eq!(used, Some((16777216 - 8388608) * 1024));
        assert_eq!(parse_cim_os_csv("bad"), (None, None));
    }

    #[test]
    fn test_parse_psdrive_csv() {
        let sample = r#"Used","Free"
"107374182400","107374182400""#;
        let (total, used, pct) = parse_psdrive_csv(sample);
        assert_eq!(total, Some(204800));
        assert_eq!(used, Some(102400));
        assert!((pct.unwrap() - 50.0).abs() < 0.1);
        assert_eq!(parse_psdrive_csv("bad"), (None, None, None));
    }

    #[test]
    fn test_parse_load_percentage() {
        let sample = r#""LoadPercentage"
"5"
"#;
        assert_eq!(parse_load_percentage(sample), Some(5.0));
        assert_eq!(
            parse_load_percentage(
                r#""LoadPercentage"
"#
            ),
            None
        );
    }

    #[test]
    fn test_parse_last_boot() {
        // 2026-11-06 12:00:00 UTC（bias 0）→ 1793966400（python calendar.timegm 复核）
        let sample = r#""LastBootUpTime"
"20261106120000.000000+000"
"#;
        assert_eq!(parse_last_boot(sample), Some(1793966400));
        // UTC+8（bias 480）：本地 12:00 → UTC 04:00 = 1793966400 - 480*60 = 1793937600
        let sample8 = r#""LastBootUpTime"
"20261106120000.000000+480"
"#;
        assert_eq!(parse_last_boot(sample8), Some(1793937600));
        assert_eq!(parse_last_boot("bad"), None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_sys_combined() {
        // 全字段：Load%|MemTotalKB|MemFreeKB|DiskUsedB|DiskFreeB|BootISO(本地+08:00)
        let line =
            "12|16777216|8388608|214748364800|107374182400|2026-11-10T09:30:00.0000000+08:00";
        let snap = parse_sys_combined(line);
        assert_eq!(snap.load_pct, Some(12.0));
        assert_eq!(snap.mem_total_mb, Some(16384));
        assert_eq!(snap.mem_used_mb, Some(8192));
        assert_eq!(snap.disk_total_mb, Some(307200));
        assert_eq!(snap.disk_used_mb, Some(204800));
        assert!(snap.boot_secs.is_some(), "ISO8601 应解析成功");
        // r17-74：7 段格式（含 io 累计 MB）
        let snap7 = parse_sys_combined(
            "12|16777216|8388608|214748364800|107374182400|2026-11-10T09:30:00.0000000+08:00|45.25",
        );
        assert_eq!(snap7.io_mb, Some(45.25));
        assert_eq!(snap7.mem_total_mb, Some(16384));
        // 6 段旧格式：io 容错 None
        assert_eq!(snap.io_mb, None);
        // 单项缺失（$p 为空 → 空串）：其余字段不受影响
        let snap2 = parse_sys_combined("|16777216|8388608|1|1|2026-11-10T09:30:00.0000000+08:00");
        assert_eq!(snap2.load_pct, None);
        assert_eq!(snap2.mem_total_mb, Some(16384));
        assert!(snap2.boot_secs.is_some());
        // 列数不足：全 None 不 panic
        let empty = WinSysSnap::default();
        assert_eq!(parse_sys_combined("1|2"), empty);
        assert_eq!(parse_sys_combined(""), empty);
    }

    #[test]
    fn test_parse_netstat_e() {
        // en-US 样本
        let en = "Interface Statistics\n\n                           Received            Sent\n\nBytes                  12345678        87654321\n\nUnicast packets          123456           234567\n";
        assert_eq!(parse_netstat_e(en), (12345678, 87654321));
        // zh-CN 样本（千分位逗号容错）
        let zh = "接口统计\n\n                           已接收               已发送\n\n字节                    1,234,567,890        987,654,321\n";
        assert_eq!(parse_netstat_e(zh), (1234567890, 987654321));
        // 无匹配行：全零（调用方判零返回 None）
        assert_eq!(parse_netstat_e("no data here"), (0, 0));
    }

    #[test]
    fn test_parse_iostat() {
        let sample = "              disk0 \n    KB/t  tps  MB/s \n   28.65   58  1.63 \n  510.00    4  1.98 \n";
        assert_eq!(parse_iostat(sample), Some(1.98));
        assert_eq!(parse_iostat("disk0\nKB/t tps MB/s\n"), None);
        assert_eq!(parse_iostat(""), None);
    }

    #[test]
    fn test_parse_iostat_total() {
        let sample = "              disk0 \n    KB/t xfrs   MB \n   28.65 104388425 2921079.86 \n";
        assert_eq!(parse_iostat_total(sample), Some(2921079.86));
        assert_eq!(parse_iostat_total("disk0\nKB/t xfrs MB\n"), None);
    }

    #[test]
    fn test_parse_counter_value() {
        assert_eq!(parse_counter_value("12345.67"), Some(12345.67));
        assert_eq!(parse_counter_value("1,234,567.89\n"), Some(1234567.89));
        assert_eq!(parse_counter_value(""), None);
        assert_eq!(parse_counter_value("abc"), None);
    }

    #[test]
    fn test_parse_netstat_ib() {
        let text = "Name       Mtu   Network       Address            Ipkts Ierrs     Ibytes    Opkts Oerrs     Obytes  Coll\nlo0        16384 <Link#1>                      100 0 1000 100 0 1000 0\nlo0        16384 127           localhost       100 - 1000 100 - 1000 -\nen0        1500 <Link#2>                     5000 0 900000 4200 0 120000 0\nen0        1500 192           192.168.1.5     5000 - 900000 4200 - 120000 -\n";
        // lo* 排除；en0 两种行形只计一次 → rx=900000 tx=120000
        assert_eq!(parse_netstat_ib(text), (900_000, 120_000));
        assert_eq!(parse_netstat_ib(""), (0, 0));
        assert_eq!(parse_netstat_ib("Name Mtu\n"), (0, 0));
    }

    const TOP: &str = "Processes: 500 total\nCPU usage: 5.20% user, 3.10% sys, 91.70% idle\nLoad Avg: 1.5, 2.1, 1.8\n";

    #[test]
    fn test_parse_boottime() {
        assert_eq!(
            parse_boottime_secs("{ sec = 1730000000, usec = 123456 } Wed"),
            Some(1730000000)
        );
        assert_eq!(parse_boottime_secs("garbage"), None);
    }

    #[test]
    fn test_parse_cpu_usage() {
        let v = parse_cpu_usage(TOP).unwrap();
        assert!((v - 8.3).abs() < 0.001);
        assert_eq!(parse_cpu_usage("no cpu line"), None);
    }

    #[test]
    fn test_parse_df() {
        let df = "Filesystem     1024-blocks      Used Available Capacity  Mounted on\n/dev/disk3s1s1   494384472  81328268 397551204    17%      /\n";
        let (total, used) = parse_df(df).unwrap();
        assert_eq!(total, 494384472 / 1024);
        assert_eq!(used, 81328268 / 1024);
        assert!(parse_df("Filesystem 1024-blocks Used Available Capacity Mounted on\n").is_none());
    }

    #[test]
    fn test_parse_memory() {
        let stat = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free: 123456.\nPages active: 100000.\nPages inactive: 50000.\nPages speculative: 2000.\nPages wired down: 80000.\nPages compressed: 30000.\nFile-backed pages: 9000.\n";
        let total: u64 = 16 * 1024 * 1024 * 1024;
        let (used, tot) = parse_memory(stat, total);
        assert_eq!(tot, Some(total));
        // Used = Total − (Free + Speculative + File-backed)
        let cached = (123456 + 2000 + 9000) * 16384;
        assert_eq!(used, Some(total - cached));
        // 全空闲 → used = 0
        let all_free =
            "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free: 1000000.\n";
        let (used2, _) = parse_memory(all_free, 1_000_000 * 16384);
        assert_eq!(used2, Some(0));
    }

    #[test]
    fn test_parse_loadavg() {
        let (a, b, c) = parse_loadavg("{ 1.23 2.34 3.45 }").unwrap();
        assert_eq!((a, b, c), (1.23, 2.34, 3.45));
    }
}
