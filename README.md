<div align="center">

# StackDeck

**本地开发环境管理台 —— 对标 [FlyEnv](https://github.com/xpf0000/FlyEnv) 的 macOS 原生实现**

Tauri 2 + Vue 3 · 一个轻量的本地技术栈与服务管理器

</div>

---

## 功能

### 服务管理（对标 FlyEnv 核心能力）
- **服务目录**：Nginx / Apache / Caddy / MySQL / MariaDB / PostgreSQL / MongoDB / Redis / Memcached / RabbitMQ / Elasticsearch / Kafka / MinIO / Consul / etcd / Mailpit / Meilisearch / Typesense / PHP，以及 Node / Python / Go / Java / Composer 运行时
- **三重状态检测**：`brew services` + 端口监听（lsof）+ 进程名（pgrep）+ 可执行路径归属校验（防同族服务误报，如 mysql/mariadb 共享 mysqld），未安装服务不会误显示为运行中
- **服务可见性 / 自定义排序 / 启动组**：勾选只显示常用服务（服务页/总览/托盘/⌘K 全部跟随）、右键上移下移自定义卡片顺序（**托盘菜单同序**）；**启动组**对齐 FlyEnv——总览页每组一张卡：组级开关、成员行逐个开关直接启停、随时添加成员、默认启动组标记、删除
- **多版本共存与切换**：版本列表展示家族内全部 formula（含本机已装版本），一键安装指定版本、`brew unlink/link` 切换默认 CLI 版本（PHP 8.2/8.3 并行等）
- **健康探活**：服务端口 TCP/HTTP 探测，显示延迟与 HTTP 状态码
- **一键启停/重启**：基于 `brew services`，无需手动命令行
- **一键安装**：未安装的服务可通过 Homebrew 安装，日志实时流式输出，完成后**自动启动**
- **版本探测**：自动读取二进制版本（PATH / `/opt/homebrew` 全覆盖，GUI 无 PATH 也能工作）
- **配置文件 & 日志**：每项服务列出其配置文件与日志路径，支持查看 / 编辑 / 在 Finder 中显示 / 日志尾部浏览
- **资源占用与 Web 管理页**：运行中服务显示 CPU/内存占用（ps 聚合）；带 Web UI 的服务（RabbitMQ/MinIO/Mailpit/ES 等）一键打开管理页
- **数据库一键管理**：MySQL/MariaDB/PostgreSQL 服务详情内直接列出/创建/删除数据库（库名白名单校验，无需命令行）
- **数据库表浏览（只读）**：点库浏览表 → 行数据分页预览 + 表结构 chips（类型/主键/非空）（MySQL/MariaDB TSV 转义还原、PostgreSQL --csv 解析，标识符白名单防注入），一键复制 CSV
- **数据库一键备份**：MySQL/MariaDB（mysqldump）/PostgreSQL（pg_dump）在库列表直接导出 .sql；SQLite 查看器 .backup 在线一致性快照；stdout 直写文件不占内存，成功后一键在 Finder 打开位置
- **只读 SQL 查询执行器**：MySQL/PostgreSQL 库与 SQLite 文件统一执行（SELECT/SHOW/DESCRIBE/EXPLAIN 白名单 + INTO OUTFILE 封禁，列序保持），MCP 第 25 工具 stackdeck_db_query 供 AI 直查
- **设置/站点导入导出**：JSON 备份一键导出/导入（重装/迁移搬家），导入前确认覆盖
- **备份文件管理**：MCP/手动备份统一落 backups/，设置页列表（大小/时间/Finder/删除），诊断自动提示体积过大
- **服务信息增强**：运行时长（⏱ 取最老进程）、已定义未生成路径"未创建"徽标、Quick Look 快速预览
- **内置 MCP Server 扩展至 23 工具**：+数据库表/行只读读取（AI 可直查本地库）
- **MySQL/MariaDB root 密码重置**：skip-grant-tables 安全流程（停服→免授权改密→恢复），SQL 注入转义防护，双重确认
- **脚本启动实例纳管**：minio 运行时探测真实数据/证书目录；每服务自定义覆盖（按服务定制化字段：端口/数据目录/证书目录/配置/日志），自定义端口参与探活并联动键值浏览/数据库管理，端口行 ★ 标记自定义项
- **服务自动恢复看护（opt-in）**：每 30 秒巡检，brew 标记运行中但进程意外死亡时连续两轮确认后自动重启（5 分钟冷却），事件时间线 + 系统通知
- **服务信息补全**：node（含 nvm 安装）显示 npm 配置与日志目录；minio 显示数据目录/证书/plist/日志——已定义但未生成的路径以"未创建"徽标展示
- **健康历史条带**：服务详情显示最近 40 轮探活着色采样（绿=存活），后端线程每 30s 采样落盘 health.json（窗口隐藏也不断档），跨重启连续
- **每日自动体检**：后台线程每天跑一次全量检查落盘 reports/auto-checkup-*.md（滚动保留 10 份），诊断页可查看/定位历史报告；健康分 < 90 或存在 error 时系统通知告警

### 本地站点管理（对标 FlyEnv 虚拟主机）
- 域名绑定本地目录，自动生成 **Nginx vhost** 到 brew 的 `servers/` 目录（自动 reload）
- **mkcert 一键 SSL**：安装本地 CA（管理员授权）、为域名签发证书、HTTPS 站点配置
- **SSL 证书到期提醒**：站点卡按证书到期日染色（已过期红 / 30 天内黄），hover 显示具体日期
- **Apache 虚拟主机**：与 Nginx 并列的服务器类型，VirtualHost 配置生成到 extra/stackdeck/，httpd -t 语法检查
- **反向代理站点**：站点模式切「反向代理」直连本机应用端口（Nginx proxy_pass / Caddy reverse_proxy / Apache ProxyPass），自带 websocket 升级头，vite/Node dev server 域名直连可用
- **Hosts 多方案**：当前 hosts 一键存为命名方案，随时切换应用（FlyEnv 同款）
- **hosts 托管块**：站点域名以托管块形式合并进 `/etc/hosts`，保留用户原有内容，可随时同步
- 站点启用/停用（写入/移除 conf）、一键在浏览器打开、Caddy 配置生成
- PHP 站点支持（FastCGI → php-fpm 9000）
- **重写规则模板**：WordPress / Laravel / ThinkPHP / 前端 SPA history 模式一键套用
- 站点卡片式管理：探活延迟徽章、hosts 注册状态、PHP 未运行警告一眼可见

### 项目一键启动（吸取 Laragon Quick App 思路）
- **自动扫描**：`~/Projects`（可自定义根目录，最多两层深）自动发现本地项目，识别 package.json（npm run dev/start）、Laravel artisan、docker-compose、Cargo.toml、go.mod、.git
- **一键启动/停止**：dev 命令以独立进程组运行（`process_group(0)`），停止时整组终止（TERM→KILL）杜绝孤儿进程，应用退出自动清理
- **运行日志**：stdout/stderr 落盘到应用数据目录，日志弹窗实时 tail
- 手动添加/编辑项目与启动命令

### 环境变量管理（安全设计）
- **只读浏览**登录 shell 全量环境变量（`env -0` 解析，NUL 分隔防多行值歧义），支持搜索
- **PATH 可视化**：逐条标注目录是否存在，快速发现失效 PATH
- **应用级覆盖变量**：配置的 KV 注入到 StackDeck 启动的所有 dev server 进程（如 HTTP_PROXY、NODE_OPTIONS），**绝不修改 shell profile**，保存即对下次启动生效

### 独特功能
- **⌘K 命令面板**：全局快速搜索——服务启停、页面跳转、站点打开、主题切换，键盘导航
- **服务健康探活**：TCP 连接测试 + HTTP 状态码探测与延迟测量，同时显示端口占用进程名（排查端口冲突零跳转）
- **诊断体检中心**：8 类检查器一键体检（brew 报错/PHP 依赖/hosts 异常/端口冲突/PATH 失效/磁盘不足等）+ 健康分 + 一键修复
- **端口关注列表 + 状态通知**：星标端口置顶，开始/停止监听时发系统通知（Web Notification，toast 兜底），离开端口页也生效
- **配置文件变更监听**：notify 看护各服务配置与 /etc/hosts——应用外的改动也入最近动态（可开关，看护清单可视化）；体检报告一键导出 Markdown
- **服务事件时间线**：每次启停落盘记录（时间/服务/动作/来源），总览页「最近动态」回溯；站点/Hosts/计划任务/项目等配置变更同样入线（来源标注）
- **DNS 通配符解析**：dnsmasq 管理 `*.test` 等通配域名（一键安装/保存重启/写 /etc/resolver），新站点无需再改 hosts
- **系统代理一键开关**：scutil 读取状态，networksetup 管理员授权切换，关闭时自动恢复快照
- **常用入口书签板**：总览页自定义 URL 快捷入口，一键打开常用本地服务页面
- **Redis 键值浏览器**：服务详情内直接 SCAN/查看/TTL/删除键（redis-cli 子进程，零依赖）
- **PHP 扩展管理**：服务详情内查看/启用/停用扩展（写入托管 ini，不碰用户 php.ini），重启提醒
- **内置 MCP Server**：`StackDeck.app/Contents/MacOS/stackdeck --mcp` 即是标准 MCP 服务端（手写 stdio JSON-RPC，零依赖），暴露 **31 个工具**（含单服务完整详情 stackdeck_service_info、环境体检 stackdeck_diagnostics、服务日志尾部 stackdeck_service_logs；服务列表/启停/版本家族、启动组批量启停、项目 dev server 启停/扫描、端口/探活、结束进程、站点、系统信息、crontab 读写、hosts 读取、shell 环境、Ping/DNS 网络诊断、文件与数据库只读查询）——把设置页的配置 JSON 复制进 ZCode / Claude Desktop，AI 即可直接管理本地服务
- **配置文件变更监听 + 体检报告导出**：外部改动入时间线（可开关/清单可视化）；体检报告一键导出 Markdown
- **静态目录分享**：零依赖 HTTP server 把本地目录分享到局域网（只读、Range 断点、二维码直达、一键启停）
- **工具箱搜索 + ⌘K 全工具直达 + URL 深链**：`#/tools?cat=file&sub=sqlite` 直达任意工具
- **浏览器开发模式**：前端自带 mock 数据层，`npm run dev` 即可在浏览器里调试全部 UI

### 工具
- **端口占用工具**：全量监听端口列表、单端口检查、结束占用进程
- **Hosts 编辑器**：表格 / 原始双模式编辑 `/etc/hosts`，条目启用/禁用、别名、备注，保存前**重复条目校验**；保存时经 macOS 管理员授权（osascript），自动备份到 `/etc/hosts.stackdeck.bak`，可一键恢复
- **计划任务**：直接编辑当前用户 crontab（无需管理员），常用表达式快捷插入 + **实时语义预览**（每条 cron 显示中文含义）
- **工具箱（35 个工具，分类侧栏导航 + 跨分类搜索，参考 KitBox 移植）**：
  - 编码转换：Base64 / Hex / URL / JSON 转义 / JSON 格式化压缩
  - 摘要与加密：MD5~SHA-512 哈希、HMAC、AES-256-GCM、AES-CBC/ECB（NIST 向量）、RSA 密钥/加解密/签名验签、密码生成、随机密钥
  - 生成器：UUID、雪花 ID（生成+解析）、假数据（7 类，校验位按规范计算）、二维码生成（保存 PNG）与**识别**（拖入图片解码）
  - 转换：时间戳、2~36 进制大整数、颜色 HEX↔RGB↔HSL、**JSON ⇄ YAML/TOML 互转**
  - 网络：Ping 延迟统计、DNS 查询、**HTTP 请求测试**（curl 子进程）、系统代理开关、DNS 通配符管理
  - 文件：正则测试、文件哈希、**批量校验清单**、文件 Base64（Data URI）、**SQLite 查看器**（只读浏览表/行/结构）、**文本 Diff**（行级 LCS 着色）
  - 摘要与加密补充：**JWT 解码**（exp/iat 人性化，不验签）
  - 环境：npm/Composer 镜像源一键切换、**.env 编辑器**（敏感键掩码/保留注释/自动备份）、**Homebrew 维护**（outdated 升级 / cleanup 预估执行）、**全局包列表**（npm ls -g / composer global show）
- **正则测试**保留在编码分类外（原工具箱能力）
- **系统总览**：CPU / 内存 / 负载 / 运行服务数 / 监听端口数，按分组快捷启停；CPU 与内存带 40 点历史迷你趋势线

### 项目联动体验
- **站点探活**：站点列表一键探测域名对应端口（HTTP 状态码 + 延迟徽章）
- **总览页 dev server 状态**：运行中的项目直接显示在总览页，可一键停止

### 应用体验
- **托盘常驻**：关闭窗口即隐藏到托盘（FlyEnv 同款行为），托盘菜单可快捷启停各服务，菜单标题实时显示运行状态（●/○）
- **端口标注**：端口页对 18 个常见端口显示服务标签（MySQL / Redis / Vite…）
- **日志自动刷新**：服务日志 2 秒自动刷新开关 + Finder 定位
- **中英双语**、**深浅色主题**（含跟随系统）、**可配置刷新间隔**
- **数据备份与迁移**：站点 / 项目 / 设置一键导出为 JSON（复制到剪贴板），粘贴导入时现有文件自动备份为 `*.import-bak`
- **窗口位置记忆**：关闭时保存窗口位置/尺寸，下次启动自动恢复
- **Nginx 配置语法检查**：站点配置预览一键 `nginx -t`，写错配置在 reload 之前就能发现
- **桌面级操作**：右键菜单（服务/站点/项目/端口）、快捷键（⌘1~9 切页、⌘R 刷新、⌘⇧T 主题、⌘K 命令面板）、删除可撤销（6 秒内）、站点/项目目录原生选择器、窗口隐藏时暂停轮询省电
- **品牌化视觉**：24 个服务的品牌色图标、设计 token（圆角/阴影/动效曲线）、页面切换动效、空态图标

## 截图

| 总览                                           | 服务                                         |
| -------------------------------------------- | ------------------------------------------ |
| ![dashboard](docs/screenshots/dashboard.png) | ![services](docs/screenshots/services.png) |
| **站点**                                       | **项目**                                     |
| ![sites](docs/screenshots/sites.png)         | ![projects](docs/screenshots/projects.png) |

## 技术栈

| 层 | 选型 |
| --- | --- |
| 桌面框架 | Tauri 2（Rust 后端，6 MB 级安装包） |
| 前端 | Vue 3 + TypeScript + Pinia + Vue Router + Vite |
| 服务控制 | Homebrew（`brew services` / `brew install`） |
| 系统探测 | lsof / pgrep / top / vm_stat / sysctl（零第三方运行时依赖） |

## 开发

```bash
npm install

# 浏览器模式开发（mock 数据，无需 Tauri）
npm run dev

# 桌面应用开发
npm run app:dev

# 打包 macOS .app
npm run app:build

# 构建 DMG（hdiutil，不依赖 Finder AppleScript，任何会话环境可用）
npm run app:dmg

# Rust 单元测试（brew/lsof/hosts/sysinfo 解析器等 20 个用例）
cd src-tauri && cargo test
```

产物位置：
- `src-tauri/target/release/bundle/macos/StackDeck.app`
- `src-tauri/target/release/bundle/dmg/StackDeck_<version>_aarch64.dmg`

## 架构

```
src-tauri/src/
├── catalog.rs   # 服务目录定义（新增服务只改这一个文件）
├── services.rs  # 状态检测 / 启停 / 安装流（brew + lsof + pgrep）
├── sites.rs     # 本地站点：vhost conf 生成 / hosts 托管块 / mkcert
├── probe.rs     # TCP/HTTP 健康探活
├── crontab.rs   # 用户 crontab 读写
├── ports.rs     # 端口占用
├── hosts.rs     # /etc/hosts 解析与提权写入
├── files.rs     # 文件查看 / tail / Finder / pbcopy
├── sysinfo.rs   # CPU / 内存 / 负载解析
├── settings.rs  # 设置持久化（app data 目录）
├── util.rs      # 二进制查找（GUI 无 PATH 场景）/ brew 定位
└── lib.rs       # 窗口 / 托盘 / 命令注册

src/
├── api/         # invoke 封装 + 浏览器 mock
├── stores/      # services / sites / settings（Pinia）
├── i18n/        # 中英词典
├── views/       # Dashboard / Services / Sites / Ports / Hosts / Crontab / Tools / Settings
└── components/  # Modal / FileViewer / CommandPalette
```

## Roadmap

详细的中长期开发规划见 [ROADMAP.md](dev-docs/ROADMAP.md)，功能/界面/操作三维度专项清单见 [FEATURE-PLAN.md](dev-docs/FEATURE-PLAN.md)。

已完成：本地站点管理 / mkcert SSL / crontab / 多版本切换 / MCP Server（21 工具）/ 项目 dev server / 环境变量 / 工具箱 21 项 / 启动组 / 服务可见性 / 资源占用与趋势线 / 桌面级操作。

- [ ] **v0.8**：诊断体检中心（一键健康检查 + 修复）、配置变更快照与回滚、系统通知与错误落盘
- [ ] **v0.9**：GitHub Actions CI、自动更新（updater）、站点深化、PHP 扩展管理、项目框架识别
- [ ] **v1.0**：签名公证、首次启动向导、文档站、前端测试
- [ ] **v1.1+**：跨平台（ServiceProvider 抽象：brew → scoop/winget/apt）、插件机制

> v0.77.0 新增：MongoDB 浏览（mongosh 只读：库→集合→文档分页 + 计数）、util 平台抽象起步（find_binary .exe/PATH 兜底，WIN-PORTING W2a）。
> v0.78.0 新增：S3 对象浏览（SigV4 手写只读：桶→对象分页→预签名 URL，MinIO/RustFS 通用）、工具箱 JSON 字段加解密（KitBox 收口）。
> v0.79.0 新增：体检快照对比（两份报告分数 Δ + 问题增减）、util::platform 平台收拢（hosts 路径/提权脚本/lsof，W2 观测层）。
> v0.80.0 新增：ServiceBackend trait（服务后端抽象，macOS=BrewBackend）、Windows 降级矩阵（WIN-PORTING 第七节）、双平台 CI workflow（就绪待 remote）。
> v0.81.0 新增（F 批自主规划）：cron 表达式解析卡（中文描述 + 未来 5 次触发）、应用内剪贴板历史（后端 1s 采样，本地仅存 30 条，工具箱新「剪贴板」类）。
> v0.82.0 新增（F 批续）：Docker 容器只读浏览（ps -a + 日志 tail，工具箱「容器」类）、MCP 工具扩容至 37 个（cron/s3/docker 入列，AI 助手可查）。
> v0.83.0 新增（F 批续）：端口监听变更事件流（30s 快照 diff 溯源「谁占了端口」）、Markdown 实时预览卡（零依赖渲染，XSS 先转义）。
> v0.84.0 新增（F 批续）：HTTP Mock Server（本地固定响应 + 请求捕获，webhook 回调联调；集成测试真机验证）。
> v0.85.0 新增（F 批续）：LaunchAgents 自启动清单（plist 解析 + launchctl 运行态，排障「谁开机自启」）、Mock 请求一键复制 curl 重放。
> v0.86.0 新增（F 批续）：磁盘缓存扫描卡（开发者缓存聚合条形 + 超 50MB 大文件 Top 30，只读浏览/Finder 定位）。
> v0.87.0 新增（F 批续）：缓存安全清理（多选移到废纸篓，可撤销；路径白名单限定缓存目录内）。
> v0.88.0 新增（F 批续）：剪贴板搜索与收藏置顶（Maccy 对标）、服务进程详情（每 PID 命令行 + 打开文件数）。
> v0.89.0 新增（F 批续）：前端测试基建（vitest + i18n 完整性守卫，上线即修复 21 个存量缺键）、HTTP 请求历史回填。
> v0.90.0 新增（F 批续）：CI 测试步骤、数据库连接串快捷复制、npm 全局包行内升级。
> v0.91.0 新增（F 批续）：Docker compose 项目浏览（项目→容器分组）、Mock 请求体 JSON 格式化预览。
> v0.92.0 新增（F 批续）：Docker 容器 start/stop/restart（确认弹窗）、Mock 按路径规则响应（规则表增删）。
> v0.93.0 新增（F 批续）：事件时间线关键字搜索 + 加载更多、服务配置一键送入 Diff（改前改后对比）。
> v0.94.0 新增（F 批续）：剪贴板历史导出（JSON/文本落盘）、composable 单测（localStorage stub）。
> v0.95.0 新增（F 批续）：全站 UI 巡检通过（9 类卡+9 主页面零缺键零空卡）、PATH 失效目录一键复制排查命令。
> v0.96.0 新增（F 批续）：MCP smoke 测试（修复 3 漏分发+2 缺定义，工具数 39）、Sparkline 常显最新值。
> v0.97.0 新增（F 批续）：服务配置在线编辑（保存前自动 .stackdeck.bak 备份）、i18n 守卫升级为全源码 t() 键扫描（补 5 存量缺键）。
> v0.98.0 新增（F 批续）：.bak 一键回滚（配置编辑闭环）、编辑器 Cmd+S、健康分趋势常显最新值。
> v0.99.0 新增（F 批续）：服务配置校验按钮（nginx -t / mysqld --validate-config）、看护自愈月度统计徽章。

## 🎉 v1.0.0 — 首个稳定里程碑（2026-11-02）

**149 轮迭代**，从 v0.1 到 1.0：

| 维度 | 交付 |
| --- | --- |
| 服务 | 21+ 服务/运行时，启停/版本/配置编辑（自动备份+回滚）/校验/多版本/资源/自愈看护 |
| 存储 | MySQL/PG/Redis/MongoDB/SQLite 浏览 + S3 对象存储（MinIO/RustFS）+ Docker/Compose |
| 工具箱 | 9 类 50+ 卡（加密国密全套/Jasypt/cron/Diff/Markdown/磁盘扫描/剪贴板/HTTP Mock…） |
| 看护 | 体检 16 项 + 健康分 + 修复动作 + watchdog 自动恢复 + webhook 外送 |
| 质量 | cargo test 244 + vitest 12 + MCP smoke（39 工具）+ 全站 UI 巡检，clippy 零告警 |
| 平台 | macOS arm64 DMG + Windows 适配立项（dev-docs/WIN-PORTING.md）+ CI workflow 就绪 |

> **1.0.1**（2026-11-02）：首次启动向导（欢迎 → 主题/语言 → Homebrew 检测，完成即落盘）。G 批滚动开始。
> **1.0.2**（2026-11-02）：配置编辑器语法着色（nginx/ini/yaml 双层渲染零依赖）、自愈报告月度导出。
> **1.0.3**（2026-11-02）：VitePress 文档站骨架（docs/ 8 页 + docs:build，指南覆盖服务/站点/数据/工具箱/体检/MCP/Windows）。
> **1.0.4**（2026-11-02）：系统负载 1 分钟趋势线（指标持久化第三维度，跨重启连续）。
> **1.0.5**（2026-11-02）：站点独立日志（vhost access/error_log + 右键直达）、Crontab 下次触发时间列。
> **1.0.6**（2026-11-02）：项目框架识别徽章（package.json / composer.json 推断）+ MCP cron_next_batch（40 工具）。
> **1.0.7**（2026-11-02）：Docker Compose 项目级操作（start/stop/restart + MCP 41 工具）、站点批量探活；修复 macOS 下 Mock/目录分享偶发空读断连（accept 继承 O_NONBLOCK）。
> **1.0.8**（2026-11-02）：Compose 项目日志（MCP 42 工具）、诊断新增 Docker daemon 检查器、站点搜索过滤。
> **1.0.9**（2026-11-02）：诊断 crontab 语法检查器、项目框架过滤 chips。
> **1.1.0**（2026-11-02）：Redis 键空间统计（db 键数/过期数/内存）、文档站 1.0.x 功能补录。
> **1.1.1**（2026-11-02）：Webhook 测试发送按钮、总览网络吞吐趋势（↓↑ KB/s 第 4 指标）。
> **1.1.2**（2026-11-02）：crontab 保存前快照与一键回滚（保留 5 份）、端口关注变化 webhook 外送。
> **1.1.3**（2026-11-02）：Hosts 搜索过滤、站点克隆（配置复制到新域名）。
> **1.1.4**（2026-11-03）：工具箱 JSON → TypeScript 接口生成、数据库表名搜索。
> **1.1.5**（2026-11-03）：Docker 容器详情（端口映射/挂载/重启策略）、事件时间线相对时间。
> **1.1.6**（2026-11-03）：诊断新检查器「站点首页文件缺失」、日志查看器跳到底部与匹配计数。
> **1.1.7**（2026-11-03）：站点批量启用/停用、工具箱 WCAG 对比度检查器（第 42 个工具）。
> **1.1.8**（2026-11-03）：设置页存储占用统计、Compose 容器详情按钮、Redis 键空间点击切库。
> **1.1.9**（2026-11-03）：端口表头排序（端口/进程/PID）、文档站 1.1.x 功能补录。
> **1.2.0**（2026-11-03）：站点快速启停（右键/徽章点击）；全站 11 页回归巡检零错误里程碑。
> **1.2.1**（2026-11-03）：⌘K 面板新增「一键体检」「复制 MCP 配置」动作。
> **1.2.2**（2026-11-03）：服务资源历史持久化（跨重启曲线）、Hosts 方案一键导出。
> **1.2.3**（2026-11-03）：项目收藏置顶、文本统计工具（词频/去重，历史死键修活，工具箱 43）。
> **1.2.4**（2026-11-03）：crontab 保存前语法警告、项目搜索过滤。
> **1.2.5**（2026-11-03）：Docker 页 daemon 状态提示条、数据库浏览每页行数选择。
> **1.2.6**（2026-11-03）：事件时间线自动刷新开关、端口右键复制 kill 命令。
> **1.2.7**（2026-11-03）：服务/站点/项目右键快捷复制（Web 地址、路径、站点 URL）。
> **1.2.8**（2026-11-03）：Hosts 方案从剪贴板导入、node 项目启动前依赖缺失提醒。
> **1.2.9**（2026-11-03）：SSL 徽章点击重签、页头 nginx 语法检查、端口只看关注过滤。
> **1.3.0**（2026-11-03）：Docker 日志跟随、站点代理端口预设、数据库行过滤。

> **🔄 版本线调整**（2026-11-06）：应用尚未正式上线，版本回退至 **0.x 预发布线**（1.0.0 保留给正式上线），当前 **0.36.0**；期间版本号不再逐轮递增，按里程碑小幅推进。

> **0.35.0**（2026-11-06）：**Windows 深度适配第一波**——SCM 服务后端（sc query/start/stop + 常见服务名映射）、观测层 Windows 实现（netstat -ano / CIM / PSDrive / LoadPercentage / LastBootUpTime）、hosts UAC 提权写入、前端降级矩阵（isWin 隐藏 Quick Look / PHP 扩展 / DNS 通配符，LaunchAgents 卡切注册表数据源）、NSIS 打包（双语安装器）、剪贴板 UTF-8 严格过滤、CI 增加 Windows job；**双机协同落地**（Windows 测试机自动轮询产出报告 r1~r16 全绿闭环，规范见 dev-docs/WIN-COLLAB.md）。

> **0.37.0**（2026-11-07）：WIN 批第二波——打开/回收站/证书提权/探活/DNS/资源采样全平台化、MCP 46 工具（+autostart_list/cleanup_old_reports）、体检 23 项检查器 + 旧报告清理、⌘K 动作补齐、双机协同 r13~r16 连续全绿。
> **0.38.0**（2026-11-07）：0.37.0 后续 26 提交批量收口——Windows 深度适配第四波（复制/工具箱过滤/二进制兜底/日志目录/结束命令/缓存路径/磁盘检查）、体检 27 项检查器数据源全平台就位、vitest 33→52、REG-13 全站双态巡检零错误、Docker 全部启动。
> **0.39.0**（2026-11-08，Windows 机主导）：WIN 批第五波——Windows 机升级为开发+测试机后 r17 六十一轮自主迭代：W2b 状态层收口（sc query 全表）、三段式绿色版服务（scoop 代装+托管登记启停+PID 复用防护）、WIN-CRNE 计划任务编辑器全链、WIN-ENV1 环境变量、MCP 46→56 工具（配置版本化快照/恢复）、WIN-PING2 GBK、模板库；Mac 侧 PERF/PERF2 低配机性能根修（PowerShell 进程风暴收口+spawn 超时基础设施+合并采样+前端在飞保护）+ 观测层缺口 WIN-NET4 + spawn 纪律四波 + 低配机一键预设。
> **0.36.0**（2026-11-06）：WIN 批收口——环境变量枚举（Get-ChildItem Env:）+ 注册表系统代理读写（HKCU，含托盘开关 MAC-T1）+ 开机自启注册表 Run 键枚举 + 计划任务 schtasks 只读清单（CP936/GBK 解码 + 系统任务过滤）+ scoop 一键安装分支与预检；托盘效率三件套（最近剪贴板 / 书签 / 项目启停 / 代理开关）；D1 体检聚合包一键导出（JSON 结构化诊断）；FB 修复批（扫描空白页根因 serde camelCase、暗色主题对比度、卸载确认弹窗 WKWebView 兼容）；MCP 45 工具（+autostart_list 双机自启查询）；体检检查器扩至 23 项（+自启项审计）。
> **1.3.1**（2026-11-03）：Redis 大键扫描、主题色自定义。
> **1.3.2**（2026-11-03）：nginx 访问日志分析（Top IP/路径/状态码）。
> **1.3.3**（2026-11-03）：服务健康周报导出、Docker 容器资源列。
> **1.3.4**（2026-11-03）：周一自动周报、健康卡一键重启停机服务。
> **1.3.5**（2026-11-03）：日志分析行数选择、nginx 配置保存后一键 reload 提示。
> **1.4.0**（2026-11-03）：crontab 快照 diff 预览、日志分析 Top 统计导出。
> **1.4.1**（2026-11-03）：一键支持诊断包（体检/系统/服务/日志聚合 Markdown）。
> **1.4.2**（2026-11-03）：体检新增 SSL 证书临期检查（一键重签）；工具箱新增开发缓存清理（npm/pnpm/yarn/pip/composer）。
> **1.4.3**（2026-11-03）：PHP 运行参数调优（托管 tuning.ini）；诊断包附证书状态段；计划任务 Laravel/WP 调度模板。
> **1.4.4**（2026-11-03）：服务日志错误关键字告警（时间线+webhook，去抖）；数据库连接健康探测芯片。
> **1.4.5**（2026-11-03）：⌘K 一键诊断包；诊断包附最近事件段；体检新增非回环监听安全提示。
> **1.4.6**（2026-11-03）：数据库定时备份（全实例导出/到点调度/保留清理）；诊断包另存为。
> **1.4.7**（2026-11-03）：备份一键恢复（stdin/psql 回灌，双确认）；定时备份失败 webhook 告警。
> **1.4.8**（2026-11-03）：快速建站（Laravel/WordPress/PHP 静态页）；项目右键在终端打开。
> **1.4.9**（2026-11-03）：快速建站后一键注册本地站点（域名+hosts）；事件时间线一键复制 Markdown。
> **1.5.0**（2026-11-04）：用户反馈专项——网络速率实时化（修复常显无数据）、最近动态限 4 条、工具箱加密类整合（6 组+模式下拉）、环境页 shell 文件查看、设置页分类重整、全新层叠卡片图标。
> **1.5.1**（2026-11-04）：工具箱继续整合——编码类 6→3、生成器类 4→3、转换类 8→6（颜色工具/JSON 转换合并面板）。
> **1.5.2**（2026-11-04）：工具箱整合收官——网络类 8→5、文件类 10→8（含 textStats 双注册修正），菜单 51→37。
> **1.5.3**（2026-11-04）：Mongo 定时备份（mongodump --archive）；建站注册后自动探活；端口页托管服务徽标。
> **1.5.4**（2026-11-04）：Mongo 恢复（mongorestore --drop）；备份 SHA-256 一键复制；文件查看器 ⚡ 错误行快筛。
> **1.5.5**（2026-11-04）：服务启动失败自动附日志尾；端口页只看托管过滤 + 右键浏览器打开。
> **1.5.6**（2026-11-04）：诊断包附服务覆盖配置摘要；服务资源历史导出 CSV。
> **1.5.7**（2026-11-04）：备份计划显示上次执行日期；健康周报纳入备份统计；诊断包事件段加来源列。
> **1.5.8**（2026-11-04）：健康周报纳入证书状态；总览显示系统运行时长。
> **1.5.9**（2026-11-04）：环境页快捷查看含 /etc/hosts；⌘K 一键生成健康周报。
> **1.5.10**（2026-11-04）：快速建站 ThinkPHP 模板；端口排序记忆；定时备份行 Finder 按钮。
> **1.5.11**（2026-11-04）：快速建站 CodeIgniter 模板；Hosts 方案切换前 diff 预览。
> **1.5.12**（2026-11-04）：Hosts diff 弹窗内一键应用；项目运行中自动提取并打开 dev server 地址。
> **1.6.0**（2026-11-04）：首次启动引导向导（brew 检测/推荐服务启动/默认启动组，关于页可重跑）——ROADMAP v1.0 可做项收口。
> **1.6.1**（2026-11-04）：数据迁移包 v2 携带项目列表（v1 旧包兼容导入）。
> **1.6.2**（2026-11-04）：迁移包纳入 Hosts 方案（迁移收尾）；服务页状态筛选。
> **1.6.3**（2026-11-04）：导入后就地刷新服务目录；⌘K 项目条目（运行/停止 dev server）。
> **1.6.4**（2026-11-04）：备份卡下次执行预览；向导全选/清空；端口排序三态循环。
> **1.6.5**（2026-11-04）：健康分趋势导出 CSV；事件筛选加告警类；mock 重复 case 清理。
> **1.6.6**（2026-11-04）：体检问题清单 severity 筛选；端口导出跟随筛选与排序。

> **1.7.0**（2026-11-04）：工具箱导航重构——左栏简化为分类、组面板内二级 tab（哈希/HMAC/SM3、编解码器、JSON 工具等）、修复 13 张整合后不可见的工具卡与卡片级深链；对称加密细配置（AES-128/192/256 位数、密钥 hex/base64、密文 base64/hex、PKCS7）；备份卡超限预览与服务 watchdog 徽标。

> **1.8.0**（2026-11-05）：JWT 签发器（HS256/384/512，iat/exp 自动注入，签发即回验解码）；HTML 片段实时预览（sandbox 禁脚本安全渲染）；项目卡片 git 状态徽标（分支 + 未提交变更数）。

> **1.8.1**（2026-11-05）：修复点叉隐藏后 Dock 图标点击无反应（RunEvent::Reopen 恢复窗口）；修复窗口无法拖拽（core:window:default 不含 allow-start-dragging 导致 startDragging 被 ACL 静默拒绝——补授权 + main 区顶部全宽拖拽带）。

> **1.9.0**（2026-11-05）：DB 浏览器表数据一键落盘导出 CSV/JSON（reports/ 目录 + Finder 定位）；体检「⚡ 一键修复」批量执行全部安全项（重启服务/启动 PHP/同步 Hosts/重签证书）并自动重跑体检。

> **1.10.0**（2026-11-05）：服务详情新增进程资源徽标（CPU% + 内存 MB，pgrep+ps 批量查询，未运行时隐藏）。

> **1.11.0**（2026-11-05）：服务列表行内 ⚙ CPU 迷你徽标（运行状态变化自动刷新）；项目卡片运行时长实时显示（PID · 1h 23m 格式）。

> **1.12.0**（2026-11-05）：体检新增忽略项（单条 🔇 忽略 + 已忽略计数一键恢复，持久化不再打扰）；体检新增服务升级检查（brew outdated 对比，warn + 单条修复 brew upgrade）。

> **1.13.0**（2026-11-05）：设置页搜索（关键词匹配卡片名，命中 chip 直达对应 tab）；体检忽略项管理弹层（已忽略列表逐条恢复）。

> **1.14.0**（2026-11-05）：桌面系统通知（tauri-plugin-notification 替换 WKWebView 中失效的 web Notification——看护恢复/体检告警弹系统横幅，设置可关）；体检问题清单 CSV 导出。

> **1.15.0**（2026-11-05）：设置-数据新增「导出文件」管理卡（reports/ 全部导出产物列表、Finder 定位、单条删除/一键清空，路径校验防误删）；最近动态新增失败事件（备份失败/看护失败等）自动弹桌面通知。

> **1.16.0**（2026-11-05）：服务日志一键导出（logs 工具行 ⬇ → reports/log-<svc>-*.txt）；Ports 行右键新增「复制 localhost URL」。

> **1.17.0**（2026-11-05）：Ports 监听地址安全徽标（通配/0.0.0.0 绑定 ⚠ 提醒局域网可达）；总览页健康分卡（最新分数 + 一键去体检）；体检批量修复实时进度 n/m。

> **1.18.0**（2026-11-05）：体检批量修复完成后弹桌面通知（长任务提醒）；设置页「发送测试通知」按钮（force 绕过开关，一键验证通知链路）。

> **1.19.0**（2026-11-05）：复制细节补齐——项目右键「复制启动命令」、体检行右键「复制 ID/详情」、服务详情端口 tag 点击复制端口号。

> **1.20.0**（2026-11-05）：总览服务组卡片折叠（标题点击，记忆展开状态）；服务日志自动滚动到底部（可关）；webhook 触发筛选（仅失败事件推送，端口恢复类可屏蔽）。

> **1.21.0**（2026-11-05）：DB 浏览器分页跳页输入（大表直达）；Ports 地址列三态排序；剪贴板清空补确认弹窗。

> **1.22.0**（2026-11-05）：设置「恢复默认」（备份 settings.json 后重置，双重确认）；总览健康分卡加 Sparkline 趋势；体检清单导出跟随筛选与忽略状态。

> **1.23.0**（2026-11-05）：服务配置行「⧉ 复制路径」；体检清单「⬇ JSON」结构化导出。

> **1.24.0**（2026-11-05）：服务卸载闭环（详情页危险区「brew uninstall」——catalog 白名单校验 + 输入服务 ID 确认，运行中由 brew 原生拒绝）。

> **1.25.0**（2026-11-05）：服务日志行级高亮（ERROR 红 / WARN 黄，追日志快速定位）；最近动态事件行点击跳转对应服务详情。

> **1.26.0**（2026-11-05）：设置页 tab 记忆（回访停留上次位置）；服务页左栏组折叠（同总览模式）。

## 说明
- 服务管理依赖 [Homebrew](https://brew.sh)；未安装时应用仍可查看端口、Hosts 与系统信息
- 写入 hosts 时 macOS 会弹出管理员密码窗口（经 osascript），旧文件自动备份
- 仅在 macOS（Apple Silicon 优先）上开发测试
