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

/// 扫描匹配模式的键（最多 200 个），返回键名/类型/TTL
#[tauri::command(async)]
pub fn redis_scan(port: u16, db: u8, pattern: String) -> Result<Vec<RedisKeyInfo>, String> {
    let bin = redis_cli()?;
    let pattern = if pattern.trim().is_empty() { "*" } else { pattern.trim() };
    let out = Command::new(bin)
        .args([
            "--raw", "-p", &port.to_string(), "-n", &db.to_string(),
            "--scan", "--pattern", pattern,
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
        let key_type = run_redis_local(&["-p", &port.to_string(), "-n", &db.to_string(), "TYPE", &key])
            .unwrap_or_else(|| "unknown".into());
        // 键在 KEYS/SCAN 与 TYPE 之间过期时 TYPE 返回 none——不展示
        if key_type.trim() == "none" {
            continue;
        }
        let ttl: i64 = run_redis_local(&[
            "-p", &port.to_string(), "-n", &db.to_string(), "TTL", &key,
        ])
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(-2);
        result.push(RedisKeyInfo {
            key,
            key_type,
            ttl,
        });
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
    let key_type = run_redis_local(&[
        "-p", &port.to_string(), "-n", &db.to_string(), "TYPE", &key,
    ])
    .unwrap_or_else(|| "none".into());
    let ttl: i64 = run_redis_local(&[
        "-p", &port.to_string(), "-n", &db.to_string(), "TTL", &key,
    ])
    .and_then(|s| s.trim().parse().ok())
    .unwrap_or(-2);
    let value = match key_type.as_str() {
        "string" => run_redis_local(&["-p", &port.to_string(), "-n", &db.to_string(), "GET", &key])
            .unwrap_or_default(),
        "list" => run_redis_local(&[
            "-p", &port.to_string(), "-n", &db.to_string(), "LRANGE", &key, "0", "-1",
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
            "-p", &port.to_string(), "-n", &db.to_string(), "SMEMBERS", &key,
        ])
        .unwrap_or_default(),
        "zset" => run_redis_local(&[
            "-p", &port.to_string(), "-n", &db.to_string(), "ZRANGE", &key, "0", "-1", "WITHSCORES",
        ])
        .map(|s| {
            s.lines()
                .collect::<Vec<_>>()
                .chunks(2)
                .map(|c| format!("{} (score: {})", c[0], c.get(1).map(|s| s.to_string()).unwrap_or_default()))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default(),
        "hash" => run_redis_local(&[
            "-p", &port.to_string(), "-n", &db.to_string(), "HGETALL", &key,
        ])
        .map(|s| {
            s.lines()
                .collect::<Vec<_>>()
                .chunks(2)
                .map(|c| format!("{}: {}", c[0], c.get(1).map(|s| s.to_string()).unwrap_or_default()))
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
                    .map(|c| format!("{}: {}", c[0], c.get(1).map(|s| s.to_string()).unwrap_or_default()))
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
}
