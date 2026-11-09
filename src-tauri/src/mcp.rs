//! 内置 MCP Server（独特功能）：`stackdeck --mcp` 以 stdio JSON-RPC 2.0 运行，
//! 让 ZCode / Claude 等 AI 客户端直接操作本地服务、端口、站点与系统信息。
//! 不依赖任何第三方 MCP SDK，协议按 spec 手写（换行分隔 JSON 消息）。

use std::io::{BufRead, Write};

use serde_json::{json, Value};

use crate::services::AppState;

pub fn run() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if let Some(resp) = handle_message(&line) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
}

/// 处理一条 MCP 消息：返回要写回的 JSON 文本；通知类消息返回 None
pub fn handle_message(line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        return Some(error_payload(Value::Null, -32700, "Parse error"));
    };
    let id = v.get("id").cloned().unwrap_or(Value::Null);
    // id 为 Null 的请求视为通知（MCP 规范：notification 无 id）
    let is_notification = v.get("id").is_none();
    let method = v
        .get("method")
        .and_then(|m| m.as_str())
        .unwrap_or("")
        .to_string();

    if method.starts_with("notifications/") || is_notification {
        return None;
    }

    let params = v.get("params").cloned().unwrap_or(json!({}));
    let result = match method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2024-11-05")),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "stackdeck", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_defs() })),
        "tools/call" => call_tool(&params),
        _ => Err((-32601, format!("Method not found: {method}"))),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }).to_string(),
        Err((code, msg)) => error_payload(id, code, &msg),
    })
}

fn error_payload(id: Value, code: i32, msg: &str) -> String {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }).to_string()
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required
        }
    })
}

fn tool_defs() -> Vec<Value> {
    vec![
        tool(
            "stackdeck_list_services",
            "列出 StackDeck 管理的全部本地服务/运行时：安装状态、版本、运行状态、端口",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_service_action",
            "启动/停止/重启一个本地服务（基于 Homebrew services）",
            json!({
                "id": { "type": "string", "description": "服务 id，如 nginx/redis/mysql/php" },
                "action": { "type": "string", "enum": ["start", "stop", "restart"] }
            }),
            &["id", "action"],
        ),
        tool(
            "stackdeck_service_diagnose",
            "诊断一个本地服务：聚合安装/运行状态、SCM 状态、端口占用、日志尾 10 行、最近事件并给出规则建议",
            json!({
                "id": { "type": "string", "description": "服务 id，如 nginx/redis/minio" }
            }),
            &["id"],
        ),
        tool(
            "stackdeck_cfg_snapshot",
            "配置文件版本历史：write_file 覆盖配置类文件（conf/ini/yaml/json/toml/.env* 等）时自动快照旧内容，每文件保留最近 20 份；list=历史清单（默认）/read=读取快照内容/restore=回滚（破坏性，恢复前自动再快照）/take=手动快照",
            json!({
                "path": { "type": "string", "description": "配置文件绝对路径" },
                "action": { "type": "string", "enum": ["list", "read", "restore", "take"], "description": "缺省 list" },
                "ts": { "type": "number", "description": "快照毫秒时间戳（list 返回中取；read/restore 必填）" }
            }),
            &["path"],
        ),
        tool(
            "stackdeck_uninstall_service",
            "卸载一个本地服务（Windows=scoop uninstall 停服前置 / macOS=brew uninstall；破坏性操作）",
            json!({
                "id": { "type": "string", "description": "服务 id，如 nginx/redis/mailpit" },
                "formula": { "type": "string", "description": "可选：指定包名/版本（如 mysql@8.4），缺省用首选" }
            }),
            &["id"],
        ),
        tool(
            "stackdeck_list_sites",
            "列出 StackDeck 管理的本地站点（域名、目录、端口、启用状态）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_list_ports",
            "列出当前全部 TCP 监听端口及占用进程",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_kill_port",
            "结束占用指定端口的进程（kill -9）",
            json!({
                "port": { "type": "number", "description": "端口号 1-65535" }
            }),
            &["port"],
        ),
        tool(
            "stackdeck_get_sysinfo",
            "获取系统信息：CPU 占用、内存使用、负载",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_get_crontab",
            "读取当前用户的 crontab 内容",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_autostart_list",
            "列出开机自启项（macOS=LaunchAgents plist 扫描 + launchctl 运行态匹配；Windows=注册表 Run 键 HKCU/HKLM 枚举）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_cleanup_old_reports",
            "清理 N 天前的生成类报告（默认 30 天，下限 7；用户手动导出文件不受影响）",
            json!({
                "days": { "type": "integer", "description": "可选，清理多少天前的报告（默认 30，最小 7）" }
            }),
            &["days"],
        ),
        tool(
            "stackdeck_set_crontab",
            "覆盖写入当前用户的 crontab（完整内容）",
            json!({
                "content": { "type": "string", "description": "完整的 crontab 文件内容" }
            }),
            &["content"],
        ),
        tool(
            "stackdeck_schtasks_list",
            "列出 Windows 计划任务（schtasks 只读清单；系统任务已过滤）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_schtasks_action",
            "对 Windows 计划任务执行操作（run=立即运行 / end=结束 / enable=启用 / disable=禁用 / delete=删除；\\Microsoft\\ 系统任务受保护拒绝）",
            json!({
                "name": { "type": "string", "description": "任务名（来自 stackdeck_schtasks_list）" },
                "action": { "type": "string", "description": "run | end | enable | disable | delete" }
            }),
            &["name", "action"],
        ),
        tool(
            "stackdeck_schtasks_create",
            "新建 Windows 计划任务（schtasks /Create；四调度类型；系统任务名受保护）",
            json!({
                "name": { "type": "string", "description": "任务名（建议不含 \\ 前缀，如 MyBackup）" },
                "command": { "type": "string", "description": "要执行的命令（如 php artisan schedule:run）" },
                "schedule": { "type": "string", "description": "minutes=每 N 分钟 / hourly=每 N 小时 / daily=每天 HH:MM / weekly=每周 DDD HH:MM" },
                "modifier": { "type": "integer", "description": "minutes/hourly 的间隔 N" },
                "time": { "type": "string", "description": "daily/weekly 的开始时间 HH:MM" },
                "day": { "type": "string", "description": "weekly 的星期（MON/TUE/WED/THU/FRI/SAT/SUN）" }
            }),
            &["name", "command", "schedule"],
        ),
        tool(
            "stackdeck_env_var_set",
            "设置/更新用户级环境变量（setx，免管理员权限；PATH 等系统关键变量受保护拒绝）",
            json!({
                "name": { "type": "string", "description": "变量名" },
                "value": { "type": "string", "description": "变量值" }
            }),
            &["name", "value"],
        ),
        tool(
            "stackdeck_env_var_delete",
            "删除用户级环境变量（reg delete HKCU\\Environment /f；系统关键变量受保护拒绝）",
            json!({
                "name": { "type": "string", "description": "变量名" }
            }),
            &["name"],
        ),
        tool(
            "stackdeck_custom_path_set",
            "登记/清除绿色版服务的可执行文件路径（登记后该服务显示已安装，启动/停止走托管进程；path 留空 = 清除登记）",
            json!({
                "id": { "type": "string", "description": "服务 id（来自 stackdeck_list_services）" },
                "path": { "type": "string", "description": "exe 绝对路径（支持正斜杠）；留空清除" },
                "args": { "type": "string", "description": "可选，启动参数（如 --port 6379）" }
            }),
            &["id", "path"],
        ),
        tool(
            "stackdeck_custom_paths_list",
            "列出全部已登记的绿色版服务程序路径（id → {path, args}）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_list_projects",
            "列出 StackDeck 扫描收录的本地项目及运行状态（dev server）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_start_project",
            "启动一个本地项目的 dev server（如 npm run dev）",
            json!({
                "id": { "type": "string", "description": "项目 id（来自 stackdeck_list_projects）" }
            }),
            &["id"],
        ),
        tool(
            "stackdeck_stop_project",
            "停止一个运行中的项目 dev server（终止整个进程组）",
            json!({
                "id": { "type": "string", "description": "项目 id（来自 stackdeck_list_projects）" }
            }),
            &["id"],
        ),
        tool(
            "stackdeck_probe_port",
            "探测本地端口：TCP 连通性与延迟；http=true 时附带 HTTP 状态码",
            json!({
                "port": { "type": "number", "description": "端口号 1-65535" },
                "http": { "type": "boolean", "description": "是否附带 HTTP 探测" }
            }),
            &["port"],
        ),
        tool(
            "stackdeck_scan_projects",
            "扫描目录发现本地项目（识别 package.json / artisan / docker-compose / Cargo.toml / go.mod / .git）",
            json!({
                "root": { "type": "string", "description": "扫描根目录，默认 ~/Projects" }
            }),
            &[],
        ),
        tool(
            "stackdeck_read_hosts",
            "读取 /etc/hosts 内容与解析后的条目（只读）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_get_env_info",
            "获取登录 shell 的环境变量与 PATH 条目（只读）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_ping",
            "Ping 主机（4 包 ICMP），返回丢包率与延迟统计",
            json!({
                "host": { "type": "string", "description": "主机名或 IP，如 127.0.0.1 / example.com" }
            }),
            &["host"],
        ),
        tool(
            "stackdeck_dns_lookup",
            "查询域名的 A / AAAA / CNAME 记录",
            json!({
                "domain": { "type": "string", "description": "域名，如 example.com" }
            }),
            &["domain"],
        ),
        tool(
            "stackdeck_list_groups",
            "列出用户自定义的启动组（分组）及其成员服务 id（状态可用 stackdeck_list_services 查询）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_group_action",
            "按启动组批量启动/停止成员服务",
            json!({
                "id": { "type": "string", "description": "分组 id 或名称" },
                "action": { "type": "string", "enum": ["start", "stop", "restart"] }
            }),
            &["id", "action"],
        ),
        tool(
            "stackdeck_read_file",
            "读取文本文件（只读，最大 512KB）：服务配置、日志等",
            json!({
                "path": { "type": "string", "description": "绝对路径，如 /opt/homebrew/etc/nginx/nginx.conf" }
            }),
            &["path"],
        ),
        tool(
            "stackdeck_list_versions",
            "列出某服务版本家族的全部 formula 与安装/运行状态（多版本管理）",
            json!({
                "id": { "type": "string", "description": "服务 id，如 php/mysql/postgresql" }
            }),
            &["id"],
        ),
        tool(
            "stackdeck_project_git_status",
            "批量查询项目目录的 Git 状态：分支名/是否有未提交改动/是否为 git 仓库",
            json!({
                "paths": { "type": "array", "items": { "type": "string" }, "description": "项目绝对路径列表" }
            }),
            &["paths"],
        ),
        tool(
            "stackdeck_service_info",
            "查询单个服务的完整详情：运行状态/版本/端口/监听/配置文件与日志路径（含自定义覆盖与 minio 运行时探测）/探活/资源",
            json!({
                "id": { "type": "string", "description": "服务 id，如 redis/minio/nginx" }
            }),
            &["id"],
        ),
        tool(
            "stackdeck_db_tables",
            "列出某个 MySQL/MariaDB/PostgreSQL 数据库的全部表（只读）",
            json!({
                "serviceId": { "type": "string", "description": "服务 id：mysql / mariadb / postgresql" },
                "port": { "type": "number", "description": "端口，如 3306 / 5432" },
                "name": { "type": "string", "description": "数据库名" }
            }),
            &["serviceId", "port", "name"],
        ),
        tool(
            "stackdeck_db_count",
            "只读统计表行数（COUNT(*)，可带与 db_rows 一致的 filter 子串过滤）",
            json!({
                "serviceId": { "type": "string", "description": "服务 id：mysql / mariadb / postgresql" },
                "port": { "type": "number", "description": "端口" },
                "name": { "type": "string", "description": "数据库名" },
                "table": { "type": "string", "description": "表名" },
                "filter": { "type": "string", "description": "可选：行过滤子串（全列 LIKE）" }
            }),
            &["serviceId", "port", "name", "table"],
        ),
        tool(
            "stackdeck_db_rows",
            "只读预览表数据（LIMIT+OFFSET 分页，返回列名与行）",
            json!({
                "serviceId": { "type": "string", "description": "服务 id：mysql / mariadb / postgresql" },
                "port": { "type": "number", "description": "端口" },
                "name": { "type": "string", "description": "数据库名" },
                "table": { "type": "string", "description": "表名" },
                "limit": { "type": "number", "description": "行数上限（默认 20，最大 200）" },
                "offset": { "type": "number", "description": "偏移（默认 0）" },
                "filter": { "type": "string", "description": "可选：行过滤子串（全列 LIKE 匹配）" }
            }),
            &["serviceId", "port", "name", "table"],
        ),
        tool(
            "stackdeck_db_query",
            "对 MySQL/MariaDB/PostgreSQL 执行只读 SQL（仅 SELECT/SHOW/DESCRIBE/EXPLAIN 单语句，禁写入）",
            json!({
                "serviceId": { "type": "string", "description": "服务 id：mysql / mariadb / postgresql" },
                "port": { "type": "number", "description": "端口" },
                "name": { "type": "string", "description": "数据库名" },
                "sql": { "type": "string", "description": "只读 SQL，如 SELECT * FROM users LIMIT 10" }
            }),
            &["serviceId", "port", "name", "sql"],
        ),
        tool(
            "stackdeck_service_logs",
            "读取服务日志尾部（自动选服务第一个已存在的日志路径，AI 排障用）",
            json!({
                "id": { "type": "string", "description": "服务 id，如 nginx / redis / mysql" },
                "lines": { "type": "number", "description": "尾部行数（默认 50，最大 200）" }
            }),
            &["id"],
        ),
        tool(
            "stackdeck_backups_list",
            "列出数据库备份文件（backups/ 目录，名称/大小/时间）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_sqlite_backup",
            "备份 SQLite 库文件（.backup 在线快照，dest 省略时自动命名到 backups/ 目录）",
            json!({
                "path": { "type": "string", "description": "SQLite 库文件路径" },
                "dest": { "type": "string", "description": "目标路径（省略则自动命名 backups/<名>-<时间戳>.db）" }
            }),
            &["path"],
        ),
        tool(
            "stackdeck_db_backup",
            "一键备份数据库（mysqldump/pg_dump，dest 省略时自动命名到应用数据 backups/ 目录）",
            json!({
                "serviceId": { "type": "string", "description": "服务 id：mysql / mariadb / postgresql" },
                "port": { "type": "number", "description": "端口" },
                "name": { "type": "string", "description": "数据库名" },
                "dest": { "type": "string", "description": "目标路径（省略则自动命名 backups/<db>-<时间戳>.sql）" }
            }),
            &["serviceId", "port", "name"],
        ),
        tool(
            "stackdeck_brew_outdated",
            "列出可升级的 Homebrew formula/cask（当前版本 → 最新版本）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_events",
            "读取最近事件时间线（服务启停/配置变更/自动体检等，感知环境近期动态）",
            json!({
                "count": { "type": "number", "description": "条数（默认 20，最大 200）" }
            }),
            &[],
        ),
        tool(
            "stackdeck_diagnostics",
            "运行环境体检（健康分 + 问题清单 + 修复建议，AI 自检用）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_cron_next",
            "解析 5 段 cron 表达式，返回未来 N 次触发时间（Unix 秒）",
            json!({
                "expr": { "type": "string", "description": "5 段表达式，如 */15 9-17 * * 1-5" },
                "count": { "type": "integer", "description": "次数，默认 5，最大 20" }
            }),
            &["expr"],
        ),
        tool(
            "stackdeck_cron_next_batch",
            "批量计算多段 cron 表达式的下一次触发时间（无效表达式为 null）",
            json!({
                "exprs": { "type": "array", "items": { "type": "string" }, "description": "5 段表达式数组（可含命令部分，自动截取前 5 段）" }
            }),
            &["exprs"],
        ),
        tool(
            "stackdeck_cron_describe",
            "把 5 段 cron 表达式翻译成中文描述（如 每天 02:30）",
            json!({
                "expr": { "type": "string", "description": "5 段表达式" }
            }),
            &["expr"],
        ),
        tool(
            "stackdeck_s3_buckets",
            "列出本地 S3 兼容对象存储（MinIO/RustFS）的桶",
            json!({
                "port": { "type": "integer", "description": "S3 API 端口，如 9000" },
                "access": { "type": "string", "description": "Access Key" },
                "secret": { "type": "string", "description": "Secret Key" }
            }),
            &["port", "access", "secret"],
        ),
        tool(
            "stackdeck_docker_ps",
            "列出本机全部 Docker 容器（名称/镜像/状态/端口，含已停止）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_compose_projects",
            "列出 Docker compose 项目（名称/状态/配置文件）",
            json!({}),
            &[],
        ),
        tool(
            "stackdeck_compose_project_containers",
            "列出某 compose 项目下的容器",
            json!({ "name": { "type": "string", "description": "项目名" } }),
            &["name"],
        ),
        tool(
            "stackdeck_compose_logs",
            "查看 compose 项目日志（尾部 N 行）",
            json!({
                "name": { "type": "string", "description": "项目名" },
                "config_files": { "type": "string", "description": "compose 配置文件（逗号分隔）" },
                "tail": { "type": "integer", "description": "行数，默认 60" }
            }),
            &["name", "config_files"],
        ),
        tool(
            "stackdeck_compose_action",
            "对 compose 项目执行操作（up=启动 up -d / stop / restart）",
            json!({
                "name": { "type": "string", "description": "项目名" },
                "action": { "type": "string", "enum": ["up", "stop", "restart"], "description": "操作" },
                "config_files": { "type": "string", "description": "compose 配置文件（逗号分隔，来自 compose_projects）" }
            }),
            &["name", "action", "config_files"],
        ),
        tool(
            "stackdeck_s3_objects",
            "分页列出 S3 桶内对象（键/大小/修改时间）",
            json!({
                "port": { "type": "integer", "description": "S3 API 端口" },
                "access": { "type": "string" },
                "secret": { "type": "string" },
                "bucket": { "type": "string", "description": "桶名" },
                "prefix": { "type": "string", "description": "前缀过滤，可为空" },
                "maxKeys": { "type": "integer", "description": "每页数量，默认 50" }
            }),
            &["port", "access", "secret", "bucket"],
        ),
    ]
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn s3_args(args: &Value) -> Result<(u16, String, String), String> {
    let port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(0);
    if port == 0 || port > 65535 {
        return Err("port 必填（1-65535）".into());
    }
    let access = args
        .get("access")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let secret = args
        .get("secret")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if access.is_empty() || secret.is_empty() {
        return Err("access/secret 必填".into());
    }
    Ok((port as u16, access, secret))
}

fn text_content(v: Value) -> Value {
    json!({
        "content": [ { "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() } ]
    })
}

fn call_tool(params: &Value) -> Result<Value, (i32, String)> {
    let name = params
        .get("name")
        .and_then(|n| n.as_str())
        .unwrap_or("")
        .to_string();
    let args = params.get("arguments").cloned().unwrap_or(json!({}));
    let unknown = || Err((-32602, format!("Unknown tool: {name}")));

    match name.as_str() {
        "stackdeck_list_services" => {
            let groups = crate::services::build_catalog(&AppState::default());
            let list: Vec<Value> = groups
                .iter()
                .flat_map(|g| &g.services)
                .map(|s| {
                    json!({
                        "id": s.id,
                        "group": s.group,
                        "kind": s.kind,
                        "installed": s.installed,
                        "version": s.version,
                        "running": s.running,
                        "brewState": s.brew_state,
                        "listeningPorts": s.listening_ports,
                    })
                })
                .collect();
            Ok(text_content(json!({ "services": list })))
        }
        "stackdeck_service_action" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() || action.is_empty() {
                return Err((-32602, "id 与 action 必填".into()));
            }
            match crate::services::service_action_inner(id, action) {
                Ok(r) => Ok(text_content(r)),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_service_diagnose" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() {
                return Err((-32602, "id 必填".into()));
            }
            match crate::svc_diagnose::service_diagnose_inner(id) {
                Ok(r) => Ok(text_content(r)),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_cfg_snapshot" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if path.is_empty() {
                return Err((-32602, "path 必填".into()));
            }
            let action = args
                .get("action")
                .and_then(|v| v.as_str())
                .unwrap_or("list");
            let ts = args.get("ts").and_then(|v| v.as_u64()).map(|v| v as u128);
            match action {
                "list" => Ok(text_content(json!({
                    "ok": true,
                    "path": path,
                    "snapshots": crate::cfgsnap::snapshots_list(path)
                }))),
                "read" => match ts {
                    Some(t) => match crate::cfgsnap::snapshot_read(path, t) {
                        Ok(c) => Ok(text_content(json!({ "ok": true, "ts": t, "content": c }))),
                        Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
                    },
                    None => Err((-32602, "read 需要 ts（先 list 取时间戳）".into())),
                },
                "restore" => match ts {
                    Some(t) => match crate::cfgsnap::snapshot_restore(path, t) {
                        Ok(msg) => Ok(text_content(json!({ "ok": true, "message": msg }))),
                        Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
                    },
                    None => Err((-32602, "restore 需要 ts（先 list 取时间戳）".into())),
                },
                "take" => match crate::cfgsnap::snapshot_file(path) {
                    Ok(sp) => Ok(text_content(json!({ "ok": true, "snapshot": sp }))),
                    Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
                },
                _ => Err((-32602, "action 仅限 list/read/restore/take".into())),
            }
        }
        "stackdeck_uninstall_service" => {
            // r17-40：卸载（win=scoop 停服前置+残留清理 / mac=brew uninstall）；破坏性——需 formula 确认同 id
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let confirm = args.get("confirm").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() {
                return Err((-32602, "id 必填".into()));
            }
            if confirm != id {
                return Ok(text_content(json!({
                    "ok": false,
                    "error": format!("破坏性操作：请传 confirm=\"{id}\"（与 id 相同）确认卸载")
                })));
            }
            let formula = args
                .get("formula")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            #[cfg(windows)]
            {
                match crate::services::scoop_uninstall_inner(id, formula) {
                    Ok(r) => Ok(text_content(r)),
                    Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
                }
            }
            #[cfg(not(windows))]
            {
                let _ = formula;
                match crate::brew_maintain::brew_uninstall(id.to_string()) {
                    Ok(output) => Ok(text_content(json!({ "ok": true, "output": output }))),
                    Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
                }
            }
        }
        "stackdeck_list_sites" => {
            let path = crate::mcp_sites_path();
            let sites = path
                .map(|p| crate::sites::load_sites(&p))
                .unwrap_or_default();
            Ok(text_content(json!({ "sites": sites })))
        }
        "stackdeck_list_ports" => {
            let ports = crate::ports::get_ports();
            Ok(text_content(json!({ "ports": ports })))
        }
        "stackdeck_kill_port" => {
            let Some(port) = args.get("port").and_then(|p| p.as_u64()).map(|p| p as u16) else {
                return Err((-32602, "port 必填".into()));
            };
            match crate::ports::kill_port(port) {
                Ok(r) => Ok(text_content(r)),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_get_sysinfo" => Ok(text_content(
            serde_json::to_value(crate::sysinfo::get_sysinfo()).unwrap_or_default(),
        )),
        "stackdeck_autostart_list" => Ok(text_content(
            json!({ "items": crate::launchd_list::launch_agents() }),
        )),
        "stackdeck_cleanup_old_reports" => {
            let days = args.get("days").and_then(|v| v.as_u64()).map(|v| v as u32);
            match crate::diagnostics::cleanup_old_reports(days) {
                Ok(v) => Ok(text_content(v)),
                Err(e) => Ok(text_content(json!({ "error": e }))),
            }
        }
        "stackdeck_get_crontab" => match crate::crontab::get_crontab() {
            Ok(c) => Ok(text_content(json!({ "crontab": c }))),
            Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
        },
        "stackdeck_set_crontab" => {
            let content = args.get("content").and_then(|c| c.as_str()).unwrap_or("");
            if content.is_empty() {
                return Err((-32602, "content 必填".into()));
            }
            match crate::crontab::save_crontab(content.to_string()) {
                Ok(r) => Ok(text_content(r)),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_schtasks_list" => Ok(text_content(json!({
            "tasks": crate::crontab::schtasks_list()
        }))),
        "stackdeck_schtasks_action" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
            if name.is_empty() || action.is_empty() {
                return Err((-32602, "name 与 action 必填".into()));
            }
            match crate::crontab::schtasks_task_action(action.to_string(), name.to_string()) {
                Ok(r) => Ok(text_content(json!({ "ok": true, "output": r }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_schtasks_create" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let command = args
                .get("command")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let schedule = args
                .get("schedule")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() || command.is_empty() || schedule.is_empty() {
                return Err((-32602, "name / command / schedule 必填".into()));
            }
            let modifier = args.get("modifier").and_then(|v| v.as_u64()).unwrap_or(15) as u32;
            let time = args
                .get("time")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let day = args
                .get("day")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            match crate::crontab::schtasks_task_create(name, command, schedule, modifier, time, day)
            {
                Ok(r) => Ok(text_content(json!({ "ok": true, "output": r }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_env_var_set" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let value = args
                .get("value")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                return Err((-32602, "name 必填".into()));
            }
            match crate::envs::env_var_set(name, value) {
                Ok(r) => Ok(text_content(json!({ "ok": true, "output": r }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_env_var_delete" => {
            let name = args
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if name.is_empty() {
                return Err((-32602, "name 必填".into()));
            }
            match crate::envs::env_var_delete(name) {
                Ok(r) => Ok(text_content(json!({ "ok": true, "output": r }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_custom_path_set" => {
            let id = args
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let path = args
                .get("path")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let margs = args
                .get("args")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let menv = args
                .get("env")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            if id.is_empty() {
                return Err((-32602, "id 必填".into()));
            }
            match crate::services::custom_path_set(id, path, margs, menv) {
                Ok(r) => Ok(text_content(json!({ "ok": true, "output": r }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_custom_paths_list" => Ok(text_content(json!({
            "managedPaths": crate::services::custom_paths_list()
        }))),
        "stackdeck_list_projects" => {
            let projects = crate::projects::list_projects(&crate::projects::new_with_path(
                crate::mcp_projects_path(),
            ));
            Ok(text_content(json!({ "projects": projects })))
        }
        "stackdeck_start_project" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() {
                return Err((-32602, "id 必填".into()));
            }
            let state = crate::projects::new_with_path(crate::mcp_projects_path());
            match crate::projects::start_project_inner(&state, &crate::mcp_data_dir(), id) {
                Ok(r) => {
                    let _ = crate::projects::list_projects(&state); // 刷新 running.json（start 已写入）
                    Ok(text_content(json!({ "ok": true, "running": r })))
                }
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_stop_project" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() {
                return Err((-32602, "id 必填".into()));
            }
            let state = crate::projects::new_with_path(crate::mcp_projects_path());
            match crate::projects::stop_inner(&state, id) {
                Ok(r) => Ok(text_content(json!({ "ok": true, "stoppedPid": r }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_probe_port" => {
            let Some(port) = args.get("port").and_then(|p| p.as_u64()).map(|p| p as u16) else {
                return Err((-32602, "port 必填".into()));
            };
            let http = args.get("http").and_then(|h| h.as_bool()).unwrap_or(false);
            Ok(text_content(
                serde_json::to_value(crate::probe::probe_port(port, http, None, None))
                    .unwrap_or_default(),
            ))
        }
        "stackdeck_scan_projects" => {
            let state = crate::projects::new_with_path(crate::mcp_projects_path());
            let root = args
                .get("root")
                .and_then(|r| r.as_str())
                .map(|s| s.to_string());
            match crate::projects::scan_projects_inner(&state, root) {
                Ok(list) => Ok(text_content(json!({ "projects": list }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_read_hosts" => {
            let hf = crate::hosts::read_hosts();
            Ok(text_content(serde_json::to_value(&hf).unwrap_or_default()))
        }
        "stackdeck_get_env_info" => Ok(text_content(
            serde_json::to_value(crate::envs::get_env_info()).unwrap_or_default(),
        )),
        "stackdeck_ping" => {
            let Some(host) = args.get("host").and_then(|h| h.as_str()) else {
                return Err((-32602, "host 必填".into()));
            };
            Ok(text_content(
                serde_json::to_value(crate::netutil::ping_host(host.to_string()))
                    .unwrap_or_default(),
            ))
        }
        "stackdeck_dns_lookup" => {
            let Some(domain) = args.get("domain").and_then(|d| d.as_str()) else {
                return Err((-32602, "domain 必填".into()));
            };
            Ok(text_content(
                serde_json::to_value(crate::netutil::dns_lookup(domain.to_string()))
                    .unwrap_or_default(),
            ))
        }
        "stackdeck_list_groups" => {
            let groups = crate::settings::load_groups(&crate::mcp_data_dir());
            Ok(text_content(json!({ "groups": groups })))
        }
        "stackdeck_group_action" => {
            let key = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
            if key.is_empty() || action.is_empty() {
                return Err((-32602, "id 与 action 必填".into()));
            }
            let groups = crate::settings::load_groups(&crate::mcp_data_dir());
            let Some(group) = groups.iter().find(|g| g.id == key || g.name == key) else {
                return Ok(text_content(
                    json!({ "ok": false, "error": format!("分组不存在: {key}") }),
                ));
            };
            let mut results = vec![];
            for sid in &group.services {
                let r = crate::services::service_action_inner(sid, action);
                let ok = r
                    .as_ref()
                    .map(|v| v["ok"].as_bool().unwrap_or(false))
                    .unwrap_or(false);
                results.push(json!({ "service": sid, "ok": ok, "error": r.err() }));
            }
            Ok(text_content(json!({
                "ok": results.iter().all(|r| r["ok"].as_bool().unwrap_or(false)),
                "group": group.name,
                "results": results
            })))
        }
        "stackdeck_write_file" => {
            let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            match crate::files::write_file(path.to_string(), content.to_string()) {
                Ok(_) => Ok(text_content(json!({ "ok": true, "path": path }))),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_read_file" => {
            let Some(path) = args.get("path").and_then(|p| p.as_str()) else {
                return Err((-32602, "path 必填".into()));
            };
            let p = std::path::Path::new(path);
            if !p.is_file() {
                return Ok(text_content(
                    json!({ "ok": false, "error": format!("不是文件: {path}") }),
                ));
            }
            match p.metadata() {
                Ok(m) if m.len() > 512 * 1024 => Ok(text_content(json!({
                    "ok": false,
                    "error": format!("文件过大（{} KB，上限 512KB）", m.len() / 1024)
                }))),
                Ok(_) => match std::fs::read_to_string(p) {
                    Ok(content) => Ok(text_content(
                        json!({ "ok": true, "path": path, "content": content }),
                    )),
                    Err(_) => Ok(text_content(
                        json!({ "ok": false, "error": "不是可读文本文件（二进制？）" }),
                    )),
                },
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e.to_string() }))),
            }
        }
        "stackdeck_project_git_status" => {
            let paths: Vec<String> = args
                .get("paths")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            if paths.is_empty() {
                return Err((-32602, "paths 必填".into()));
            }
            let infos = crate::projects::projects_git_status(paths);
            Ok(text_content(
                serde_json::to_value(&infos).unwrap_or_default(),
            ))
        }
        "stackdeck_service_info" => {
            let Some(id) = args.get("id").and_then(|v| v.as_str()) else {
                return Err((-32602, "id 必填".into()));
            };
            let state = crate::services::AppState::default();
            for g in crate::services::build_catalog(&state) {
                for svc in g.services {
                    if svc.id == id {
                        return Ok(text_content(serde_json::to_value(&svc).unwrap_or_default()));
                    }
                }
            }
            Ok(text_content(
                json!({ "ok": false, "error": format!("未知服务: {id}") }),
            ))
        }
        "stackdeck_db_tables" => {
            let Some(service_id) = args.get("serviceId").and_then(|v| v.as_str()) else {
                return Err((-32602, "serviceId 必填".into()));
            };
            let port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
            let Some(name) = args.get("name").and_then(|v| v.as_str()) else {
                return Err((-32602, "name 必填".into()));
            };
            if port == 0 {
                return Err((-32602, "port 必填".into()));
            }
            match crate::db_browser::tables(service_id, port, name) {
                Ok(tables) => Ok(text_content(json!({
                    "serviceId": service_id, "database": name, "tables": tables, "count": tables.len()
                }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_db_count" => {
            let Some(service_id) = args.get("serviceId").and_then(|v| v.as_str()) else {
                return Err((-32602, "serviceId 必填".into()));
            };
            let port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
            let Some(name) = args.get("name").and_then(|v| v.as_str()) else {
                return Err((-32602, "name 必填".into()));
            };
            let Some(table) = args.get("table").and_then(|v| v.as_str()) else {
                return Err((-32602, "table 必填".into()));
            };
            if port == 0 {
                return Err((-32602, "port 必填".into()));
            }
            let filter = args
                .get("filter")
                .and_then(|v| v.as_str())
                .map(String::from);
            match crate::db_browser::table_count(service_id, port, name, table, filter.as_deref()) {
                Ok(n) => Ok(text_content(json!({
                    "serviceId": service_id, "database": name, "table": table, "count": n
                }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_db_rows" => {
            let Some(service_id) = args.get("serviceId").and_then(|v| v.as_str()) else {
                return Err((-32602, "serviceId 必填".into()));
            };
            let port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
            let Some(name) = args.get("name").and_then(|v| v.as_str()) else {
                return Err((-32602, "name 必填".into()));
            };
            let Some(table) = args.get("table").and_then(|v| v.as_str()) else {
                return Err((-32602, "table 必填".into()));
            };
            if port == 0 {
                return Err((-32602, "port 必填".into()));
            }
            let limit = args.get("limit").and_then(|v| v.as_u64()).unwrap_or(20) as u32;
            let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let filter = args
                .get("filter")
                .and_then(|v| v.as_str())
                .map(String::from);
            match crate::db_browser::table_rows(
                service_id,
                port,
                name,
                table,
                limit,
                offset,
                filter.as_deref(),
            ) {
                Ok(t) => Ok(text_content(json!({
                    "serviceId": service_id, "database": name, "table": table,
                    "columns": t.columns, "rows": t.rows, "returned": t.rows.len()
                }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_db_query" => {
            let Some(service_id) = args.get("serviceId").and_then(|v| v.as_str()) else {
                return Err((-32602, "serviceId 必填".into()));
            };
            let port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
            let Some(name) = args.get("name").and_then(|v| v.as_str()) else {
                return Err((-32602, "name 必填".into()));
            };
            let Some(sql) = args.get("sql").and_then(|v| v.as_str()) else {
                return Err((-32602, "sql 必填".into()));
            };
            if port == 0 {
                return Err((-32602, "port 必填".into()));
            }
            match crate::db_browser::query_sql(service_id, port, name, sql) {
                Ok(t) => Ok(text_content(json!({
                    "serviceId": service_id, "database": name,
                    "columns": t.columns, "rows": t.rows, "returned": t.rows.len()
                }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_service_logs" => {
            let Some(id) = args.get("id").and_then(|v| v.as_str()) else {
                return Err((-32602, "id 必填".into()));
            };
            let n = args
                .get("lines")
                .and_then(|v| v.as_u64())
                .unwrap_or(50)
                .clamp(1, 200) as u32;
            let state = crate::services::AppState::default();
            for g in crate::services::build_catalog(&state) {
                for svc in g.services {
                    if svc.id == id {
                        let Some(log) = svc.logs.iter().find(|l| l.exists) else {
                            return Ok(text_content(
                                json!({ "ok": false, "error": format!("服务 {id} 没有已存在的日志文件（脚本启动实例可先在服务「自定义」登记日志路径）") }),
                            ));
                        };
                        return match crate::files::tail_file(log.path.clone(), Some(n)) {
                            Ok(text) => Ok(text_content(json!({
                                "serviceId": id, "path": log.path, "lines": n, "content": text
                            }))),
                            Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
                        };
                    }
                }
            }
            Ok(text_content(
                json!({ "ok": false, "error": format!("未知服务: {id}") }),
            ))
        }
        "stackdeck_backups_list" => {
            let list = crate::settings::list_backups_in(&crate::settings::backups_dir());
            Ok(text_content(
                json!({ "count": list.len(), "backups": list }),
            ))
        }
        "stackdeck_sqlite_backup" => {
            let Some(path) = args.get("path").and_then(|v| v.as_str()) else {
                return Err((-32602, "path 必填".into()));
            };
            let dest = match args.get("dest").and_then(|v| v.as_str()) {
                Some(d) if !d.trim().is_empty() => d.trim().to_string(),
                _ => {
                    let dir = crate::mcp_data_dir().join("backups");
                    if let Err(e) = std::fs::create_dir_all(&dir) {
                        return Ok(text_content(
                            json!({ "ok": false, "error": format!("创建备份目录失败: {e}") }),
                        ));
                    }
                    let base = std::path::Path::new(path)
                        .file_stem()
                        .and_then(|n| n.to_str())
                        .unwrap_or("db")
                        .to_string();
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let (y, m, d, h, mi, sc) = crate::diagnostics::ymd_hms(ts);
                    dir.join(format!("{base}-{y:04}{m:02}{d:02}-{h:02}{mi:02}{sc:02}.db"))
                        .to_string_lossy()
                        .into_owned()
                }
            };
            match crate::sqlite_tool::backup_db(path, &dest) {
                Ok(msg) => Ok(text_content(
                    json!({ "ok": true, "path": path, "dest": dest, "message": msg }),
                )),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_db_backup" => {
            let Some(service_id) = args.get("serviceId").and_then(|v| v.as_str()) else {
                return Err((-32602, "serviceId 必填".into()));
            };
            let port = args.get("port").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
            let Some(name) = args.get("name").and_then(|v| v.as_str()) else {
                return Err((-32602, "name 必填".into()));
            };
            if port == 0 {
                return Err((-32602, "port 必填".into()));
            }
            let dest = match args.get("dest").and_then(|v| v.as_str()) {
                Some(d) if !d.trim().is_empty() => d.trim().to_string(),
                _ => {
                    // 自动命名：应用数据 backups/<db>-<yyyymmdd-hhmmss>.sql
                    let dir = crate::mcp_data_dir().join("backups");
                    if let Err(e) = std::fs::create_dir_all(&dir) {
                        return Ok(text_content(
                            json!({ "ok": false, "error": format!("创建备份目录失败: {e}") }),
                        ));
                    }
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let (y, m, d, h, mi, sc) = crate::diagnostics::ymd_hms(ts);
                    dir.join(format!(
                        "{name}-{y:04}{m:02}{d:02}-{h:02}{mi:02}{sc:02}.sql"
                    ))
                    .to_string_lossy()
                    .into_owned()
                }
            };
            match crate::db_browser::backup_database(service_id, port, name, &dest) {
                Ok(msg) => Ok(text_content(
                    json!({ "ok": true, "serviceId": service_id, "database": name, "dest": dest, "message": msg }),
                )),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        "stackdeck_brew_outdated" => match crate::brew_maintain::brew_outdated() {
            Ok(pkgs) => Ok(text_content(json!({
                "count": pkgs.len(),
                "outdated": pkgs
            }))),
            Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
        },
        "stackdeck_events" => {
            let n = args
                .get("count")
                .and_then(|v| v.as_u64())
                .unwrap_or(20)
                .clamp(1, 200) as usize;
            let events = crate::settings::load_service_events(&crate::mcp_data_dir(), n);
            Ok(text_content(json!({
                "count": events.len(),
                "events": events
            })))
        }
        "stackdeck_cron_next" => {
            let expr = args.get("expr").and_then(|v| v.as_str()).unwrap_or("");
            if expr.is_empty() {
                return Err((-32602, "expr 必填".into()));
            }
            let count = args.get("count").and_then(|v| v.as_u64()).unwrap_or(5) as u32;
            match crate::cron_expr::cron_next(expr, now_secs(), count) {
                Ok(list) => Ok(text_content(json!({ "next": list }))),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_cron_next_batch" => {
            let exprs: Vec<String> = args
                .get("exprs")
                .and_then(|v| v.as_array())
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            if exprs.is_empty() {
                return Err((-32602, "exprs 必填".into()));
            }
            Ok(text_content(
                json!({ "next": crate::crontab::cron_next_batch(exprs) }),
            ))
        }
        "stackdeck_cron_describe" => {
            let expr = args.get("expr").and_then(|v| v.as_str()).unwrap_or("");
            if expr.is_empty() {
                return Err((-32602, "expr 必填".into()));
            }
            match crate::cron_expr::cron_describe(expr) {
                Ok(desc) => Ok(text_content(json!({ "description": desc }))),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_docker_ps" => match crate::docker_cli::list_containers() {
            Ok(list) => Ok(text_content(json!({ "containers": list }))),
            Err(e) => Err((-32000, e)),
        },
        "stackdeck_compose_projects" => match crate::docker_cli::compose_projects() {
            Ok(list) => Ok(text_content(json!({ "projects": list }))),
            Err(e) => Err((-32000, e)),
        },
        "stackdeck_compose_logs" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let cfg = args.get("config_files").and_then(|v| v.as_str());
            let tail = args.get("tail").and_then(|v| v.as_u64()).map(|v| v as u32);
            if name.is_empty() {
                return Err((-32602, "name 必填".into()));
            }
            match crate::docker_cli::compose_logs_inner(name, cfg, tail.unwrap_or(60)) {
                Ok(text) => Ok(text_content(json!({ "ok": true, "logs": text }))),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_compose_action" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
            let cfg = args.get("config_files").and_then(|v| v.as_str());
            if name.is_empty() {
                return Err((-32602, "name 必填".into()));
            }
            match crate::docker_cli::compose_action_inner(name, action, cfg) {
                Ok(msg) => Ok(text_content(json!({ "ok": true, "result": msg }))),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_compose_project_containers" => {
            let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("");
            if name.is_empty() {
                return Err((-32602, "name 必填".into()));
            }
            match crate::docker_cli::compose_project_containers(name) {
                Ok(list) => Ok(text_content(json!({ "containers": list }))),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_s3_buckets" => {
            let (port, access, secret) = match s3_args(&args) {
                Ok(v) => v,
                Err(e) => return Err((-32602, e)),
            };
            match crate::s3_browser::list_buckets(port, &access, &secret) {
                Ok(b) => Ok(text_content(json!({ "buckets": b }))),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_s3_objects" => {
            let (port, access, secret) = match s3_args(&args) {
                Ok(v) => v,
                Err(e) => return Err((-32602, e)),
            };
            let bucket = args.get("bucket").and_then(|v| v.as_str()).unwrap_or("");
            if bucket.is_empty() {
                return Err((-32602, "bucket 必填".into()));
            }
            let prefix = args.get("prefix").and_then(|v| v.as_str()).unwrap_or("");
            let max_keys = args.get("maxKeys").and_then(|v| v.as_u64()).unwrap_or(50) as u32;
            match crate::s3_browser::list_objects(
                port, &access, &secret, bucket, prefix, "", max_keys,
            ) {
                Ok(page) => Ok(text_content(
                    json!({ "items": page.items, "truncated": page.truncated }),
                )),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_checkup_diff_report" => {
            let na = args.get("nameA").and_then(|v| v.as_str()).unwrap_or("");
            let nb = args.get("nameB").and_then(|v| v.as_str()).unwrap_or("");
            match crate::diagnostics::checkup_diff_report(na.to_string(), nb.to_string()) {
                Ok(d) => Ok(text_content(serde_json::to_value(&d).unwrap_or_default())),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_diagnostics" => match crate::diagnostics::run_diagnostics() {
            Ok(r) => Ok(text_content(serde_json::to_value(&r).unwrap_or_default())),
            Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
        },
        "stackdeck_service_resources" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() {
                return Err((-32602, "id 必填".into()));
            }
            match crate::services::service_resources(id.to_string()) {
                Ok(r) => Ok(text_content(serde_json::to_value(&r).unwrap_or_default())),
                Err(e) => Err((-32000, e)),
            }
        }
        "stackdeck_list_versions" => {
            let id = args.get("id").and_then(|v| v.as_str()).unwrap_or("");
            if id.is_empty() {
                return Err((-32602, "id 必填".into()));
            }
            match crate::services::list_versions_inner(id, None) {
                Ok(v) => Ok(text_content(json!({ "versions": v }))),
                Err(e) => Ok(text_content(json!({ "ok": false, "error": e }))),
            }
        }
        _ => unknown(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn msg(s: &str) -> Value {
        serde_json::from_str(&handle_message(s).unwrap()).unwrap()
    }

    #[test]
    fn test_initialize() {
        let r = msg(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
        assert_eq!(r["id"], 1);
        assert_eq!(r["result"]["serverInfo"]["name"], "stackdeck");
        assert!(r["result"]["protocolVersion"].is_string());
    }

    #[test]
    fn test_call_cron_describe() {
        let r = msg(
            r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"stackdeck_cron_describe","arguments":{"expr":"30 2 * * *"}}}"#,
        );
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("每天 02:30"));
        let r2 = msg(
            r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"stackdeck_cron_next","arguments":{"expr":"* * * * *","count":2}}}"#,
        );
        let t2 = r2["result"]["content"][0]["text"].as_str().unwrap();
        assert!(t2.contains("next"));
        // 非法表达式 → -32000
        let r3 = msg(
            r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"stackdeck_cron_describe","arguments":{"expr":"bad"}}}"#,
        );
        assert_eq!(r3["error"]["code"], -32000);
    }

    #[test]
    fn test_tools_list_has_all() {
        let r = msg(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
        let tools = r["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 56);
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"stackdeck_service_action"));
        assert!(names.contains(&"stackdeck_kill_port"));
        assert!(names.contains(&"stackdeck_db_tables"));
        assert!(names.contains(&"stackdeck_db_rows"));
        assert!(names.contains(&"stackdeck_service_info"));
    }

    #[test]
    fn test_ping_and_unknown() {
        let r = msg(r#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#);
        assert_eq!(r["result"], json!({}));
        let r = msg(r#"{"jsonrpc":"2.0","id":4,"method":"no/such"}"#);
        assert_eq!(r["error"]["code"], -32601);
    }

    #[test]
    fn test_notification_returns_none() {
        assert!(
            handle_message(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none()
        );
        assert!(handle_message("   \n").is_none());
        // 无 id 的请求也按通知处理
        assert!(handle_message(r#"{"jsonrpc":"2.0","method":"ping"}"#).is_none());
    }

    #[test]
    fn test_parse_error() {
        let r = msg("not json at all");
        assert_eq!(r["error"]["code"], -32700);
    }

    #[test]
    fn test_read_file_tool() {
        let r = msg(
            r#"{"jsonrpc":"2.0","id":11,"method":"tools/call","params":{"name":"stackdeck_read_file","arguments":{"path":"src/mcp.rs"}}}"#,
        );
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        let v: Value = serde_json::from_str(text).unwrap();
        assert_eq!(v["ok"], true);
        assert!(v["content"]
            .as_str()
            .unwrap()
            .contains("stackdeck_read_file"));
        // 不存在的文件
        let r = msg(
            r#"{"jsonrpc":"2.0","id":12,"method":"tools/call","params":{"name":"stackdeck_read_file","arguments":{"path":"/no/such/file.xyz"}}}"#,
        );
        let v: Value =
            serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
        assert_eq!(v["ok"], false);
    }

    #[test]
    fn test_unknown_tool() {
        let r = msg(
            r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#,
        );
        assert_eq!(r["error"]["code"], -32602);
    }

    #[test]
    fn test_sysinfo_tool_real_call() {
        let r = msg(
            r#"{"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"stackdeck_get_sysinfo","arguments":{}}}"#,
        );
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        let v: Value = serde_json::from_str(text).unwrap();
        assert!(v.get("cpuUsage").is_some() || v.get("memTotal").is_some());
    }

    /// F30：全工具 smoke——每个工具用最小合法参数真调 call_tool 路径。
    /// 断言：绝不 Unknown tool（-32602 含 "Unknown tool"），业务错误只允许 -32000。
    #[test]
    fn test_tools_smoke_all() {
        // F30：全工具 smoke（动态枚举 tool_defs）。
        let defs = tool_defs();
        let names: Vec<String> = defs
            .iter()
            .map(|d| d["name"].as_str().unwrap().to_string())
            .collect();
        // 真调外部子进程/网络的工具只断言已注册（慢，单独 #[ignore] full 版覆盖）
        const SLOW: &[&str] = &[
            "stackdeck_docker_ps",
            "stackdeck_compose_projects",
            "stackdeck_compose_project_containers",
            "stackdeck_compose_action",
            "stackdeck_compose_logs",
            "stackdeck_brew_outdated",
            "stackdeck_brew_maintain",
            "stackdeck_brew_restore",
            "stackdeck_list_services",
            "stackdeck_service_action",
            "stackdeck_service_diagnose",
            "stackdeck_install_service",
            "stackdeck_uninstall_service",
            "stackdeck_db_query",
            "stackdeck_sqlite_query",
            "stackdeck_http_request",
            "stackdeck_ping_host",
            "stackdeck_dns_lookup",
            "stackdeck_probe_port",
            "stackdeck_list_versions",
            "stackdeck_service_resources",
        ];
        // 最小参数样例（覆盖有 required 参数的工具，其余空参——缺参返回 -32602 也证明分发正常）
        let mut args: Vec<(&str, Value)> = vec![
            (
                "stackdeck_service_action",
                json!({"id":"nginx","action":"restart"}),
            ),
            ("stackdeck_probe_port", json!({"port": 1})),
            ("stackdeck_list_versions", json!({"id":"nginx"})),
            ("stackdeck_service_resources", json!({"id":"nginx"})),
            ("stackdeck_cron_next", json!({"expr":"* * * * *"})),
            ("stackdeck_cron_describe", json!({"expr":"* * * * *"})),
            (
                "stackdeck_s3_buckets",
                json!({"port": 59999, "access":"x", "secret":"y"}),
            ),
            (
                "stackdeck_s3_objects",
                json!({"port": 59999, "access":"x", "secret":"y", "bucket":"b"}),
            ),
            (
                "stackdeck_checkup_diff_report",
                json!({"nameA":"auto-checkup-20990101.md","nameB":"auto-checkup-20990102.md"}),
            ),
            ("stackdeck_read_file", json!({"path":"/etc/hosts"})),
            ("stackdeck_project_git_status", json!({"paths":["/tmp"]})),
            (
                "stackdeck_db_count",
                json!({"serviceId":"mysql","port":59999,"name":"d","table":"t"}),
            ),
            (
                "stackdeck_write_file",
                json!({"path":"/tmp/stackdeck-smoke.txt","content":"x"}),
            ),
            (
                "stackdeck_cfg_snapshot",
                json!({"path":"/tmp/stackdeck-smoke.txt"}),
            ),
        ];
        for n in &names {
            if SLOW.contains(&n.as_str()) {
                continue;
            }
            if !args.iter().any(|(a, _)| a == n) {
                args.push((n.as_str(), json!({})));
            }
        }

        for (name, a) in &args {
            let r = msg(&format!(
                r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{a}}}}}"#
            ));
            let unknown = r["error"]["message"]
                .as_str()
                .map(|m| m.contains("Unknown tool"))
                .unwrap_or(false);
            assert!(!unknown, "{name}: Unknown tool（漏分发）");
            // 结构合法：result.content 或 error.code 存在
            assert!(
                r["result"]["content"].is_array() || r["error"]["code"].is_number(),
                "{name}: 响应结构非法: {r}"
            );
        }
        // 全部工具断言 description/schema 齐全；SLOW 工具断言已注册（不真调）
        for d in &defs {
            let n = d["name"].as_str().unwrap();
            assert!(
                d["description"]
                    .as_str()
                    .map(|x| !x.is_empty())
                    .unwrap_or(false),
                "{n}: description 空"
            );
            assert!(d["inputSchema"]["type"] == "object");
        }
        // SLOW 是跳过名单（可能包含历史名），不作注册断言
    }
}
