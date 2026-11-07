//! Redis 键值浏览器后端：通过 redis-cli 子进程操作本地 Redis（对标 FlyEnv Redis 客户端）。
//! 仅支持本地连接，无注入面（参数走 Command args 数组）。

use std::process::Command;

use serde::Serialize;

use crate::util::find_binary;

fn redis_cli() -> Result<std::path::PathBuf, String> {
    find_binary("redis-cli", false).ok_or_else(|| "未找到 redis-cli，请先安装 Redis".into())
}

fn run_redis(port: u16, db: u8, args: &[&str]) -> Result<String, String> {
    let bin = redis_cli()?;
    let port_str = port.to_string();
    let db_str = db.to_string();
    let mut all_args = vec!["--raw", "-p", port_str.as_str(), "-n", db_str.as_str()];
    all_args.extend_from_slice(args);
    let out = Command::new(bin)
        .args(&all_args)
        .output()
        .map_err(|e| format!("redis-cli 执行失败: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisKeyInfo {
    pub key: String,
    pub key_type: String,
    pub ttl: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisValue {
    pub key: String,
    pub key_type: String,
    pub ttl: i64,
    pub value: String,
}

/// 键空间统计（H8）：db → 键数/过期数（`info keyspace` 行如 db0:keys=4,expires=0,avg_ttl=0）
pub fn parse_keyspace(text: &str) -> Vec<(String, u64, u64)> {
    text.lines()
        .filter_map(|l| {
            let (db, rest) = l.trim().split_once(':')?;
            if !db.starts_with("db") {
                return None;
            }
            let mut keys = 0u64;
            let mut expires = 0u64;
            for part in rest.split(',') {
                if let Some((k, v)) = part.split_once('=') {
                    match k {
                        "keys" => keys = v.parse().unwrap_or(0),
                        "expires" => expires = v.parse().unwrap_or(0),
                        _ => {}
                    }
                }
            }
            Some((db.to_string(), keys, expires))
        })
        .collect()
}

/// 从 `info memory` 输出取 used_memory_human（取不到回退 "?"）
pub fn parse_used_memory(text: &str) -> String {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("used_memory_human:"))
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("?")
        .to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisBigKey {
    pub key_type: String,
    pub key: String,
    pub size: String,
}

/// 解析 `redis-cli --bigkeys` 的 Biggest 行（纯函数）
/// 形如：Biggest string found 'mykey' has 10 bytes / Biggest list found 'l' has 3 entries
pub fn parse_bigkeys(text: &str) -> Vec<RedisBigKey> {
    let mut out = vec![];
    for line in text.lines() {
        let l = line.trim();
        let Some(rest) = l.strip_prefix("Biggest ") else {
            continue;
        };
        let Some((t, rest)) = rest.split_once(" found ") else {
            continue;
        };
        let Some(k0) = rest.split('\'').nth(1) else {
            continue;
        };
        let Some(size) = rest.split(" has ").nth(1) else {
            continue;
        };
        out.push(RedisBigKey {
            key_type: t.to_string(),
            key: k0.to_string(),
            size: size.trim_end_matches('.').to_string(),
        });
    }
    out
}

/// 大键扫描（L1）
#[tauri::command(async)]
pub fn redis_bigkeys(port: u16) -> Result<Vec<RedisBigKey>, String> {
    let bin = redis_cli()?;
    let port_str = port.to_string();
    let out = Command::new(&bin)
        .args(["--raw", "-p", &port_str, "--bigkeys"])
        .output()
        .map_err(|e| format!("redis-cli 执行失败: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(parse_bigkeys(&String::from_utf8_lossy(&out.stdout)))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RedisKeyspace {
    pub db: String,
    pub keys: u64,
    pub expires: u64,
    pub used_memory: String,
}

/// 键空间统计（H8）：各 db 键数/过期数 + 内存占用
#[tauri::command(async)]
pub fn redis_keyspace(port: u16) -> Result<Vec<RedisKeyspace>, String> {
    let bin = redis_cli()?;
    let port_str = port.to_string();
    let cmd = |args: &[&str]| -> Result<String, String> {
        let out = Command::new(&bin)
            .args(["--raw", "-p", &port_str])
            .args(args)
            .output()
            .map_err(|e| format!("redis-cli 执行失败: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    };
    let ks = cmd(&["info", "keyspace"])?;
    let mem = parse_used_memory(&cmd(&["info", "memory"]).unwrap_or_default());
    Ok(parse_keyspace(&ks)
        .into_iter()
        .map(|(db, keys, expires)| RedisKeyspace {
            db,
            keys,
            expires,
            used_memory: mem.clone(),
        })
        .collect())
}

/// 扫描匹配模式的键（最多 200 个），返回键名/类型/TTL
#[tauri::command(async)]
pub fn redis_scan(port: u16, db: u8, pattern: String) -> Result<Vec<RedisKeyInfo>, String> {
    let bin = redis_cli()?;
    let pattern = if pattern.trim().is_empty() {
        "*"
    } else {
        pattern.trim()
    };
    let out = Command::new(bin)
        .args([
            "--raw",
            "-p",
            &port.to_string(),
            "-n",
            &db.to_string(),
            "--scan",
            "--pattern",
            pattern,
        ])
        .output()
        .map_err(|e| format!("redis-cli 执行失败: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let keys: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.to_string())
        .take(200)
        .collect();
    let mut result = vec![];
    for key in keys {
        if key.trim().is_empty() {
            continue;
        }
        let key_type =
            run_redis_local(&["-p", &port.to_string(), "-n", &db.to_string(), "TYPE", &key])
                .unwrap_or_else(|| "unknown".into());
        // 键在 KEYS/SCAN 与 TYPE 之间过期时 TYPE 返回 none——不展示
        if key_type.trim() == "none" {
            continue;
        }
        let ttl: i64 =
            run_redis_local(&["-p", &port.to_string(), "-n", &db.to_string(), "TTL", &key])
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(-2);
        result.push(RedisKeyInfo { key, key_type, ttl });
    }
    Ok(result)
}

fn run_redis_local(args: &[&str]) -> Option<String> {
    let bin = redis_cli().ok()?;
    let out = Command::new(bin).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// 获取键的值（根据类型调用 GET / LRANGE / SMEMBERS / HGETALL / ZRANGE）
#[tauri::command(async)]
pub fn redis_get_value(port: u16, db: u8, key: String) -> Result<RedisValue, String> {
    let key_type = run_redis_local(&["-p", &port.to_string(), "-n", &db.to_string(), "TYPE", &key])
        .unwrap_or_else(|| "none".into());
    let ttl: i64 = run_redis_local(&["-p", &port.to_string(), "-n", &db.to_string(), "TTL", &key])
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(-2);
    let value = match key_type.as_str() {
        "string" => run_redis_local(&["-p", &port.to_string(), "-n", &db.to_string(), "GET", &key])
            .unwrap_or_default(),
        "list" => run_redis_local(&[
            "-p",
            &port.to_string(),
            "-n",
            &db.to_string(),
            "LRANGE",
            &key,
            "0",
            "-1",
        ])
        .map(|s| {
            s.lines()
                .enumerate()
                .map(|(i, l)| format!("{}. {}", i + 1, l))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default(),
        "set" => run_redis_local(&[
            "-p",
            &port.to_string(),
            "-n",
            &db.to_string(),
            "SMEMBERS",
            &key,
        ])
        .unwrap_or_default(),
        "zset" => run_redis_local(&[
            "-p",
            &port.to_string(),
            "-n",
            &db.to_string(),
            "ZRANGE",
            &key,
            "0",
            "-1",
            "WITHSCORES",
        ])
        .map(|s| {
            s.lines()
                .collect::<Vec<_>>()
                .chunks(2)
                .map(|c| {
                    format!(
                        "{} (score: {})",
                        c[0],
                        c.get(1).map(|s| s.to_string()).unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default(),
        "hash" => run_redis_local(&[
            "-p",
            &port.to_string(),
            "-n",
            &db.to_string(),
            "HGETALL",
            &key,
        ])
        .map(|s| {
            s.lines()
                .collect::<Vec<_>>()
                .chunks(2)
                .map(|c| {
                    format!(
                        "{}: {}",
                        c[0],
                        c.get(1).map(|s| s.to_string()).unwrap_or_default()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default(),
        _ => format!("（{key_type} 类型）"),
    };
    Ok(RedisValue {
        key,
        key_type,
        ttl,
        value,
    })
}

/// 删除键
#[tauri::command(async)]
pub fn redis_delete_key(port: u16, db: u8, key: String) -> Result<bool, String> {
    let out = run_redis(port, db, &["DEL", &key])?;
    Ok(out.trim() != "0")
}

/// 设置键的 TTL（秒）
#[tauri::command(async)]
pub fn redis_expire(port: u16, db: u8, key: String, seconds: i64) -> Result<bool, String> {
    let secs_str = seconds.to_string();
    let out = run_redis(port, db, &["EXPIRE", &key, &secs_str])?;
    Ok(out.trim() == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn test_redis_cli_found() {
        // 本机安装了 redis（brew），redis-cli 应该存在
        let cli = redis_cli();
        assert!(cli.is_ok(), "redis-cli should be found on this machine");
    }

    #[test]
    fn test_redis_value_types() {
        // 纯逻辑验证：不同类型的格式化
        let formatted = |lines: &str, kind: &str| -> String {
            match kind {
                "hash" => lines
                    .lines()
                    .collect::<Vec<_>>()
                    .chunks(2)
                    .map(|c| {
                        format!(
                            "{}: {}",
                            c[0],
                            c.get(1).map(|s| s.to_string()).unwrap_or_default()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                "list" => lines
                    .lines()
                    .enumerate()
                    .map(|(i, l)| format!("{}. {}", i + 1, l))
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => lines.to_string(),
            }
        };
        assert_eq!(formatted("a\n1\nb\n2", "hash"), "a: 1\nb: 2");
        assert_eq!(formatted("x\ny\nz", "list"), "1. x\n2. y\n3. z");
    }

    #[test]
    fn test_parse_keyspace() {
        let ks = parse_keyspace(
            "# Keyspace\ndb0:keys=4,expires=1,avg_ttl=123\ndb1:keys=10,expires=0,avg_ttl=0\n",
        );
        assert_eq!(ks.len(), 2);
        assert_eq!(ks[0], ("db0".to_string(), 4, 1));
        assert_eq!(ks[1], ("db1".to_string(), 10, 0));
        assert!(parse_keyspace("").is_empty());
        assert!(parse_keyspace("# Keyspace\n").is_empty());
    }

    #[test]
    fn test_parse_bigkeys() {
        let text = "-------- summary -------\nSampled 5 keys in the keyspace!\n\nBiggest string found 'sess:abc' has 1024 bytes\nBiggest list found 'queue' has 320 entries\nBiggest hash found 'user:1' has 12 fields\n";
        let ks = parse_bigkeys(text);
        assert_eq!(ks.len(), 3);
        assert_eq!(ks[0].key_type, "string");
        assert_eq!(ks[0].key, "sess:abc");
        assert_eq!(ks[0].size, "1024 bytes");
        assert_eq!(ks[2].size, "12 fields");
        assert!(parse_bigkeys("Sampled 0 keys!\n").is_empty());
    }

    #[test]
    fn test_parse_used_memory() {
        assert_eq!(
            parse_used_memory("# Memory\nused_memory:1069128\nused_memory_human:1.02M\n"),
            "1.02M"
        );
        assert_eq!(parse_used_memory("# Memory\n"), "?");
    }
}
