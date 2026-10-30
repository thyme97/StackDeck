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
}

/// 提取 keyword 前最近的百分比数字，如 "CPU usage: 5.20% user" & "user" → 5.20
fn pct_before(line: &str, keyword: &str) -> Option<f32> {
    let idx = line.find(keyword)?;
    let tok = line[..idx].split_whitespace().last()?;
    tok.trim_end_matches('%').parse().ok()
}

/// 解析 `top -l 1 -n 0` 中的 "CPU usage: 5.20% user, 3.10% sys, 91.70% idle"
pub fn parse_cpu_usage(text: &str) -> Option<f32> {
    let line = text.lines().find(|l| l.contains("CPU usage"))?;
    let user = pct_before(line, "user")?;
    let sys = pct_before(line, "sys")?;
    Some((user + sys).clamp(0.0, 100.0))
}

/// 解析 `vm_stat` 输出 → (used_bytes, total_bytes)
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
            .and_then(|l| l.rsplit(' ').next().and_then(|n| n.trim_end_matches('.').parse().ok()))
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
pub fn parse_loadavg(text: &str) -> Option<(f64, f64, f64)> {
    let inner = text.trim().trim_start_matches('{').trim_end_matches('}');
    let mut it = inner.split_whitespace();
    Some((
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
        it.next()?.parse().ok()?,
    ))
}

fn read_top() -> Option<f32> {
    let out = std::process::Command::new("/usr/bin/top")
        .args(["-l", "1", "-n", "0"])
        .output()
        .ok()?;
    parse_cpu_usage(&String::from_utf8_lossy(&out.stdout))
}

fn read_memory() -> (Option<u64>, Option<u64>) {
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

fn read_loadavg() -> Option<(f64, f64, f64)> {
    let out = std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .ok()?;
    parse_loadavg(&String::from_utf8_lossy(&out.stdout))
}

#[tauri::command(async)]
pub fn get_sysinfo() -> SysInfo {
    let cpu_usage = read_top();
    let (mem_used, mem_total) = read_memory();
    let load = read_loadavg();
    SysInfo {
        cpu_usage,
        mem_used,
        mem_total,
        load1: load.map(|l| l.0),
        load5: load.map(|l| l.1),
        load15: load.map(|l| l.2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOP: &str = "Processes: 500 total\nCPU usage: 5.20% user, 3.10% sys, 91.70% idle\nLoad Avg: 1.5, 2.1, 1.8\n";

    #[test]
    fn test_parse_cpu_usage() {
        let v = parse_cpu_usage(TOP).unwrap();
        assert!((v - 8.3).abs() < 0.001);
        assert_eq!(parse_cpu_usage("no cpu line"), None);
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
        let all_free = "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nPages free: 1000000.\n";
        let (used2, _) = parse_memory(all_free, 1_000_000 * 16384);
        assert_eq!(used2, Some(0));
    }

    #[test]
    fn test_parse_loadavg() {
        let (a, b, c) = parse_loadavg("{ 1.23 2.34 3.45 }").unwrap();
        assert_eq!((a, b, c), (1.23, 2.34, 3.45));
    }
}
