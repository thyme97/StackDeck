//! cron 表达式解析（F1，5 段 分 时 日 月 周）：手写零依赖，支持 * , - / 数字。
//! dow 0/7 = 周日。dom 与 dow 同时受限时按 vixie cron 取并集。

/// (年, 月, 日) → Unix 天数（Howard Hinnant days_from_civil）
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe as i64 - 719468
}

/// Unix 天数 → (年, 月, 日)（同 settings.rs civil 算法）
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// 单字段解析：逗号分段；段内 `*` | `n` | `a-b` | `a-b/s` | `*/s` | `n/s`
pub fn parse_field(s: &str, min: u32, max: u32) -> Result<Vec<u32>, String> {
    let mut out = vec![];
    for part in s.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(format!("字段有空段: {s}"));
        }
        let (range, step) = match part.split_once('/') {
            Some((r, st)) => {
                let step: u32 = st.parse().map_err(|_| format!("步长非法: {part}"))?;
                if step == 0 {
                    return Err(format!("步长不能为 0: {part}"));
                }
                (r, step)
            }
            None => (part, 1),
        };
        let (lo, hi) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            let lo: u32 = a.trim().parse().map_err(|_| format!("数值非法: {part}"))?;
            let hi: u32 = b.trim().parse().map_err(|_| format!("数值非法: {part}"))?;
            (lo, hi)
        } else {
            let n: u32 = range.parse().map_err(|_| format!("数值非法: {part}"))?;
            (n, n)
        };
        if lo < min || hi > max || lo > hi {
            return Err(format!("字段越界: {part}（允许 {min}-{max}）"));
        }
        let mut v = lo;
        while v <= hi {
            out.push(v);
            v += step;
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// 解析完整 5 段表达式
pub fn parse_cron(expr: &str) -> Result<[Vec<u32>; 5], String> {
    let parts: Vec<&str> = expr.split_whitespace().collect();
    if parts.len() != 5 {
        return Err(format!(
            "需要 5 段（分 时 日 月 周），实际 {0} 段",
            parts.len()
        ));
    }
    Ok([
        parse_field(parts[0], 0, 59)?,
        parse_field(parts[1], 0, 23)?,
        parse_field(parts[2], 1, 31)?,
        parse_field(parts[3], 1, 12)?,
        {
            // dow 0-7，7 归一为 0（周日）
            let mut d = parse_field(parts[4], 0, 7)?;
            for v in d.iter_mut() {
                if *v == 7 {
                    *v = 0;
                }
            }
            d.sort_unstable();
            d.dedup();
            d
        },
    ])
}

/// 未来 count 次触发（Unix 秒；从 now 下一分钟开始，2 年内无触发则报错）
pub fn cron_next(expr: &str, now_ts: u64, count: u32) -> Result<Vec<u64>, String> {
    let f = parse_cron(expr)?;
    let count = count.clamp(1, 20);
    let mut ts = now_ts - now_ts % 60 + 60;
    let limit = now_ts + 2 * 365 * 86400;
    let mut out = vec![];
    while ts <= limit && out.len() < count as usize {
        let secs = ts % 86400;
        let days = (ts / 86400) as i64;
        let (y, mo, d) = civil_from_days(days);
        if !f[3].contains(&mo) {
            // 月不匹配：直接跳到下月 1 日 00:00（两年内最多跳 24 次）
            let (ny, nm) = if mo == 12 { (y + 1, 1) } else { (y, mo + 1) };
            ts = days_from_civil(ny, nm, 1) as u64 * 86400;
            continue;
        }
        if !f[1].contains(&((secs / 3600) as u32)) || !f[0].contains(&(((secs % 3600) / 60) as u32))
        {
            ts += 60;
            continue;
        }
        // 星期（1970-01-01 是周四=4）：0=周日
        let dow = ((days % 7 + 11) % 7) as u32;
        let dom_ok = f[2].contains(&d);
        let dow_ok = f[4].contains(&dow);
        let day_match =
            if f[2] != (1..=31).collect::<Vec<u32>>() && f[4] != (0..=6).collect::<Vec<u32>>() {
                dom_ok || dow_ok
            } else {
                dom_ok && dow_ok
            };
        if day_match {
            out.push(ts);
        }
        ts += 60;
    }
    if out.len() < count as usize {
        return Err("两年内无触发（检查日/月字段是否可达）".into());
    }
    Ok(out)
}

/// 中文人类可读描述（常用组合精确语，其余兜底字段列举）
pub fn cron_describe(expr: &str) -> Result<String, String> {
    let f = parse_cron(expr)?;
    let all =
        |v: &[u32], lo: u32, hi: u32| v.len() == (hi - lo + 1) as usize && v.first() == Some(&lo);
    let single = |v: &[u32]| if v.len() == 1 { Some(v[0]) } else { None };
    let hms = |m: u32, h: u32| format!("{h:02}:{m:02}");
    const WD: [&str; 7] = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
    if all(&f[0], 0, 59)
        && all(&f[1], 0, 23)
        && all(&f[2], 1, 31)
        && all(&f[3], 1, 12)
        && all(&f[4], 0, 6)
    {
        return Ok("每分钟".into());
    }
    let (m, h, d, mo, w) = (&f[0], &f[1], &f[2], &f[3], &f[4]);
    if let (Some(mm), Some(hh)) = (single(m), single(h)) {
        if all(d, 1, 31) && all(mo, 1, 12) && all(w, 0, 6) {
            return Ok(format!("每天 {}", hms(mm, hh)));
        }
        if w.len() == 1 && all(d, 1, 31) && all(mo, 1, 12) {
            return Ok(format!("每{} {}", WD[w[0] as usize], hms(mm, hh)));
        }
        if d.len() == 1 && all(mo, 1, 12) && all(w, 0, 6) {
            return Ok(format!("每月 {} 日 {}", d[0], hms(mm, hh)));
        }
        if d.len() == 1 && mo.len() == 1 && all(w, 0, 6) {
            return Ok(format!("每年 {} 月 {} 日 {}", mo[0], d[0], hms(mm, hh)));
        }
    }
    if all(&f[1], 0, 23) && !all(m, 0, 59) && all(d, 1, 31) && all(mo, 1, 12) && all(w, 0, 6) {
        return Ok(format!("每小时第 {} 分", {
            let parts: Vec<String> = m.iter().map(|x| x.to_string()).collect();
            parts.join(",")
        }));
    }
    Ok(format!(
        "自定义：分[{}] 时[{}] 日[{}] 月[{}] 周[{}]",
        f[0].iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(","),
        f[1].iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(","),
        f[2].iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(","),
        f[3].iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(","),
        f[4].iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .join(",")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_civil_roundtrip() {
        // 2026-11-01 00:00 UTC = 1793491200s = 20758 天
        let days = days_from_civil(2026, 11, 1);
        assert_eq!(days, 20758);
        assert_eq!(civil_from_days(days), (2026, 11, 1));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        // 闰年边界
        assert_eq!(civil_from_days(days_from_civil(2000, 2, 29)), (2000, 2, 29));
    }

    #[test]
    fn test_parse_field() {
        assert_eq!(parse_field("*", 0, 5).unwrap(), vec![0, 1, 2, 3, 4, 5]);
        assert_eq!(parse_field("3", 0, 5).unwrap(), vec![3]);
        assert_eq!(parse_field("1-4", 0, 5).unwrap(), vec![1, 2, 3, 4]);
        assert_eq!(parse_field("1-5/2", 0, 5).unwrap(), vec![1, 3, 5]);
        assert_eq!(parse_field("*/2", 0, 5).unwrap(), vec![0, 2, 4]);
        assert_eq!(parse_field("1,3,3,5", 0, 5).unwrap(), vec![1, 3, 5]);
        assert!(parse_field("9", 0, 5).is_err());
        assert!(parse_field("5-2", 0, 5).is_err());
        assert!(parse_field("a", 0, 5).is_err());
        assert!(parse_field("1/0", 0, 5).is_err());
    }

    #[test]
    fn test_cron_next() {
        // 2026-11-01 00:00:00 UTC = 1793491200
        let now = 1793491200u64;
        assert_eq!(
            cron_next("* * * * *", now, 3).unwrap(),
            vec![now + 60, now + 120, now + 180]
        );
        assert_eq!(
            cron_next("30 2 * * *", now, 2).unwrap(),
            vec![now + 9000, now + 9000 + 86400]
        );
        // 周一 09:00（2026-11-02 是周一）
        assert_eq!(
            cron_next("0 9 * * 1", now, 1).unwrap(),
            vec![now + 86400 + 32400]
        );
        assert!(cron_next("0 0 31 2 *", now, 1).is_err());
        // 工作日 9-17 每 15 分钟
        let v = cron_next("*/15 9-17 * * 1-5", now, 1).unwrap();
        assert_eq!(v[0], now + 86400 + 32400); // 周一 09:00
    }

    #[test]
    fn test_cron_describe() {
        assert_eq!(cron_describe("* * * * *").unwrap(), "每分钟");
        assert_eq!(cron_describe("30 2 * * *").unwrap(), "每天 02:30");
        assert_eq!(cron_describe("0 9 * * 1").unwrap(), "每周一 09:00");
        assert_eq!(cron_describe("0 3 15 * *").unwrap(), "每月 15 日 03:00");
        assert_eq!(cron_describe("0 0 1 1 *").unwrap(), "每年 1 月 1 日 00:00");
        assert_eq!(cron_describe("5 * * * *").unwrap(), "每小时第 5 分");
        assert_eq!(cron_describe("0,30 * * * *").unwrap(), "每小时第 0,30 分");
        assert_eq!(cron_describe("0 9 * * *").unwrap(), "每天 09:00");
        assert!(cron_describe("10-20 9 * * *")
            .unwrap()
            .starts_with("自定义"));
        assert!(cron_describe("* 4").is_err());
    }
}

#[tauri::command(async)]
pub fn cron_next_times(expr: String, count: u32) -> Result<Vec<u64>, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    cron_next(&expr, now, count)
}

#[tauri::command(async)]
pub fn cron_describe_expr(expr: String) -> Result<String, String> {
    cron_describe(&expr)
}
