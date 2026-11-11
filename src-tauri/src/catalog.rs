//! 服务目录：StackDeck 所管理的全部服务 / 运行时的静态定义。
//! 新增服务只需在这里加一条 ServiceDef，前后端无需其他改动。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Group {
    Web,
    Database,
    Cache,
    Message,
    Runtime,
    /// B4：用户自定义服务组
    Custom,
}

impl Group {
    pub fn key(&self) -> &'static str {
        match self {
            Group::Web => "web",
            Group::Database => "database",
            Group::Cache => "cache",
            Group::Message => "message",
            Group::Runtime => "runtime",
            Group::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// 可 start/stop 的常驻服务
    Service,
    /// 仅展示版本信息的运行时（node/go/java...）
    Runtime,
}

/// WIN-W2b：Windows SCM 服务名映射（id → SCM 服务名；未列出则 ScmBackend 回退 brew 名）。
/// 初版为发行版默认安装名（MySQL MSI=MySQL80 等），由 Windows 实测报告回填修正。
/// r17-36 W2b4 转正：services::service_action_inner / build_catalog / win_group_script 运行时调用
#[cfg_attr(not(windows), allow(dead_code))] // mac 构建无调用点（调用全在 cfg(windows) 块）
pub fn win_scm_name(id: &str) -> Option<&'static str> {
    match id {
        "mysql" => Some("MySQL80"),
        "mariadb" => Some("MariaDB"),
        "postgresql" => Some("postgresql-x64-16"),
        "redis" => Some("Memurai"),
        _ => None,
    }
}

/// WIN-W2b3：scoop shim 可执行文件探测（SCOOP 环境变量 → 注册表用户 SCOOP → HOME → USERPROFILE 回退）
/// r17-36 加注册表直读：代装完（变量写注册表）本进程 env 未刷新时探测不假阴（与 services::scoop_root_dir 同链）
/// r17-36 W2b4 转正：win_presence_with 运行时接线（services::service_action_inner 调用）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn scoop_shim_path(name: &str) -> Option<std::path::PathBuf> {
    let base = std::env::var("SCOOP")
        .ok()
        .map(std::path::PathBuf::from)
        .or_else(|| {
            // 注册表兜底（r17-36）；双平台闭包体形状一致（mac 恒 None），避免 clippy trivial-or_else
            let reg: Option<String> = {
                #[cfg(windows)]
                {
                    crate::util::registry_user_env("SCOOP")
                }
                #[cfg(not(windows))]
                {
                    None
                }
            };
            reg.map(std::path::PathBuf::from)
        })
        .or_else(|| {
            std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .ok()
                .map(|h| std::path::PathBuf::from(h).join("scoop"))
        })
        .map(|r| r.join("shims"))?;
    let p = base.join(format!("{name}.exe"));
    if p.is_file() {
        Some(p)
    } else {
        None
    }
}

/// WIN-W2b3：Windows 服务存在形态（SCM 服务 / scoop shim / 未安装）
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, PartialEq)]
pub enum WinPresence {
    /// SCM 服务名（sc query 可控）
    Scm(String),
    /// scoop shim 可执行文件路径（进程级管理：spawn/taskkill）
    ScoopShim(std::path::PathBuf),
    /// 两者皆无
    None,
}

/// WIN-W2b3：结构化判定（SCM 名映射优先，未命中且 shim 存在则 scoop 形态）
/// SCM 查询本身需 Windows 运行时——查询结果由调用方传入（本函数保持纯函数可测）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn win_presence_with(scm_query_found: bool, def: &ServiceDef) -> WinPresence {
    if scm_query_found {
        let name = win_scm_name(def.id)
            .or_else(|| def.brew.first().copied())
            .unwrap_or(def.id);
        return WinPresence::Scm(name.to_string());
    }
    match def.brew.first() {
        Some(b) => scoop_shim_path(b)
            .map(WinPresence::ScoopShim)
            .unwrap_or(WinPresence::None),
        None => WinPresence::None,
    }
}

/// WIN-W2b4（r17-36）：scoop 形态服务的进程级启动参数表
/// 返回 (exe 相对 apps/<id>/current 的路径, 参数模板)；模板中 {dir} = current 目录绝对路径，
/// {data} = StackDeck 托管数据目录（services::<id>，services 层替换）。
/// exe 缺省取同名（<id>.exe）由 services 层兜底；无表项的服务（mysql 等需 datadir 初始化）
/// 不进一键启动，回落 SCM/登记卡路径。
/// 实测数据：nginx（-p 前缀指向 persist 后的 conf/logs）、caddy（--config 显式指定）；
/// redis（FB：空参数时数据文件落进程 cwd——曾把 dump.rdb 写进应用安装目录，改 --dir 显式指托管目录）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn win_scoop_launch(id: &str) -> Option<(&'static str, &'static str)> {
    match id {
        "nginx" => Some(("nginx.exe", "-p \"{dir}\"")),
        "caddy" => Some(("caddy.exe", "run --config \"{dir}\\Caddyfile\"")),
        "redis" => Some(("redis-server.exe", "--dir \"{data}\"")),
        // r17-37：minio manifest 无 persist——数据落 {dir}\\data（scoop 更新切 current 前需备份，开发场景够用）
        "minio" => Some((
            "minio.exe",
            "server \"{dir}\\data\" --console-address \":9001\"",
        )),
        _ => None,
    }
}

/// FB：非 scoop/SCM 形态（PATH/winget/choco 等便携安装）的启动参数表。
/// exe 由 find_binary 定位；{data} = StackDeck 托管数据目录（启动时创建）。
/// 仅收录参数可默认推导的服务；无表项回落原 SCM 后端（报未注册引导登记）。
#[cfg_attr(not(windows), allow(dead_code))]
pub fn win_portable_launch(id: &str) -> Option<&'static str> {
    match id {
        "redis" => Some("--dir \"{data}\""),
        "minio" => Some("server \"{data}\" --console-address \":9001\""),
        _ => None,
    }
}

/// FB：共享/泛化进程名——不能作为「已安装/运行中」的独立证据（任意同名进程都会误判，
/// 实测：任意 java.exe 存活 → kafka/ES 显示运行中）。仍可用于端口归属校验
/// （声明端口 + 声明进程名双条件足够特异：java 监听 9092 即 kafka）。
/// （调用点全在 cfg(windows) 块，mac 构建标 dead_code）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn is_shared_process(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().trim_end_matches(".exe"),
        "java" | "javaw" | "python" | "python3" | "node" | "dotnet"
    )
}

/// r17-43：scoop 托管启动需注入的环境变量（minio RELEASE 版要求 root 凭据；
/// minioadmin/minioadmin 为 MinIO 官方默认值，与详情页展示的默认凭据一致）
#[cfg_attr(not(windows), allow(dead_code))]
pub fn win_scoop_env(id: &str) -> &'static [(&'static str, &'static str)] {
    match id {
        "minio" => &[
            ("MINIO_ROOT_USER", "minioadmin"),
            ("MINIO_ROOT_PASSWORD", "minioadmin"),
        ],
        _ => &[],
    }
}

pub struct ServiceDef {
    /// 唯一 id，如 "redis"
    pub id: &'static str,
    pub group: Group,
    pub kind: Kind,
    /// Homebrew formula 候选（brew services / brew install 使用，第一个为安装首选）
    pub brew: &'static [&'static str],
    /// 用来探测版本的二进制名
    pub binaries: &'static [&'static str],
    /// 进程名（pgrep -x 兜底判断运行状态）
    pub processes: &'static [&'static str],
    /// 默认监听端口
    pub ports: &'static [u16],
    /// 配置文件路径，支持 `~` 与 glob（`*`）
    pub configs: &'static [&'static str],
    /// 日志路径，支持 `~` 与 glob
    pub logs: &'static [&'static str],
    /// 取版本号的参数；为空则回退到 brew 版本
    pub version_args: &'static [&'static str],
}

#[allow(clippy::too_many_arguments)] // 数据表定义，字段平铺比 builder 更直观
const fn def(
    id: &'static str,
    group: Group,
    kind: Kind,
    brew: &'static [&'static str],
    binaries: &'static [&'static str],
    processes: &'static [&'static str],
    ports: &'static [u16],
    configs: &'static [&'static str],
    logs: &'static [&'static str],
    version_args: &'static [&'static str],
) -> ServiceDef {
    ServiceDef {
        id,
        group,
        kind,
        brew,
        binaries,
        processes,
        ports,
        configs,
        logs,
        version_args,
    }
}

pub const SERVICES: &[ServiceDef] = &[
    def(
        "nginx",
        Group::Web,
        Kind::Service,
        &["nginx"],
        &["nginx"],
        &["nginx"],
        &[80, 443, 8080],
        &[
            "/opt/homebrew/etc/nginx/nginx.conf",
            "/opt/homebrew/etc/nginx/servers/",
            // W2b per-OS：Windows 候选（scoop current 布局，~ 经 expand_home 展开；mac 上不存在自动过滤）
            "~/scoop/apps/nginx/current/conf/nginx.conf",
        ],
        &[
            "/opt/homebrew/var/log/nginx/error.log",
            "/opt/homebrew/var/log/nginx/access.log",
        ],
        &["-v"],
    ),
    def(
        "httpd",
        Group::Web,
        Kind::Service,
        &["httpd"],
        &["apachectl", "httpd"],
        &["httpd"],
        &[80, 443, 8080],
        &[
            "/opt/homebrew/etc/httpd/httpd.conf",
            "/opt/homebrew/etc/httpd/extra/",
        ],
        &["/opt/homebrew/var/log/httpd/error_log"],
        &["-v"],
    ),
    def(
        "caddy",
        Group::Web,
        Kind::Service,
        &["caddy"],
        &["caddy"],
        &["caddy"],
        &[80, 443, 2019],
        &[
            "/opt/homebrew/etc/Caddyfile",
            "~/scoop/apps/caddy/current/Caddyfile",
        ],
        &[],
        &["version"],
    ),
    def(
        "mysql",
        Group::Database,
        Kind::Service,
        &["mysql", "mysql@9.2", "mysql@9.0", "mysql@8.4", "mysql@8.0"],
        &["mysql"],
        &["mysqld"],
        &[3306, 33060],
        &[
            "/opt/homebrew/etc/my.cnf",
            "/opt/homebrew/var/mysql/",
            // W2b per-OS：Windows 候选（scoop current / MSI ProgramData）
            "~/scoop/apps/mysql/current/my.ini",
            "C:/ProgramData/MySQL/MySQL Server 8.0/my.ini",
        ],
        &["/opt/homebrew/var/mysql/*.err"],
        &["--version"],
    ),
    def(
        "mariadb",
        Group::Database,
        Kind::Service,
        &["mariadb", "mariadb@11.4", "mariadb@10.11"],
        &["mariadb", "mysql"],
        &["mariadbd", "mysqld"],
        &[3306],
        &[
            "/opt/homebrew/etc/my.cnf",
            "/opt/homebrew/etc/mariadb/",
            "/opt/homebrew/var/mysql/",
            // W2b per-OS：Windows 候选（scoop current / MSI 布局）
            "~/scoop/apps/mariadb/current/data/my.ini",
            "C:/Program Files/MariaDB 11.4/data/my.ini",
        ],
        &[
            "/opt/homebrew/var/mysql/*.err",
            "/opt/homebrew/var/log/mariadb/",
        ],
        &["--version"],
    ),
    def(
        "postgresql",
        Group::Database,
        Kind::Service,
        &[
            "postgresql@18",
            "postgresql@17",
            "postgresql@16",
            "postgresql",
        ],
        &["psql"],
        &["postgres"],
        &[5432],
        &[
            "/opt/homebrew/var/postgresql@*/postgresql.conf",
            "/opt/homebrew/var/postgresql@*/pg_hba.conf",
            // W2b per-OS：Windows 候选（scoop current data/ 布局）
            "~/scoop/apps/postgresql/current/data/postgresql.conf",
        ],
        &["/opt/homebrew/var/log/postgresql@*.log"],
        &["--version"],
    ),
    def(
        "mongodb",
        Group::Database,
        Kind::Service,
        &[
            "mongodb-community",
            "mongodb/brew/mongodb-community",
            "mongodb",
        ],
        &["mongod", "mongosh"],
        &["mongod"],
        &[27017],
        &[
            "/opt/homebrew/etc/mongod.conf",
            // W2b per-OS：Windows 候选（scoop current；mongod.cfg 为 Windows 发行版默认名）
            "~/scoop/apps/mongodb/current/mongod.cfg",
        ],
        &["/opt/homebrew/var/log/mongodb/"],
        &["--version"],
    ),
    def(
        "redis",
        Group::Cache,
        Kind::Service,
        &["redis", "valkey"],
        &["redis-server", "redis-cli"],
        &["redis-server"],
        &[6379],
        &[
            "/opt/homebrew/etc/redis.conf",
            "/opt/homebrew/etc/redis/redis.conf",
            // W2b per-OS：Windows 候选（scoop redis / Memurai 发行版默认）
            "~/scoop/apps/redis/current/redis.conf",
            "C:/ProgramData/Memurai/memurai.conf",
        ],
        &["/opt/homebrew/var/log/redis.log"],
        &["--version"],
    ),
    def(
        "memcached",
        Group::Cache,
        Kind::Service,
        &["memcached"],
        &["memcached"],
        &["memcached"],
        &[11211],
        &[],
        &[],
        &["-h"],
    ),
    def(
        "rabbitmq",
        Group::Message,
        Kind::Service,
        &["rabbitmq"],
        &["rabbitmqctl"],
        &["beam.smp"],
        &[5672, 15672],
        &[
            "/opt/homebrew/etc/rabbitmq/",
            // W2b per-OS：Windows 候选（RabbitMQ Windows 发行版默认 conf 落 %APPDATA%\RabbitMQ）
            "~/AppData/Roaming/RabbitMQ/",
        ],
        &["/opt/homebrew/var/log/rabbitmq/"],
        &[],
    ),
    def(
        "elasticsearch",
        Group::Database,
        Kind::Service,
        &["elasticsearch"],
        &["elasticsearch"],
        &["java"],
        &[9200, 9300],
        &["/opt/homebrew/etc/elasticsearch/elasticsearch.yml"],
        &["/opt/homebrew/var/log/elasticsearch/"],
        &[],
    ),
    def(
        "kafka",
        Group::Message,
        Kind::Service,
        &["kafka"],
        &["kafka-topics"],
        &["java"],
        &[9092],
        &[
            "/opt/homebrew/etc/kafka/server.properties",
            "/opt/homebrew/etc/kafka/kraft/",
        ],
        &["/opt/homebrew/var/log/kafka/"],
        &[],
    ),
    def(
        "minio",
        Group::Database,
        Kind::Service,
        &["minio"],
        &["minio"],
        &["minio"],
        &[9000, 9001],
        // 数据目录/证书目录来自 formula service 定义；plist 在首次 brew services start 时生成
        // FB：补 scoop 形态数据目录（win_scoop_launch 的 {dir}\data；自定义页数据目录回填源）
        &[
            "/opt/homebrew/var/minio",
            "/opt/homebrew/etc/minio/certs",
            "~/Library/LaunchAgents/sh.brew.minio.plist",
            "~/scoop/apps/minio/current/data",
        ],
        &["/opt/homebrew/var/log/minio.log"],
        &["--version"],
    ),
    def(
        "rustfs",
        Group::Database,
        Kind::Service,
        &["rustfs"],
        &["rustfs"],
        &["rustfs"],
        &[9000, 9001],
        // 数据目录由脚本/brew 自定；预设路径在首次启动时生成
        &["/opt/homebrew/var/rustfs"],
        &["/opt/homebrew/var/log/rustfs.log"],
        &["--version"],
    ),
    def(
        "consul",
        Group::Message,
        Kind::Service,
        &["consul"],
        &["consul"],
        &["consul"],
        &[8500],
        &[],
        &[],
        &["version"],
    ),
    def(
        "etcd",
        Group::Database,
        Kind::Service,
        &["etcd"],
        &["etcd"],
        &["etcd"],
        &[2379],
        &[],
        &[],
        &["--version"],
    ),
    def(
        "mailpit",
        Group::Message,
        Kind::Service,
        &["mailpit"],
        &["mailpit"],
        &["mailpit"],
        &[8025, 1025],
        &[],
        &[],
        &["--version"],
    ),
    def(
        "meilisearch",
        Group::Database,
        Kind::Service,
        &["meilisearch"],
        &["meilisearch"],
        &["meilisearch"],
        &[7700],
        &[],
        &[],
        &["--version"],
    ),
    def(
        "typesense",
        Group::Database,
        Kind::Service,
        &["typesense"],
        &["typesense-server"],
        &["typesense-server"],
        &[8108],
        &[],
        &[],
        &["--version"],
    ),
    def(
        "php",
        Group::Runtime,
        Kind::Service,
        &["php", "php@8.4", "php@8.3", "php@8.2"],
        &["php"],
        &["php-fpm"],
        &[9000],
        &[
            "/opt/homebrew/etc/php/*/php.ini",
            "/opt/homebrew/etc/php/*/php-fpm.d/www.conf",
            // W2b per-OS：Windows 候选（scoop current，php.ini 在包根）
            "~/scoop/apps/php/current/php.ini",
        ],
        &["/opt/homebrew/var/log/php-fpm.log"],
        &["-v"],
    ),
    def(
        "node",
        Group::Runtime,
        Kind::Runtime,
        &["node"],
        &["node"],
        &[],
        &[],
        // npm 配置：用户级 ~/.npmrc（nvm/官方安装均生效）+ brew 前缀级
        &["~/.npmrc", "/opt/homebrew/etc/npmrc"],
        &["~/.npm/_logs/"],
        &["-v"],
    ),
    def(
        "python",
        Group::Runtime,
        Kind::Runtime,
        &["python@3.14", "python@3.13", "python@3.12", "python"],
        &["python3"],
        &[],
        &[],
        &[],
        &[],
        &["--version"],
    ),
    def(
        "go",
        Group::Runtime,
        Kind::Runtime,
        &["go"],
        &["go"],
        &[],
        &[],
        &[],
        &[],
        &["version"],
    ),
    def(
        "java",
        Group::Runtime,
        Kind::Runtime,
        &["openjdk", "openjdk@21", "openjdk@17"],
        &["java"],
        &[],
        &[],
        &[],
        &[],
        &["-version"],
    ),
    def(
        "composer",
        Group::Runtime,
        Kind::Runtime,
        &["composer"],
        &["composer"],
        &[],
        &[],
        &[],
        &[],
        &["--version"],
    ),
];

// ---------------------------------------------------------------------------
// 自定义覆盖字段 schema：每服务可覆盖哪些字段（前端按此渲染，build_catalog 按类型合并）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OverrideKind {
    Port,
    ConfigPath,
    LogPath,
}

pub struct OverrideField {
    pub key: &'static str,
    pub kind: OverrideKind,
}

/// 兜底 schema：未登记的服务给 通用端口/配置/日志
const GENERIC_FIELDS: &[OverrideField] = &[
    OverrideField {
        key: "port",
        kind: OverrideKind::Port,
    },
    OverrideField {
        key: "confFile",
        kind: OverrideKind::ConfigPath,
    },
    OverrideField {
        key: "logFile",
        kind: OverrideKind::LogPath,
    },
];

/// 按服务的覆盖字段；未登记的服务回退 GENERIC
pub fn override_schema(id: &str) -> &'static [OverrideField] {
    match id {
        "minio" => &[
            OverrideField {
                key: "port",
                kind: OverrideKind::Port,
            },
            OverrideField {
                key: "consolePort",
                kind: OverrideKind::Port,
            },
            OverrideField {
                key: "dataDir",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "certsDir",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "logFile",
                kind: OverrideKind::LogPath,
            },
        ],
        "rustfs" => &[
            OverrideField {
                key: "port",
                kind: OverrideKind::Port,
            },
            OverrideField {
                key: "consolePort",
                kind: OverrideKind::Port,
            },
            OverrideField {
                key: "dataDir",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "certsDir",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "logFile",
                kind: OverrideKind::LogPath,
            },
        ],
        "redis" | "memcached" => &[
            OverrideField {
                key: "port",
                kind: OverrideKind::Port,
            },
            OverrideField {
                key: "confFile",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "logFile",
                kind: OverrideKind::LogPath,
            },
            OverrideField {
                key: "dataDir",
                kind: OverrideKind::ConfigPath,
            },
        ],
        "mysql" | "mariadb" => &[
            OverrideField {
                key: "port",
                kind: OverrideKind::Port,
            },
            OverrideField {
                key: "confFile",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "dataDir",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "logFile",
                kind: OverrideKind::LogPath,
            },
        ],
        "nginx" | "httpd" | "caddy" => &[
            OverrideField {
                key: "port",
                kind: OverrideKind::Port,
            },
            OverrideField {
                key: "confFile",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "logDir",
                kind: OverrideKind::LogPath,
            },
        ],
        "postgresql" => &[
            OverrideField {
                key: "port",
                kind: OverrideKind::Port,
            },
            OverrideField {
                key: "confFile",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "dataDir",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "logFile",
                kind: OverrideKind::LogPath,
            },
        ],
        "php" => &[
            OverrideField {
                key: "confFile",
                kind: OverrideKind::ConfigPath,
            },
            OverrideField {
                key: "logFile",
                kind: OverrideKind::LogPath,
            },
        ],
        _ => GENERIC_FIELDS,
    }
}

/// 服务自带的 Web 管理界面地址（无则不显示入口）
pub fn web_url(id: &str) -> Option<&'static str> {
    match id {
        "rabbitmq" => Some("http://127.0.0.1:15672"),
        "minio" => Some("http://127.0.0.1:9001"),
        "rustfs" => Some("http://127.0.0.1:9001"),
        "mailpit" => Some("http://127.0.0.1:8025"),
        "elasticsearch" => Some("http://127.0.0.1:9200"),
        "meilisearch" => Some("http://127.0.0.1:7700"),
        "typesense" => Some("http://127.0.0.1:8108"),
        "consul" => Some("http://127.0.0.1:8500"),
        _ => None,
    }
}

pub fn find(id: &str) -> Option<&'static ServiceDef> {
    SERVICES.iter().find(|s| s.id == id)
}

/// 从版本命令输出中提取版本号（兼容 stdout/stderr 两种输出、JSON 输出等）
pub fn extract_version(text: &str) -> Option<String> {
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(v) = first_version_run(line) {
            return Some(v);
        }
    }
    None
}

/// 在一行里找第一段连续的 [0-9.] 且含 '.' 的片段（如 "v24.22.0" → "24.22.0"）
fn first_version_run(line: &str) -> Option<String> {
    let bytes = line.as_bytes();
    let mut run: (usize, usize) = (0, 0); // start, end
    let mut best: Option<(usize, usize)> = None;
    for (i, &c) in bytes.iter().enumerate() {
        if c.is_ascii_digit() || c == b'.' {
            if run.1 == 0 {
                run.0 = i;
            }
            run.1 = i + 1;
        } else if run.1 > 0 {
            if best.is_none() {
                best = Some(run);
            }
            run = (0, 0);
        }
    }
    if best.is_none() && run.1 > 0 {
        best = Some(run);
    }
    let (s, e) = best?;
    let v = &line[s..e];
    // 必须含 '.'，且不以 '.' 开头/结尾，避免抓到 "Mem: 1.2" 之外的噪声片段
    if v.contains('.') && !v.starts_with('.') && !v.ends_with('.') && v.len() >= 3 {
        Some(v.to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod w2b3_tests {
    use super::*;

    #[test]
    fn test_scoop_shim_path_missing() {
        // mac 上无 ~/scoop/shims/nginx.exe → None（探测逻辑本身平台无关）
        assert_eq!(scoop_shim_path("definitely-not-a-real-shim-xyz"), None);
    }

    #[test]
    fn test_win_presence_none_when_nothing() {
        let d = def(
            "redis",
            Group::Database,
            Kind::Service,
            &["redis"],
            &["redis-server"],
            &["redis-server"],
            &[6379],
            &[],
            &[],
            &[],
        );
        // SCM 未找到 + shim 不存在 → None
        assert_eq!(win_presence_with(false, &d), WinPresence::None);
        // SCM 找到 → Scm（映射优先）
        assert_eq!(
            win_presence_with(true, &d),
            WinPresence::Scm("Memurai".to_string())
        );
    }

    /// W2b4（r17-36）：scoop 启动参数表——实测三项 + 未适配项 None
    #[test]
    fn test_win_scoop_launch_table() {
        let (exe, args) = win_scoop_launch("nginx").unwrap();
        assert_eq!(exe, "nginx.exe");
        assert_eq!(args, "-p \"{dir}\"");
        let (exe, args) = win_scoop_launch("caddy").unwrap();
        assert_eq!(exe, "caddy.exe");
        assert_eq!(args, "run --config \"{dir}\\Caddyfile\"");
        // FB：redis 数据文件显式落托管目录（原空参数致 dump.rdb 落进程 cwd=应用安装目录）
        let (exe, args) = win_scoop_launch("redis").unwrap();
        assert_eq!(exe, "redis-server.exe");
        assert_eq!(args, "--dir \"{data}\"");
        // r17-37：minio（manifest 无 persist，数据落 {dir}\data）
        let (exe, args) = win_scoop_launch("minio").unwrap();
        assert_eq!(exe, "minio.exe");
        assert!(args.contains("server \"{dir}\\data\"") && args.contains(":9001"));
        // 需 datadir 初始化的服务不进一键启动（回落 SCM/登记卡）
        assert_eq!(win_scoop_launch("mysql"), None);
        assert_eq!(win_scoop_launch("nonexistent"), None);
    }

    /// FB：便携启动表（非 scoop/SCM 安装形态）+ 共享进程名判定
    #[test]
    fn test_win_portable_launch_and_shared_process() {
        assert_eq!(win_portable_launch("redis"), Some("--dir \"{data}\""));
        let args = win_portable_launch("minio").unwrap();
        assert!(args.contains("server \"{data}\"") && args.contains(":9001"));
        assert_eq!(win_portable_launch("nginx"), None);
        assert_eq!(win_portable_launch("nonexistent"), None);

        // 共享进程名：不能作为安装/运行独立证据（任意 java.exe 曾误判 kafka 运行中）
        for generic in ["java", "JAVA.EXE", "javaw", "python", "node", "dotnet"] {
            assert!(is_shared_process(generic), "{generic} 应判为共享进程名");
        }
        for specific in ["redis-server", "mysqld", "nginx", "minio"] {
            assert!(!is_shared_process(specific));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_version() {
        assert_eq!(
            extract_version("nginx version: nginx/1.27.1"),
            Some("1.27.1".into())
        );
        assert_eq!(
            extract_version("Server version: Apache/2.4.62 (Unix)"),
            Some("2.4.62".into())
        );
        assert_eq!(extract_version("v24.22.0\n"), Some("24.22.0".into()));
        assert_eq!(
            extract_version("redis-server v=7.4.1"),
            Some("7.4.1".into())
        );
        assert_eq!(
            extract_version("{\"version\":\"7.0.14\",\"bits\":64}"),
            Some("7.0.14".into())
        );
        assert_eq!(
            extract_version("go version go1.23.2 darwin/arm64"),
            Some("1.23.2".into())
        );
        // 没有版本信息
        assert_eq!(extract_version("nothing here"), None);
    }

    #[test]
    fn test_find() {
        assert!(find("redis").is_some());
        assert!(find("nope").is_none());
    }
}
