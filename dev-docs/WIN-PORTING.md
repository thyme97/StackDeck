# Windows 移植盘点（方向调整批次 D1）

> 目标：列出全部 macOS 专依赖与 Windows 替代方案，作为 W2（平台抽象层）/ W4（降级矩阵）的输入。
> 基线：v0.71.0（2026-11-01），覆盖 `src-tauri/src` 全部 43 模块。

## 一、外部命令依赖（按模块）

| 命令 | 使用模块 | 用途 | Windows 替代 | 难度 |
| --- | --- | --- | --- | --- |
| `brew` / `brew services` | services, brew_maintain, catalog, db_reset | 服务安装/启停/版本/卸载 | winget / scoop / SCM(`sc.exe`) 或 Chocolatey services | ★★★ |
| `lsof -i` | ports, probe, services | 监听端口→PID→进程 | `netstat -ano` + `tasklist /svc` / PowerShell `Get-NetTCPConnection` | ★★ |
| `pgrep -x` | services, probe | 进程名探测 | `tasklist /FI "IMAGENAME eq x.exe"` / `Get-Process` | ★ |
| `ps -o command= -p` | services | 进程命令行（minio/rustfs 探测、uptime） | `wmic process` / `Get-CimInstance Win32_Process` | ★ |
| `/bin/kill` | ports, projects | 结束进程 | `taskkill /PID` | ★ |
| `/bin/ps` | services, sysinfo | 进程枚举/CPU | PowerShell `Get-Process` | ★★ |
| `vm_stat` / `sysctl` | sysinfo | 内存/CPU 统计 | `Get-CimInstance Win32_OperatingSystem`（FreePhysicalMemory/TotalVisibleMemorySize） | ★ |
| `df -k` | sysinfo, diagnostics | 磁盘空间 | `Get-PSDrive` / `wmic logicaldisk` | ★ |
| `ifconfig` | httpshare | 局域网 IP 枚举 | `Get-NetIPAddress -AddressFamily IPv4` | ★ |
| `curl` | probe, http_tool, certs | HTTP 探测/请求/证书 | 保留（Win10 1803+ 自带 curl.exe）或用 Rust reqwest 替代 | ★ |
| `openssl` | certs, tools | 证书解析 | 内置（Win10+ 自带 openssl? 否）→ Rust 实现（x509-parser）或 PowerShell | ★★ |
| `osascript` | hosts, dnsmasq, mkcert 等 | 管理员提权（shell 命令） | UAC：`runas` 或 PowerShell `Start-Process -Verb RunAs` | ★★ |
| `networksetup` | netproxy | 系统 HTTP 代理开关 | 注册表 `HKCU\...\Internet Settings`（ProxyEnable/ProxyServer） | ★★ |
| `crontab` | crontab | 定时任务读写 | Windows 计划任务 `schtasks`（语义差异大，建议首版隐藏） | ★★★ |
| `launchctl` | services(隐含) | LaunchAgent 管理 | SCM / 启动文件夹 / 注册表 Run 键 | ★★ |
| `qlmanage` | files | Quick Look 预览 | 无直接等价（资源管理器预览窗格不可编程）→ 首版隐藏 | ☆ |
| `/usr/bin/open` | files, services, sites 等 6 处 | Finder 打开/直达 | `explorer.exe /select,<path>` / `start <url>` | ★ |
| `open -a` | sites, projects | 浏览器打开 | `cmd /c start <url>` / `explorer <url>` | ★ |
| `sqlite3` | sqlite_tool | SQLite 查看器 | 无系统自带 → 打包 sqlite3.exe 或改用 Rust rusqlite | ★★ |
| `mysql`/`psql`/`mysqldump`/`pg_dump` | db, db_browser, backup | DB 客户端 | 用户自行安装（winget 可装），PATH 搜索即可 | ☆ |
| `mongosh` | （B 批规划） | Mongo 浏览 | 同上 | ☆ |
| `mkcert` | sites | 本地证书 | mkcert 有 Windows 版 ✓ | ☆ |
| `nginx`/`httpd`/`php` 等服务二进制 | catalog 全家桶 | 服务本体 | brew→scoop/winget 清单需重建 | ★★★ |
| `dns_resolver_wire`/dnsmasq | dnsmasq | DNS 通配符 | dnsmasq 无 Windows 版 → AcryliaDns/自定义？首版隐藏 | ★★★ |
| `hostname`/`whoami`/`scutil` | sysinfo/envs | 主机名/用户 | `whoami` ✓ 自带 / `hostname` ✓ 自带 / scutil→注册表 | ★ |

## 二、路径与系统资源

| macOS 路径 | 用途 | Windows 等价 |
| --- | --- | --- |
| `/etc/hosts`（7 处） | hosts 管理器/站点同步/诊断 | `C:\Windows\System32\drivers\etc\hosts`（写需管理员） |
| `/opt/homebrew/etc/**`（redis.conf/my.cnf/php.ini/httpd…） | 服务配置探测 | scoop/winget 安装路径（`%PROGRAMDATA%`/`%LOCALAPPDATA%`），需 per-service 注册 |
| `/opt/homebrew/var/**` | 服务数据/日志目录 | 同上 per-service |
| `~/Library/LaunchAgents/**.plist` | LaunchAgent 探测 | 无等价（SCM 数据库不可读文本）→ 降级 |
| `~/Library/Application Support` → `dirs::data_dir` | 应用数据（settings/sites/reports/backups） | `%APPDATA%` ✓（dirs crate 已跨平台） |
| `/usr/bin/sqlite3` | SQLite 工具 | 随应用分发 |

## 三、Rust 生态层面（已跨平台，无需改动）

- Tauri 2 / WebView2（Windows 原生支持，tauri.conf 需加 `"windows"` 打包配置）
- notify（config_watch）✓、dirs ✓、serde/tokio?（未用）✓
- aesmodes/national/jwt/diff/json 等**纯算法模块** ✓ 零平台依赖
- MCP stdio JSON-RPC ✓（`stackdeck.exe --mcp` 可直接用）

## 四、前端（Vue3）✓ 天然跨平台

- 唯一注意：⌘ 快捷键 → Windows 用 Ctrl（App.vue `e.metaKey || e.ctrlKey` 已兼容 ✓）

## 五、建议实施顺序（W2-W4）

1. **W2a util 层**：`find_binary` 加 `.exe`/PATHEXT；`run()` 命令抽象（`CommandBuilder` 按平台选 ps/tasklist…）；数据目录 ✓ 已跨平台
   - ✅ v0.77.0 W2a 首步：`util.rs` 平台抽象（`is_windows`/`exe_suffix`/`exe_name`、SEARCH_DIRS 按平台 cfg、Windows PATH 兜底扫描替代登录 shell；`find_binary` 目录探测支持 name.exe）
   - ✅ v0.79.0 观测层收拢：`util::platform`（hosts_path/hosts_backup_path/hosts_install_script/hosts_restore_script/osascript_path/lsof_path）；hosts.rs、config_watch.rs、diagnostics.rs、ports.rs 六处调用点改走该模块（行为不变，调用点平台无关化）
2. **W2b services 抽象**：`ServiceBackend` trait——macOS=BrewBackend，Windows=ScmBackend（`sc query/start/stop`）+ ScoopBackend（shims 目录探测）；catalog 服务定义拆分 per-OS 清单
3. **W2c 观测层**：ports（netstat 解析）、sysinfo（PowerShell/CIM）、hosts（路径常量+提权 runas）
4. **W4 降级矩阵首版**：可用=服务(SCM/scoop)/端口/hosts/工具箱/MCP/DB 浏览/体检大部分；隐藏=Quick Look/DNS 通配符/crontab/LaunchAgents/mkcert CA 静默安装（弹 UAC 可留）
5. **W3 CI**：GitHub Actions `matrix: [macos-latest, windows-latest]` + tauri-action 产出 dmg/msi

## 六、工作量粗估

| 阶段 | 估时 | 说明 |
| --- | --- | --- |
| W2a util | 1-2 轮 | 小 |
| W2b services | 3-5 轮 | 最大头：每服务的配置/数据路径清单需要 per-OS 重写 |
| W2c 观测 | 2-3 轮 | netstat/PowerShell 输出解析（测试用固定样例） |
| W4 + W3 | 1-2 轮 | 文档 + CI yml |
| 合计 | ≈8-12 轮 | 纯 Rust 侧；前端改动极少 |

## 七、功能降级矩阵（W4，v0.80.0）

Windows 首版的功能取舍：**可用** = 直接工作；**替代** = 换实现后可用；**隐藏** = 首版关闭入口（前端 `is_windows` 判断）；**后续** = 留到 W2c 之后评估。

| 功能 | macOS 现状 | Windows 首版 | 状态 | 说明 |
| --- | --- | --- | --- | --- |
| 服务管理（启停/重启） | brew services | `sc query/start/stop` + Scoop shims 探测 | 替代 | W2b `ServiceBackend` 已留接口，实现 ScmBackend |
| 一键安装 | brew install | scoop install（powershell 单命令） | 替代 | WIN-INST 已实现模板（0.36.0）；scoop 包名映射待实测 |
| 端口探测 | lsof | `netstat -ano` 解析 + `tasklist` 归属 | 替代 | `platform::lsof_path()` 返回 None 处已有分支点 |
| hosts 编辑 | osascript 提权 | Start-Process -Verb RunAs（UAC） | 替代 | `hosts_install_script` 已留 powershell 模板 |
| 服务配置文件编辑 | 原生路径 | 同（绝对路径 per-service 清单） | 可用 | W2b 最大头：per-OS 路径清单 |
| 版本探测 | `--version` 子进程 | 同 | 可用 | 零改动 |
| 日志 tail / 查看 | 文件读取 | 同 | 可用 | 零改动 |
| Quick Look（空格预览） | qlmanage | 无对应能力 | 隐藏 | 工具箱文件卡隐藏预览按钮 |
| 开机自启 | launchd（launchctl） | 注册表 Run 键枚举（HKCU/HKLM，只读） | 替代 | W4b 已实现枚举（0.36.0） |
| 计划任务 | crontab | `schtasks /fo csv` 只读清单 | 替代 | W5 已实现枚举（0.36.0），编辑器保留 mac |
| mkcert SSL | mkcert -install | 同（scoop 装） | 可用 | 需管理员提示语差异 |
| 通知（告警/检查完成） | osascript display | PowerShell BurntToast / win-toast | 后续 | 首版降级为应用内 toast |
| webhook 外送 | curl | curl.exe（Win10+ 自带） | 可用 | 零改动（路径 /usr/bin/curl 需改 curl.exe） |
| 隐藏 .env/dotfile | 语义一致 | 同 | 可用 | 零改动 |
| PHP 扩展管理 | brew php ext | 保留：隐藏（用户方向：不深耕 PHP） | 隐藏 | 按用户方向决策 |
| DMG 安装 | make-dmg.sh | NSIS / MSI（tauri bundle） | 替代 | W3 workflow 产物 |
| MCP Server | stdio JSON-RPC | 同 | 可用 | 零改动 |
| 数据目录 | ~/Library/Application Support | %APPDATA% | 可用 | dirs crate 已跨平台 ✓ |

**首版原则**：替代项实现一个收一个；隐藏项在「关于/体检」页给出提示（"Windows 首版暂不支持"），不弹错误；后续项不做承诺。

## 八、0.36→0.37.0 回填进度（2026-11-07，Mac 侧整理）

> 上表（七）是 v0.80 时代的首版取舍基线；下表按矩阵行回填**实际落地状态**（0.36.0 ~ 0.37.0 后续，r17 实测为最终闸门）。

| 矩阵行 | 实际落地 | 落点 |
| --- | --- | --- |
| 服务管理（ScmBackend） | ✅ 替代已实装（sc 查询/启停 + SCM 名映射，包名映射待实测回填） | W2b 0.36.0 |
| 一键安装（scoop） | ✅ scoop install 分支 + where.exe 预检 | WIN-INST/INSTb |
| 端口探测 | ✅ netstat -ano 解析 + tasklist 归属/内存；scan_listening/进程详情/uptime/CPU 全 CIM 化 | W2c + 0.37.0 |
| hosts 编辑 | ✅ UAC 提权（win_run_elevated_ps1 通用 helper）+ 备份/恢复 | WIN-MKCERT 同期 |
| Quick Look | ✅ 按矩阵隐藏（Services isWin v-if） | W4 |
| 开机自启 | ✅ 超出矩阵：tauri-plugin-autostart 双平台（注册表 Run 读写，非只读）+ Settings 开关 + MCP autostart_list | W4b/AUTOSTART-APP |
| 计划任务 | ✅ schtasks 只读清单（GBK 解码+系统任务过滤）+ ⧉ 立即备份 | W5/W5b/CRN-1b |
| 通知 | ✅ 超出矩阵：tauri-plugin-notification 双平台已用（非降级 toast） | notify.rs |
| webhook 外送 | ✅ curl_bin()（notify 漏网已修） | WIN-CURL/AUDIT-3 |
| DMG/打包 | ✅ NSIS 双平台 workflow；v0.36.0/v0.37.0 tag 已推 | PKG/build.yml |
| （新增）打开/删除/终端/复制/日志/SSL 到期/系统代理 | ✅ WIN-OPEN 5 处/TRASH/OPEN-2 终端/copy_text Set-Clipboard/SITELOG/OPENSSL/ENVb 注册表代理 | 0.36~0.37.0 |
| （新增）环境变量页/工具箱平台过滤/DBRESET 危险区 | ✅ ENVa/ENVb/macOnly 过滤+深链回落/Databases 危险区隐藏 | 0.37.0 |
| （新增）体检 27 检查器数据源 | ✅ 全平台就位（磁盘 Get-PSDrive/devcache %LOCALAPPDATA%/docker/tasklist…） | 0.37.0 后续 |
| （新增）观测层 | ✅ 六类采样（netstat/CIM perf/PSDrive/tasklist/Get-Counter/uptime）+ Dashboard 第 5 指标 | 0.37.0 |
| 追测/收口（2026-11-08 更新） | ✅ r17 实机批量追测八组清单（r17-1~r22 二十轮报告全绿，win-reports/2026-11-07-r1 起逐组收口）；✅ W2b per-OS 配置路径清单（8 服务 configs 回填，2026-11-07-r3）；✅ crontab Windows 编辑器（WIN-CRNE 查/操作/建全链，r17-4~r14）；✅ 三段式绿色版支持（scoop 代装/探测/托管，2026-11-08-r20）+ MCP 扩容 53 工具（r17-23）；⬜ SCM/scoop 包名映射校准（待装真实服务后实测）；⬜ MANUAL-CHECKLIST 手动清单（UAC/GUI 类，用户侧） | r17-1~r22 |

**当前结论**（2026-11-08 更新）：矩阵七中「替代/可用」行全部落地，「隐藏」行按矩阵执行，「后续」行（通知）超出预期直接双平台。原 4 个待办中 3 个已收口（追测/per-OS 配置路径/crontab 编辑器），剩余：SCM/scoop 包名映射校准（装真实服务后实测）+ MANUAL-CHECKLIST 手动项（UAC/GUI 类）。0.39.0 含三段式绿色版支持与 MCP 53 工具，本机已装。
