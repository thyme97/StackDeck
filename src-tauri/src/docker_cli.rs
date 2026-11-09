//! Docker 只读浏览（F5）：docker ps -a 容器表 + 容器日志 tail。零写操作。
//! daemon 未运行时给出可操作提示（对标 FlyEnv 容器管理）。

use crate::util::{find_binary, run_capture};

pub(crate) fn docker_bin() -> Option<String> {
    find_binary("docker", false)
        .or_else(|| {
            let p = std::path::PathBuf::from("/usr/local/bin/docker");
            if p.is_file() {
                Some(p)
            } else {
                None
            }
        })
        .map(|p| p.to_string_lossy().into_owned())
}

fn is_daemon_down(msg: &str) -> bool {
    msg.contains("Cannot connect")
        || msg.contains("no such file or directory")
        || msg.contains("docker.sock")
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub ports: String,
}

/// 解析 docker ps --format '{{json .}}' 逐行 JSON（纯函数）
pub fn parse_containers(text: &str) -> Vec<ContainerInfo> {
    text.lines()
        .filter_map(|l| {
            let v: serde_json::Value = serde_json::from_str(l.trim()).ok()?;
            Some(ContainerInfo {
                id: v
                    .get("ID")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                name: v
                    .get("Names")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                image: v
                    .get("Image")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                state: v
                    .get("State")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                status: v
                    .get("Status")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                ports: v
                    .get("Ports")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
            })
        })
        .collect()
}

/// 容器列表（含已停止；daemon 未运行报友好错误）
pub fn list_containers() -> Result<Vec<ContainerInfo>, String> {
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令（请安装 Docker Desktop）".into());
    };
    // r17-66：体检检查 27 与 Docker 页共用——docker ps 无 daemon 时可能长时间僵住，超时兜底
    let out = crate::util::run_capture_timeout(
        &bin,
        ["ps", "-a", "--format", "{{json .}}"].as_slice(),
        std::time::Duration::from_secs(10),
    )
    .ok_or_else(|| "docker ps 超时（10s）——daemon 可能无响应".to_string())?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker ps 失败: {}", stderr.trim())
        });
    }
    Ok(parse_containers(&String::from_utf8_lossy(&out.stdout)))
}

/// 容器日志（--tail，只读）
pub fn container_logs(name: &str, tail: u32) -> Result<String, String> {
    if name.contains(' ') || name.contains(';') || name.contains('$') || name.is_empty() {
        return Err(format!("非法容器名: {name}"));
    }
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令".into());
    };
    let tail = tail.clamp(1, 1000);
    let out = run_capture(&bin, &["logs", "--tail", &tail.to_string(), name])
        .map_err(|e| format!("docker 启动失败: {e}"))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker logs 失败: {}", stderr.trim())
        });
    }
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

// ---------- Compose 项目浏览（F20） ----------

#[derive(Debug, Clone, serde::Serialize)]
pub struct ComposeProject {
    pub name: String,
    pub status: String,
    pub config_files: String,
}

/// 解析 `docker compose ls --format json`（数组或逐行 JSON，纯函数）
pub fn parse_compose_ls(text: &str) -> Vec<ComposeProject> {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "[]" {
        return vec![];
    }
    let mut out = vec![];
    let parsed: serde_json::Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(_) => return vec![],
    };
    let arr: Vec<serde_json::Value> = match parsed {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(o) => vec![serde_json::Value::Object(o)],
        _ => vec![],
    };
    for v in arr {
        out.push(ComposeProject {
            name: v
                .get("Name")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            status: v
                .get("Status")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
            config_files: v
                .get("ConfigFiles")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string(),
        });
    }
    out
}

/// compose 项目列表
#[tauri::command(async)]
pub fn compose_projects() -> Result<Vec<ComposeProject>, String> {
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令（请安装 Docker Desktop）".into());
    };
    let out = run_capture(&bin, &["compose", "ls", "--format", "json"])
        .map_err(|e| format!("docker 启动失败: {e}"))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker compose ls 失败: {}", stderr.trim())
        });
    }
    Ok(parse_compose_ls(&String::from_utf8_lossy(&out.stdout)))
}

/// 某项目的容器（label 过滤；复用 parse_containers）
#[tauri::command(async)]
pub fn compose_project_containers(name: &str) -> Result<Vec<ContainerInfo>, String> {
    if name.contains(' ') || name.contains(';') || name.contains('$') || name.is_empty() {
        return Err(format!("非法项目名: {name}"));
    }
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令".into());
    };
    let out = run_capture(
        &bin,
        &[
            "ps",
            "-a",
            "--filter",
            &format!("label=com.docker.compose.project={name}"),
            "--format",
            "{{json .}}",
        ],
    )
    .map_err(|e| format!("docker 启动失败: {e}"))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker ps 失败: {}", stderr.trim())
        });
    }
    Ok(parse_containers(&String::from_utf8_lossy(&out.stdout)))
}

/// 容器操作（F22）：start/stop/restart（标准 docker 命令，名字守卫同 logs）
#[tauri::command(async)]
pub fn docker_container_action(name: String, action: String) -> Result<String, String> {
    if name.contains(' ') || name.contains(';') || name.contains('$') || name.is_empty() {
        return Err(format!("非法容器名: {name}"));
    }
    if !matches!(action.as_str(), "start" | "stop" | "restart") {
        return Err(format!("不支持的操作: {action}"));
    }
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令".into());
    };
    let out = run_capture(&bin, &[&action, &name]).map_err(|e| format!("docker 启动失败: {e}"))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker {action} 失败: {}", stderr.trim())
        });
    }
    Ok(format!("{} {}", action, name))
}

/// Compose 项目级操作（H1）：up -d / stop / restart
/// 统一带 `-p 项目名` + `-f` 全部 ConfigFiles（compose ls 提供，逗号分隔）；up 映射 `compose up -d`。
pub fn compose_action_inner(
    name: &str,
    action: &str,
    config_files: Option<&str>,
) -> Result<String, String> {
    if name.contains(' ') || name.contains(';') || name.contains('$') || name.is_empty() {
        return Err(format!("非法项目名: {name}"));
    }
    if !matches!(action, "up" | "stop" | "restart") {
        return Err(format!("不支持的操作: {action}"));
    }
    let cfgs: Vec<&str> = config_files
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if cfgs.is_empty() {
        return Err("缺少 compose 配置文件路径（请刷新项目列表后重试）".into());
    }
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令".into());
    };
    let mut args: Vec<&str> = vec!["-p", name];
    for cfg in &cfgs {
        args.push("-f");
        args.push(cfg);
    }
    match action {
        "up" => args.extend(["up", "-d"]),
        other => args.push(other),
    }
    let out = run_capture(&bin, &args).map_err(|e| format!("docker 启动失败: {e}"))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker compose {action} 失败: {}", stderr.trim())
        });
    }
    Ok(format!("compose {action} {name}"))
}

/// Compose 项目级操作（H1）命令包装
#[tauri::command(async)]
pub fn docker_compose_action(
    name: String,
    action: String,
    config_files: Option<String>,
) -> Result<String, String> {
    compose_action_inner(&name, &action, config_files.as_deref())
}

/// Compose 项目日志（H3）：compose -p name -f cfg logs --tail N（合并 stdout+stderr）
pub fn compose_logs_inner(
    name: &str,
    config_files: Option<&str>,
    tail: u32,
) -> Result<String, String> {
    if name.contains(' ') || name.contains(';') || name.contains('$') || name.is_empty() {
        return Err(format!("非法项目名: {name}"));
    }
    let cfgs: Vec<&str> = config_files
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if cfgs.is_empty() {
        return Err("缺少 compose 配置文件路径（请刷新项目列表后重试）".into());
    }
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令".into());
    };
    let tail = tail.clamp(1, 1000);
    let mut args: Vec<&str> = vec!["compose", "-p", name];
    for cfg in &cfgs {
        args.push("-f");
        args.push(cfg);
    }
    let tail_s = tail.to_string();
    args.extend(["logs", "--tail", &tail_s]);
    let out = run_capture(&bin, &args).map_err(|e| format!("docker 启动失败: {e}"))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker compose logs 失败: {}", stderr.trim())
        });
    }
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

/// Compose 项目日志（H3）命令包装
#[tauri::command(async)]
pub fn docker_compose_logs(
    name: String,
    config_files: Option<String>,
    tail: Option<u32>,
) -> Result<String, String> {
    compose_logs_inner(&name, config_files.as_deref(), tail.unwrap_or(60))
}

/// 容器详情（H18）
#[derive(Debug, Clone, serde::Serialize)]
pub struct ContainerDetail {
    pub name: String,
    pub image: String,
    pub state: String,
    pub started_at: String,
    pub restart_policy: String,
    pub ports: Vec<String>,
    pub mounts: Vec<String>,
    pub networks: Vec<String>,
}

/// 解析 `docker inspect` 输出（JSON 数组取首个；纯函数）
pub fn parse_inspect(text: &str) -> Result<ContainerDetail, String> {
    let v: serde_json::Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("inspect 输出解析失败: {e}"))?;
    let c = v
        .as_array()
        .and_then(|a| a.first())
        .ok_or("inspect 输出为空")?;
    let name = c["Name"]
        .as_str()
        .unwrap_or("")
        .trim_start_matches('/')
        .to_string();
    if name.is_empty() {
        return Err("inspect 输出缺少 Name".into());
    }
    let mut ports = vec![];
    if let Some(map) = c["NetworkSettings"]["Ports"].as_object() {
        for (k, bindings) in map {
            match bindings.as_array() {
                Some(bs) if !bs.is_empty() => {
                    for b in bs {
                        let host = format!(
                            "{}:{}",
                            b["HostIp"].as_str().unwrap_or("0.0.0.0"),
                            b["HostPort"].as_str().unwrap_or("?")
                        );
                        ports.push(format!("{host} -> {k}"));
                    }
                }
                _ => ports.push(format!("{k} (未映射)")),
            }
        }
    }
    let mounts: Vec<String> = c["Mounts"]
        .as_array()
        .map(|ms| {
            ms.iter()
                .map(|m| {
                    let src = m["source"]
                        .as_str()
                        .or_else(|| m["Source"].as_str())
                        .unwrap_or("?");
                    let dst = m["destination"]
                        .as_str()
                        .or_else(|| m["Destination"].as_str())
                        .unwrap_or("?");
                    format!("{src} -> {dst}")
                })
                .collect()
        })
        .unwrap_or_default();
    let networks: Vec<String> = c["NetworkSettings"]["Networks"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    Ok(ContainerDetail {
        name,
        image: c["Config"]["Image"].as_str().unwrap_or("?").to_string(),
        state: c["State"]["Status"].as_str().unwrap_or("?").to_string(),
        started_at: c["State"]["StartedAt"].as_str().unwrap_or("").to_string(),
        restart_policy: c["HostConfig"]["RestartPolicy"]["Name"]
            .as_str()
            .unwrap_or("no")
            .to_string(),
        ports,
        mounts,
        networks,
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ContainerStat {
    pub name: String,
    pub cpu: String,
    pub mem: String,
}

/// 解析 docker stats --no-stream 输出（纯函数，TSV 两列制表符分隔）
pub fn parse_stats(text: &str) -> Vec<ContainerStat> {
    let mut out = vec![];
    for line in text.lines() {
        let cols: Vec<&str> = line.split('\t').map(str::trim).collect();
        if cols.len() < 3 || cols[0].is_empty() {
            continue;
        }
        out.push(ContainerStat {
            name: cols[0].to_string(),
            cpu: cols[1].to_string(),
            mem: cols[2].to_string(),
        });
    }
    out
}

/// 容器资源占用（L5 命令）
#[tauri::command(async)]
pub fn docker_container_stats() -> Result<Vec<ContainerStat>, String> {
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令".into());
    };
    let out = run_capture(
        &bin,
        &[
            "stats",
            "--no-stream",
            "--format",
            "{{.Name}}\t{{.CPUPerc}}\t{{.MemUsage}}",
        ],
    )
    .map_err(|e| format!("docker 启动失败: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker stats 失败: {}", stderr.trim())
        });
    }
    Ok(parse_stats(&String::from_utf8_lossy(&out.stdout)))
}

/// daemon 可用性（J9：诊断与 Docker 页共用）
pub fn daemon_ok() -> bool {
    let Some(bin) = docker_bin() else {
        return false;
    };
    // r17-68：checkup 17/Docker 页横幅共用——daemon 缺席时 docker info 可能僵住，5s 兜底
    crate::util::run_capture_timeout(
        &bin,
        ["info", "--format", "ok"].as_slice(),
        std::time::Duration::from_secs(5),
    )
    .map(|o| o.status.success())
    .unwrap_or(false)
}

/// Docker daemon 状态（J9 命令：installed / running）
#[tauri::command(async)]
pub fn docker_daemon_status() -> (bool, bool) {
    (docker_bin().is_some(), daemon_ok())
}

/// 容器详情（H18）命令包装
#[tauri::command(async)]
pub fn docker_container_detail(name: String) -> Result<ContainerDetail, String> {
    if name.contains(' ') || name.contains(';') || name.contains('$') || name.is_empty() {
        return Err(format!("非法容器名: {name}"));
    }
    let Some(bin) = docker_bin() else {
        return Err("未找到 docker 命令".into());
    };
    let out =
        run_capture(&bin, &["inspect", &name]).map_err(|e| format!("docker 启动失败: {e}"))?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() {
        return Err(if is_daemon_down(&stderr) {
            "Docker daemon 未运行——请先启动 Docker Desktop".into()
        } else {
            format!("docker inspect 失败: {}", stderr.trim())
        });
    }
    parse_inspect(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_container_action_guard() {
        assert!(docker_container_action("".into(), "start".into()).is_err());
        assert!(docker_container_action("a b".into(), "start".into()).is_err());
        assert!(docker_container_action("web".into(), "rm".into()).is_err()); // 只放行三动作
        assert!(docker_container_action("web".into(), "dance".into()).is_err());
    }

    #[test]
    fn test_compose_action_guard() {
        // 项目名守卫（校验顺序在 docker_bin 之前，不需要 docker 存在）
        assert!(compose_action_inner("", "up", Some("/x/docker-compose.yml")).is_err());
        assert!(compose_action_inner("a b", "up", Some("/x/docker-compose.yml")).is_err());
        assert!(compose_action_inner("a;b", "up", Some("/x/docker-compose.yml")).is_err());
        // 动词白名单：rm/down 不放行
        assert!(compose_action_inner("web", "rm", Some("/x/docker-compose.yml")).is_err());
        assert!(compose_action_inner("web", "down", Some("/x/docker-compose.yml")).is_err());
        // 缺 ConfigFiles 拒绝
        assert!(compose_action_inner("web", "up", None).is_err());
        assert!(compose_action_inner("web", "restart", Some(" , ")).is_err());
    }

    #[test]
    fn test_parse_stats() {
        let text = "web\t0.15%\t12.3MiB / 1GiB\ncache\t1.20%\t8.1MiB / 1GiB\n\n";
        let st = parse_stats(text);
        assert_eq!(st.len(), 2);
        assert_eq!(st[0].name, "web");
        assert_eq!(st[1].cpu, "1.20%");
        assert!(parse_stats("").is_empty());
    }

    #[test]
    fn test_parse_inspect() {
        let text = r#"[{"Name":"/web","Config":{"Image":"nginx:1.27"},"State":{"Status":"running","StartedAt":"2026-11-01T08:00:00Z"},"HostConfig":{"RestartPolicy":{"Name":"unless-stopped"}},"NetworkSettings":{"Ports":{"80/tcp":[{"HostIp":"0.0.0.0","HostPort":"8080"}],"443/tcp":null}},"Mounts":[{"source":"/srv/www","destination":"/usr/share/nginx/html"}]}]"#;
        let d = parse_inspect(text).unwrap();
        assert_eq!(d.name, "web");
        assert_eq!(d.image, "nginx:1.27");
        assert_eq!(d.state, "running");
        assert_eq!(d.restart_policy, "unless-stopped");
        assert!(d.ports.contains(&"0.0.0.0:8080 -> 80/tcp".to_string()));
        assert!(d.ports.contains(&"443/tcp (未映射)".to_string()));
        assert!(d.mounts[0].contains("/srv/www -> /usr/share/nginx/html"));
        assert!(parse_inspect("[]").is_err());
        assert!(parse_inspect("not json").is_err());
    }

    #[test]
    fn test_compose_logs_guard() {
        assert!(compose_logs_inner("", Some("/x/dc.yml"), 60).is_err());
        assert!(compose_logs_inner("a b", Some("/x/dc.yml"), 60).is_err());
        assert!(compose_logs_inner("web", None, 60).is_err());
    }

    #[test]
    fn test_parse_compose_ls() {
        let text =
            r#"[{"Name":"myapp","Status":"running(2)","ConfigFiles":"/x/docker-compose.yml"}]"#;
        let list = parse_compose_ls(text);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "myapp");
        assert_eq!(list[0].status, "running(2)");
        assert!(parse_compose_ls("[]").is_empty());
        assert!(parse_compose_ls("").is_empty());
        assert!(parse_compose_ls("not json").is_empty());
    }

    #[test]
    fn test_compose_name_guard() {
        assert!(compose_project_containers("").is_err());
        assert!(compose_project_containers("a;b").is_err());
        assert!(compose_project_containers("a b").is_err());
    }

    #[test]
    fn test_parse_containers() {
        let text = r#"{"Command":"\"nginx -g 'daemon…'\"","CreatedAt":"2026-10-30 10:00:00 +0800 CST","ID":"a1b2c3d4e5","Image":"nginx:1.27","Labels":"","LocalVolumes":"0","Mounts":"","Names":"web","Networks":"bridge","Ports":"0.0.0.0:8080->80/tcp","RunningFor":"2 days","State":"exited","Status":"Exited (0) 2 days ago"}
{"Command":"\"redis-server\"","CreatedAt":"2026-10-31 09:00:00 +0800 CST","ID":"f6e5d4c3b2","Image":"redis:7","Labels":"","LocalVolumes":"1","Mounts":"","Names":"cache","Networks":"bridge","Ports":"0.0.0.0:6379->6379/tcp","RunningFor":"26 hours","State":"running","Status":"Up 26 hours"}
"#;
        let list = parse_containers(text);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "web");
        assert_eq!(list[0].state, "exited");
        assert_eq!(list[1].image, "redis:7");
        assert!(list[1].ports.contains("6379"));
        assert!(parse_containers("").is_empty());
        assert!(parse_containers("not json\n").is_empty());
    }

    #[test]
    fn test_container_logs_name_guard() {
        assert!(container_logs("", 50).is_err());
        assert!(container_logs("a;b", 50).is_err());
        assert!(container_logs("a b", 50).is_err());
    }
}

#[tauri::command(async)]
pub fn docker_containers() -> Result<Vec<ContainerInfo>, String> {
    list_containers()
}

#[tauri::command(async)]
pub fn docker_logs(name: String, tail: u32) -> Result<String, String> {
    container_logs(&name, tail)
}
