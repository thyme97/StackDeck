//! 数据库定时备份（M12）：mysql/mariadb `--all-databases`、PostgreSQL `pg_dumpall` 全实例导出。
//! 落盘 backups/db/；应用内 30 分钟轮询线程到点执行（当日 ymd 标记防重）；按保留份数清理旧文件。
//! 与 db_browser::db_backup（单库手动导出）互补：这里面向"整实例 + 自动化"。

use serde::Serialize;
use std::path::{Path, PathBuf};

pub fn backup_dir() -> PathBuf {
    crate::mcp_data_dir().join("backups").join("db")
}

/// 备份文件名（纯函数）：db-<family>-YYYYMMDD-HHMMSS.<sql|archive>
pub fn backup_filename(family: &str, now: u64) -> String {
    let (y, m, d, hh, mm, ss) = crate::diagnostics::ymd_hms(now);
    let ext = if family == "mongo" { "archive" } else { "sql" };
    format!("db-{family}-{y:04}{m:02}{d:02}-{hh:02}{mm:02}{ss:02}.{ext}")
}

/// 执行一次全实例备份（family: mysql | postgres）
pub fn backup_once(family: &str, port: u16) -> Result<String, String> {
    let dir = backup_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let (bins, args): (&[&str], Vec<String>) = match family {
        "mysql" => (
            &["mysqldump", "mariadb-dump"],
            vec![
                "-h127.0.0.1".into(),
                "-P".into(),
                port.to_string(),
                "-uroot".into(),
                "--all-databases".into(),
            ],
        ),
        "postgres" => (
            &["pg_dumpall"],
            vec![
                "-h".into(),
                "127.0.0.1".into(),
                "-p".into(),
                port.to_string(),
            ],
        ),
        "mongo" => (
            &["mongodump"],
            vec![
                "--host".into(),
                "127.0.0.1".into(),
                "--port".into(),
                port.to_string(),
                "--archive".into(),
            ],
        ),
        _ => return Err("未知数据库类型".into()),
    };
    let Some(bin) = crate::db::client_bin(bins) else {
        return Err(format!(
            "未找到 {} 客户端",
            match family {
                "mysql" => "mysqldump",
                "mongo" => "mongodump",
                _ => "pg_dumpall",
            }
        ));
    };
    let out = std::process::Command::new(bin)
        .args(&args)
        .output()
        .map_err(|e| format!("执行失败: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "备份失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    // 空库/静默失败保护：全实例导出不可能小于 64 字节
    if out.stdout.len() < 64 {
        return Err("备份输出过小，疑似失败".into());
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = dir.join(backup_filename(family, now));
    std::fs::write(&path, &out.stdout).map_err(|e| format!("写入失败: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

/// 按文件名分组清理超限旧备份（纯目录操作；返回删除数）
pub fn prune_in(dir: &Path, keep: u32) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !(name.starts_with("db-") && (name.ends_with(".sql") || name.ends_with(".archive")))
            {
                return None;
            }
            Some((name, e.path()))
        })
        .collect();
    // 文件名含时间戳，字典序 = 时间序；新的在前
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut per_family: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut removed = 0;
    for (name, path) in files {
        let family = name
            .trim_start_matches("db-")
            .split('-')
            .next()
            .unwrap_or("")
            .to_string();
        let n = per_family.entry(family).or_insert(0);
        *n += 1;
        if *n > keep as usize && std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// 清理预览（M60）：超限文件数（只数不删）
pub fn prune_preview_in(dir: &Path, keep: u32) -> usize {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<(String, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            if !(name.starts_with("db-") && (name.ends_with(".sql") || name.ends_with(".archive")))
            {
                return None;
            }
            Some((name, e.path()))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut per_family: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut extra = 0;
    for (name, _) in files {
        let family = name
            .trim_start_matches("db-")
            .split('-')
            .next()
            .unwrap_or("")
            .to_string();
        let n = per_family.entry(family).or_insert(0);
        *n += 1;
        if *n > keep as usize {
            extra += 1;
        }
    }
    extra
}

/// 清理预览命令（M60）
#[tauri::command(async)]
pub fn db_backup_prune_preview(keep: u32) -> usize {
    prune_preview_in(&backup_dir(), keep)
}

/// 目标清单：目录内正在运行的数据库服务（id, family, 首端口）
pub fn targets() -> Vec<(String, String, u16)> {
    let catalog = crate::services::build_catalog(&crate::services::AppState::default());
    catalog
        .iter()
        .flat_map(|g| &g.services)
        .filter(|s| s.running)
        .filter_map(|s| {
            if let Some(family) = crate::db::db_family(&s.id) {
                return s
                    .ports
                    .first()
                    .map(|p| (s.id.clone(), family.to_string(), *p));
            }
            // M20：MongoDB 纳入定时备份
            if s.id == "mongodb" {
                return s
                    .ports
                    .first()
                    .map(|p| (s.id.clone(), "mongo".to_string(), *p));
            }
            None
        })
        .collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunResult {
    pub service: String,
    pub ok: bool,
    pub message: String,
}

fn force_all() -> Vec<RunResult> {
    targets()
        .into_iter()
        .map(|(id, family, port)| match backup_once(&family, port) {
            Ok(p) => RunResult {
                service: id,
                ok: true,
                message: p,
            },
            Err(e) => RunResult {
                service: id,
                ok: false,
                message: e,
            },
        })
        .collect()
}

/// 定时执行一轮（受开关控制；调用方负责 marker 与清理）
fn run_all() -> Vec<RunResult> {
    let (enabled, _, _) = crate::settings::load_db_backup(&crate::mcp_data_dir());
    if !enabled {
        return vec![];
    }
    force_all()
}

/// 手动触发命令（M12）：忽略定时开关，强制跑一轮
#[tauri::command(async)]
pub fn db_backup_run_now() -> Vec<RunResult> {
    force_all()
}

/// 上次定时执行日期（M31）：marker 文件内容（YYYYMMDD），格式化展示
#[tauri::command(async)]
pub fn db_backup_last_run() -> Option<String> {
    let marker = crate::mcp_data_dir().join(".db-backup-last");
    let raw = std::fs::read_to_string(marker).ok()?;
    let raw = raw.trim().to_string();
    if raw.len() != 8 || !raw.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(format!("{}-{}-{}", &raw[..4], &raw[4..6], &raw[6..8]))
}

/// 定时备份文件列表（复用 BackupEntry）
#[tauri::command(async)]
pub fn db_backup_list() -> Vec<crate::settings::BackupEntry> {
    crate::settings::list_backups_in(&backup_dir())
}

/// 恢复路径护栏（纯校验）：绝对路径 + 必须位于 backups/ 目录内
pub fn ensure_within(path: &Path, root: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() {
        return Err("路径必须是绝对路径".into());
    }
    let canon = path
        .canonicalize()
        .map_err(|e| format!("文件不存在: {e}"))?;
    let root_canon = std::fs::create_dir_all(root)
        .map(|_| root.canonicalize().unwrap_or_else(|_| root.to_path_buf()))
        .map_err(|e| e.to_string())?;
    if !canon.starts_with(&root_canon) {
        return Err("只允许恢复 backups/ 目录内的备份文件".into());
    }
    Ok(canon)
}

/// 一键恢复（M14）：mysql/mariadb → 客户端 stdin 回灌；postgres → psql -f 脚本执行
pub fn restore_once(family: &str, port: u16, path: &Path) -> Result<String, String> {
    let (bins, args): (&[&str], Vec<String>) = match family {
        "mysql" => (
            &["mysql", "mariadb"],
            vec![
                "-h127.0.0.1".into(),
                "-P".into(),
                port.to_string(),
                "-uroot".into(),
            ],
        ),
        "postgres" => (
            &["psql"],
            vec![
                "-h".into(),
                "127.0.0.1".into(),
                "-p".into(),
                port.to_string(),
                "-v".into(),
                "ON_ERROR_STOP=1".into(),
                "-f".into(),
                path.to_string_lossy().into_owned(),
            ],
        ),
        "mongo" => (
            &["mongorestore"],
            vec![
                "--host".into(),
                "127.0.0.1".into(),
                "--port".into(),
                port.to_string(),
                "--archive".into(),
                path.to_string_lossy().into_owned(),
                "--drop".into(),
            ],
        ),
        _ => return Err("未知数据库类型".into()),
    };
    let Some(bin) = crate::db::client_bin(bins) else {
        return Err(format!(
            "未找到 {} 客户端",
            match family {
                "mysql" => "mysql",
                "mongo" => "mongorestore",
                _ => "psql",
            }
        ));
    };
    let mut cmd = std::process::Command::new(bin);
    cmd.args(&args);
    if family == "mysql" {
        let f = std::fs::File::open(path).map_err(|e| format!("打开备份失败: {e}"))?;
        cmd.stdin(std::process::Stdio::from(f));
    }
    let _ = family;
    let out = cmd.output().map_err(|e| format!("执行失败: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "恢复失败: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(format!(
        "已从 {} 恢复",
        path.file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    ))
}

/// 恢复命令（M14）：护栏 → 执行 → 记事件
#[tauri::command(async)]
pub fn db_restore(family: String, port: u16, path: String) -> Result<String, String> {
    let root = crate::mcp_data_dir().join("backups");
    let canon = ensure_within(Path::new(&path), &root)?;
    let service = match family.as_str() {
        "mysql" => "mysql",
        "mongo" => "mongodb",
        _ => "postgresql",
    };
    let r = restore_once(&family, port, &canon);
    let dir = crate::mcp_data_dir();
    match &r {
        Ok(m) => crate::settings::record_service_event(
            &dir,
            service,
            &format!("备份恢复 {m}"),
            "db-restore",
            true,
        ),
        Err(e) => crate::settings::record_service_event(
            &dir,
            service,
            &format!("备份恢复失败：{e}"),
            "db-restore",
            false,
        ),
    }
    r
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 定时线程：30 分钟一轮；到配置小时且当日未跑 → 备份 + 清理 + 事件
pub fn spawn_watcher() {
    std::thread::spawn(|| loop {
        std::thread::sleep(std::time::Duration::from_secs(30 * 60));
        let _ = tick();
    });
}

fn tick() -> Result<(), String> {
    let dir = crate::mcp_data_dir();
    let (enabled, hour, keep) = crate::settings::load_db_backup(&dir);
    if !enabled || hour > 23 {
        return Ok(());
    }
    let now = now_secs();
    let today = {
        let (y, m, d, _, _, _) = crate::diagnostics::ymd_hms(now);
        format!("{y:04}{m:02}{d:02}")
    };
    let (_, _, _, now_hour, _, _) = crate::diagnostics::ymd_hms(now);
    if now_hour < hour {
        return Ok(());
    }
    let marker = dir.join(".db-backup-last");
    if std::fs::read_to_string(&marker).unwrap_or_default().trim() == today {
        return Ok(());
    }
    let results = run_all();
    let _ = std::fs::write(&marker, &today);
    prune_in(&backup_dir(), keep);
    for r in &results {
        let action = if r.ok {
            let fname = std::path::Path::new(&r.message)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            format!("定时备份完成 {fname}")
        } else {
            format!("定时备份失败：{}", r.message)
        };
        crate::settings::record_service_event(&dir, &r.service, &action, "db-backup", r.ok);
        if !r.ok {
            // M15：失败走 webhook 外送（与日志告警同通道）
            crate::notify::notify_async(&dir, &format!("{} 定时备份失败", r.service), &r.message);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_backup_filename() {
        // 2026-11-03 12:34:56 UTC = 1793709296
        let name = backup_filename("mysql", 1793709296);
        assert!(name.starts_with("db-mysql-20261103-"));
        assert!(name.ends_with(".sql"));
        assert!(backup_filename("postgres", 1793709296).starts_with("db-postgres-"));
        assert!(backup_filename("mongo", 1793709296).ends_with(".archive"));
    }

    #[test]
    fn test_prune_in() {
        let dir = std::env::temp_dir().join(format!("stackdeck-dbbackup-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        for n in [
            "db-mysql-20261101-030000.sql",
            "db-mysql-20261102-030000.sql",
            "db-mysql-20261103-030000.sql",
            "db-postgres-20261103-030000.sql",
            "db-mongo-20261102-030000.archive",
            "other.txt",
        ] {
            std::fs::write(dir.join(n), "x").unwrap();
        }
        assert_eq!(prune_in(&dir, 2), 1); // mysql 保留 2 删 1；postgres/mongo 各只 1 不动；other 不参与
        assert!(!dir.join("db-mysql-20261101-030000.sql").exists());
        assert!(dir.join("db-mysql-20261102-030000.sql").exists());
        assert!(dir.join("db-postgres-20261103-030000.sql").exists());
        assert!(dir.join("db-mongo-20261102-030000.archive").exists());
        assert!(dir.join("other.txt").exists());
    }

    #[test]
    fn test_ensure_within() {
        let root = std::env::temp_dir().join(format!("stackdeck-restore-{}", std::process::id()));
        let sub = root.join("db");
        std::fs::create_dir_all(&sub).unwrap();
        let f = sub.join("db-mysql-20261103-030000.sql");
        std::fs::write(&f, "x").unwrap();
        assert!(ensure_within(&f, &root).is_ok());
        let outside =
            std::env::temp_dir().join(format!("stackdeck-restore-out-{}.txt", std::process::id()));
        std::fs::write(&outside, "x").unwrap();
        assert!(ensure_within(&outside, &root).is_err());
        assert!(ensure_within(Path::new("relative.sql"), &root).is_err());
        let missing = root.join("db").join("nope.sql");
        assert!(ensure_within(&missing, &root).is_err());
    }

    #[test]
    fn test_targets_no_db_running_is_ok() {
        // 纯调用性测试：不 panic 即可（运行环境可能没有任何 db 在跑）
        let _ = targets();
    }
}
