# StackDeck 功能与体验计划清单

> 配套 [ROADMAP.md](ROADMAP.md) 的三维度专项：功能丰富性 / 界面美化 / 操作性。
> 每条标注：来源（对标哪家产品或独创）与优先级。
> 优先级：**P1** 下一版本（v0.8/v0.9）· **P2** 计划内（v1.0 前）· **P3** 远期/可选
> 打 ✔ 为已交付（v0.7.2 前）。
>
> 🎉 **2026-10-31：本清单计划内条目已全部交付（v0.26.0）**。后续迭代进入自主规划模式：新条目继续追加在各维度下方并标注来源。

---

## 一、功能丰富性

### A. 对标 FlyEnv——缺口补齐
> （空批）

### B. 对标 DevToys / 其他工具箱——继续移植 KitBox
> （空批）

### C. StackDeck 独创（对标产品均无）
| -------------------------- | ---------- |
| 条目                                                                                                                   | 维度    | 优先级 | 来源                                        | 状态        |
| -------------------------------------------------------------------------------------------------------------------- | ----- | --- | ----------------------------------------- | --------- |
| JSON 工具（格式化/压缩/校验）         | ✅          |
| 编码转换（Base64/Hex/URL）       | ✅          |
| 摘要（MD5/SHA 家族）             | ✅          |
| HMAC                       | ✅          |
| AES-GCM 对称加密               | ✅          |
| 转换工具（时间戳/进制/UUID）          | ✅          |
| 雪花 ID 生成与解析                | ✅          |
| 假数据生成（7 类，含校验位）            | ✅          |
| 密码生成器                      | ✅          |
| 二维码生成                      | ✅          |
| 文件 Base64                  | ✅          |
| 对称加密扩展（CBC/ECB）            | ✅ v0.13.0  |
| RSA 加解密/签名                 | ✅ v0.18.0  |
| 二维码识别                      | ✅ v0.22.0  |
| 文件批量校验清单                   | ✅ v0.8.3   |
| SM 系列国密                    | ✅ v0.71-0.75（SM3/SM4/SM2 已落地工具箱加密类）  |
| SQLite 数据库查看器（表格/行预览/表结构，只读守护）                                                                                       | 功能丰富性 | P2  | FlyEnv/Laragon DB 管理；macOS 自带 sqlite3 零依赖 | ✅ v0.29.0 |
| 服务自动恢复看护（opt-in：started 但进程死亡自动重启 + 时间线/通知）                                                                          | 操作性   | P2  | Laragon keep-alive 思路                     | ✅ v0.29.0 |
| .env 文件编辑器（KV 表格改值、密钥掩码、保留注释与顺序、自动备份）                                                                                | 功能丰富性 | P2  | Laravel Herd / 日常工作流                      | ✅ v0.30.0 |
| Homebrew 维护（outdated 一键升级、cleanup 预估与执行）                                                                             | 操作性   | P2  | FlyEnv 清理工具 / brew 生态                     | ✅ v0.30.0 |
| HTTP 请求测试器（方法/URL/头/体 → 状态/耗时/响应头/体，curl 子进程零依赖）                                                                     | 功能丰富性 | P2  | DevToys / Postman-lite                    | ✅ v0.31.0 |
| JWT 解码器（header/payload 可视化 + exp/iat 人性化，不验签提示）                                                                      | 功能丰富性 | P2  | DevToys / 日常工作流                           | ✅ v0.31.0 |
| 服务运行时长（信息 tab 显示 uptime，ps etimes 取最老进程）                                                                             | 操作性   | P2  | FlyEnv / 运维直觉                             | ✅ v0.32.0 |
| 工具箱搜索过滤（32 工具跨分类快速定位）                                                                                                | 操作性   | P2  | 工具数量增长的自管理                                | ✅ v0.32.0 |
| 文本 Diff（行级 LCS，统一视图着色 + 增删统计）                                                                                        | 功能丰富性 | P2  | DevToys / 日常工作流                           | ✅ v0.32.0 |
| 数据库表浏览（MySQL/MariaDB 只读：表列表/行预览/行数，TSV 转义还原）                                                                         | 功能丰富性 | P2  | FlyEnv DB 管理补全                            | ✅ v0.33.0 |
| PostgreSQL 表浏览补全（psql --csv + 迷你 CSV 解析，与 MySQL 同 UI）                                                                | 功能丰富性 | P2  | v0.33.0 显式尾巴                              | ✅ v0.34.0 |
| MCP 扩展：stackdeck_db_tables / stackdeck_db_rows（AI 直读数据库表结构/数据）                                                       | 功能丰富性 | P2  | MCP 生态协同                                  | ✅ v0.35.0 |
| Quick Look 快速预览（qlmanage，配置/日志行一键空格式预览）                                                                              | 操作性   | P3  | macOS 原生体验                                | ✅ v0.35.0 |
| 数据库表结构浏览（DESCRIBE/列信息 chips：类型/非空/主键，与 SQLite 查看器同风格）                                                                | 功能丰富性 | P2  | DB 浏览收官                                   | ✅ v0.36.0 |
| 总览页磁盘空间 tile（df -k 解析，用量百分比着色）                                                                                       | 界面美化  | P3  | 运维直觉                                      | ✅ v0.36.0 |
| cron 表达式构建器（5 字段模式化生成 + 实时语义预览 + 一键插入）                                                                               | 操作性   | P2  | DevToys / cron 新手                         | ✅ v0.37.0 |
| 表数据一键复制 CSV（数据库浏览 + SQLite 查看器）                                                                                      | 操作性   | P3  | 日常工作流                                     | ✅ v0.37.0 |
| JSON ⇄ YAML/TOML 互转（serde_json 中转，嵌套/数组往返单测）                                                                         | 功能丰富性 | P2  | DevToys 收官                                | ✅ v0.38.0 |
| 配置文件变更监听（notify 看护已知配置，外部改动入时间线，可开关）                                                                                 | 功能丰富性 | P2  | 独创：外部改动审计                                 | ✅ v0.39.0 |
| npm 全局包列表（npm ls -g 解析，环境分类）                                                                                         | 操作性   | P3  | 日常工作流                                     | ✅ v0.39.0 |
| 体检报告导出 Markdown（健康分+问题+建议，落盘 reports/ 并 Finder 直达）                                                                   | 操作性   | P3  | 日常工作流 / 团队分享                              | ✅ v0.40.0 |
| 看护目标清单展示（设置页显示监听中的文件数与前几项）                                                                                           | 操作性   | P3  | 透明度                                       | ✅ v0.40.0 |
| Composer 全局包列表（composer global show 解析，与 npm 卡同款）                                                                    | 操作性   | P3  | 对称补全                                      | ✅ v0.41.0 |
| 总览最近动态过滤（全部/服务/配置 chips，watch 事件增多后可用性）                                                                              | 界面美化  | P3  | 自管理                                       | ✅ v0.41.0 |
| ⌘K 面板接入全部工具子项 + 工具箱 URL 深链（?cat=&sub=）                                                                               | 操作性   | P2  | 工具数量增长后的可达性                               | ✅ v0.42.0 |
| 服务卡片自定义排序（settings.serviceOrder + 右键上移/下移，组内生效）                                                                      | 操作性   | P2  | FlyEnv 排序能力                               | ✅ v0.43.0 |
| 服务页搜索支持端口号（数字查询命中 ports）                                                                                             | 操作性   | P3  | 顺手                                        | ✅ v0.43.0 |
| 托盘菜单顺序跟随 serviceOrder（与服务页一致）                                                                                        | 操作性   | P3  | 一致性                                       | ✅ v0.44.0 |
| 静态目录分享服务（零依赖 Rust HTTP server，局域网 URL 一键启停）                                                                          | 功能丰富性 | P2  | 前端工作流独创                                   | ✅ v0.45.0 |
| HTTP Range 请求支持（206 断点/流媒体，手机访问大文件）                                                                                  | 功能丰富性 | P2  | 目录分享增强                                    | ✅ v0.46.0 |
| 分享 URL 二维码（手机扫码直达）                                                                                                   | 界面美化  | P3  | 目录分享增强                                    | ✅ v0.46.0 |
| 目录分享记住上次目录（settings.shareDir）                                                                                        | 操作性   | P3  | 连续性                                       | ✅ v0.47.0 |
| minio 运行时探测（从进程命令行解析实际数据/证书目录，脚本启动也能看到真实数据文件）                                                                        | 功能丰富性 | P2  | 用户脚本启动场景                                  | ✅ v0.48.0 |
| 服务自定义覆盖（每服务自定义端口/配置/日志，脚本启动实例全量纳管）                                                                                   | 功能丰富性 | P2  | 用户脚本启动场景                                  | ✅ v0.49.0 |
| 自定义覆盖按服务定制化字段 schema（minio 双端口/数据/证书目录……通用兜底），替换通用三段式                                                                | 功能丰富性 | P2  | 用户反馈细化                                    | ✅ v0.50.0 |
| 自定义端口联动（键值浏览/数据库管理优先用探活命中的端口，脚本端口无缝接管）                                                                               | 操作性   | P2  | 自定义覆盖闭环                                   | ✅ v0.51.0 |
| 端口行「自定义」标记（服务详情区分预设/自定义端口）                                                                                           | 界面美化  | P3  | 覆盖透明度                                     | ✅ v0.52.0 |
| MCP stackdeck_service_info（单服务完整详情，AI 诊断用）                                                                           | 功能丰富性 | P3  | MCP 生态                                    | ✅ v0.52.0 |
| 诊断新 checker：自定义覆盖路径不存在提醒 + 恢复默认排序                                                                                    | 操作性   | P3  | 覆盖闭环                                      | ✅ v0.53.0 |
| 数据库一键备份导出（mysqldump/pg_dump/sqlite3 .backup → 选目录落盘 + 事件时间线记录）                                                       | 功能丰富性 | P2  | Laragon/FlyEnv DB 管理 + 日常工作流              | ✅ v0.54.0 |
| 站点新增「反向代理」模式（nginx proxy_pass / caddy reverse_proxy / apache ProxyPass，含 websocket 升级头，复用既有站点管理 conf 落盘 + hosts 同步）  | 功能丰富性 | P2  | FlyEnv 站点工作流（对标 pretty URLs）              | ✅ v0.55.0 |
| 只读 SQL 查询执行器（MySQL/PostgreSQL/SQLite 统一，SELECT/SHOW/DESCRIBE/EXPLAIN 白名单 + INTO OUTFILE 封禁 + MCP stackdeck_db_query） | 功能丰富性 | P2  | DevToys/FlyEnv DB 管理进阶                    | ✅ v0.56.0 |
| 设置与站点导入导出（settings.json+sites.json 打包 JSON，重装/迁移一键搬家用）                                                               | 操作性   | P3  | 日常运维 / 重装迁移                               | ✅ v0.56.0 |
| 服务健康历史持久化（跨重启保留最近 N 轮采样，重启后条带不断档）                                                                                    | 界面美化  | P3  | 健康条带增强                                    | ✅ v0.57.0 |
| 诊断页自动体检报告列表（查看/定位最近 auto-checkup-*.md，自动体检 UI 入口）                                                                    | 操作性   | P3  | 自动体检闭环                                    | ✅ v0.57.0 |
| MCP stackdeck_diagnostics + stackdeck_service_logs（AI 体检直读 + 按服务读日志尾部；service_action 早已有之）                           | 功能丰富性 | P2  | MCP 生态闭环（诊断闭环）                            | ✅ v0.58.0 |
| 自动体检告警（健康分 < 90 或存在 error 时系统通知 + 事件时间线记录）                                                                           | 操作性   | P3  | 自动体检闭环                                    | ✅ v0.58.0 |
| 日志/文件查看器错误行高亮（ERROR/FATAL/panic 红、WARN 黄，工具箱与服务详情共用）                                                                 | 界面美化  | P3  | 运维直觉                                      | ✅ v0.58.0 |
| 总览页健康总览卡（全部服务健康条带一屏总览，有停机采样的服务标红置顶）                                                                                  | 界面美化  | P3  | 健康历史可视化闭环                                 | ✅ v0.59.0 |
| 运行中服务一键存为启动组（总览页「从运行中创建」预填成员）                                                                                        | 操作性   | P3  | 日常工作流                                     | ✅ v0.59.0 |
| 组启动跳过已运行成员（toggleGroup start 只拉起未运行服务，避免整组重启）                                                                        | 操作性   | P3  | 日常使用反馈                                    | ✅ v0.59.0 |
| 环境快照：brew bundle dump 每日自动导出 Brewfile 到 reports/（滚动 10 份，配合设置导出完成迁移闭环）                                               | 操作性   | P2  | 重装迁移 / brew 生态                            | ✅ v0.60.0 |
| 服务备注（settings.serviceNotes，详情信息 tab 编辑保存，记录端口用途等上下文）                                                                 | 操作性   | P3  | 日常工作流                                     | ✅ v0.60.0 |
| 事件时间线导出 CSV / 清空（总览最近动态卡操作，清空需确认）                                                                                    | 操作性   | P3  | 自管理                                       | ✅ v0.60.0 |
| Brewfile 环境变化检测（每日快照与上次 diff，formula/cask/tap 增减入事件时间线）                                                              | 操作性   | P3  | 环境快照闭环                                    | ✅ v0.61.0         |
| 诊断页健康分趋势（解析历史 auto-checkup 分数 + Sparkline 曲线）                                                                        | 界面美化  | P3  | 自动体检可视化                                   | ✅ v0.61.0         |
| 服务卡片备注标记（有备注的服务卡显示 📝，hover 预览内容）                                                                                    | 界面美化  | P3  | 服务备注闭环                                    | ✅ v0.61.0         |
| 命名风格转换器（camel/Pascal/snake/kebab/CONSTANT/Title 一键全形态 + 复制，纯前端） | 功能丰富性 | P3 | DevToys / 日常工作流 | ✅ v0.62.0 |
| URL 解析器（协议/主机/端口/路径/query 表格拆解 + 参数转 JSON + 重建，纯前端） | 功能丰富性 | P3 | DevToys / 日常调试 | ✅ v0.62.0 |
| 服务列表拖拽排序（替代右键上下移，复用站点拖拽模式） | 界面美化 | P3 | 操作直觉 | ✅ v0.62.0 |
| 诊断 checker：跨服务自定义端口冲突（同端口被多个服务登记 → warn，补覆盖闭环） | 操作性 | P3 | 覆盖闭环 | ✅ v0.63.0 |
| 服务卡片启动组徽标（所属启动组显示在卡片行，多组 +N） | 界面美化 | P3 | 启动组可视化 | ✅ v0.63.0 |
| 文本统计工具（字数/行数/字节/最长行/词频 Top5，file 分类纯前端） | 功能丰富性 | P3 | DevToys / 日常写作 | ✅ v0.63.0 |
| 诊断 checker：站点根目录不存在（enabled 站点 root 缺失 → warn，避免访问 403/404） | 操作性 | P3 | 站点体检 | ✅ v0.64.0 |
| MCP stackdeck_events（AI 读最近事件时间线，感知「刚才发生了什么」，第 28 工具） | 功能丰富性 | P3 | MCP 生态 | ✅ v0.64.0 |
| MCP stackdeck_brew_outdated（AI 列可升级 formula/cask，第 29 工具） | 功能丰富性 | P3 | MCP 生态 / brew 生态 | ✅ v0.65.0 |
| 服务详情所属组管理行（info tab 组 chips + 移出/加入组，与卡片徽标互补） | 操作性 | P3 | 启动组闭环 | ✅ v0.65.0 |
| 健康条带时间提示（cell title 估算采样时间 + 窗口分钟数标注） | 界面美化 | P3 | 健康可视化打磨 | ✅ v0.65.0 |
| MCP stackdeck_db_backup（AI 一键备份库到 backups/ 自动命名，第 30 工具） | 功能丰富性 | P3 | MCP 生态 / DB 闭环 | ✅ v0.66.0 |
| 诊断 checker：服务日志过大（>500MB → info 建议清理，日志路径取自 catalog） | 操作性 | P3 | 运维直觉 | ✅ v0.66.0 |
| 文本统计增强：行排序升/降/去重（sort -u 便捷替代） | 功能丰富性 | P3 | 日常文本处理 | ✅ v0.66.0 |
| 备份文件管理（backups/ 列表：大小/时间/Finder 直达/删除，MCP 自动命名闭环） | 操作性 | P3 | 备份闭环 | ✅ v0.67.0 |
| MCP stackdeck_sqlite_backup（dest 省略自动命名 backups/，第 31 工具） | 功能丰富性 | P3 | MCP 生态 / DB 闭环 | ✅ v0.67.0 |
| 服务右键复制启动命令（brew services start <formula>） | 操作性 | P3 | 日常工作流 | ✅ v0.67.0 |
| IP/CIDR 计算器（网络/广播/可用范围/主机数，network 分类纯前端） | 功能丰富性 | P3 | DevToys / 网络调试 | ✅ v0.68.0 |
| 诊断 checker：备份目录体积（backups/ 总量 >1GB → info 建议清理） | 操作性 | P3 | 备份闭环 | ✅ v0.68.0 |
| README 同步本批能力（MCP 31 工具/备份管理/自动体检/组导出脚本） | 文档 | P3 | 文档一致性 | ✅ v0.68.0 |
| MCP stackdeck_backups_list（AI 列备份文件，第 32 工具，与备份工具族闭环） | 功能丰富性 | P3 | MCP 生态 | ✅ v0.69.0 |
| 诊断 checker：登记端口归属未知（自定义端口在监听但归属进程未知 → info 提示确认） | 操作性 | P3 | 覆盖闭环 | ✅ v0.69.0 |
| 组成员启动顺序编号（组卡成员行前 1..n 序号，与自动启动顺序一致） | 界面美化 | P3 | 启动组可视化 | ✅ v0.69.0 |
| 健康条带导出 CSV（服务详情健康历史行 ⤓，时间戳/服务/状态三列） | 操作性 | P3 | 健康可视化闭环 | ✅ v0.70.0 |
| 诊断 checker：reports/ 目录体积（自动体检+手动报告累积 >50MB → info） | 操作性 | P3 | 报告管理 | ✅ v0.70.0 |
| 端口页监听列表导出 CSV（page-head ⤓，复制端口/PID/进程） | 操作性 | P3 | 日常运维 | ✅ v0.70.0 |
| 启动组导出 shell 脚本（组卡按钮生成 brew services 启动脚本 + 复制） | 操作性 | P3 | 服务器迁移/脚本化 | ✅ v0.64.0 |
| 服务健康历史条带（最近 N 轮探活着色展示于详情卡，脚本实例同样生效）                                                                                  | 界面美化  | P3  | 运维直觉                                      | ✅ v0.54.0 |
| 诊断定时自动体检（每日 run_checks 落盘 reports/，滚动保留最近 10 份）                                                                      | 操作性   | P3  | 透明度 / 团队分享                                | ✅ v0.55.0 |
| KitBox 模块                  | 状态         |
| JSON 字段加解密 / 报文格式 / Jasypt | ✂ v0.76.0 复核关闭（Jasypt 已独立实现于工具箱；JSON 字段加密可用 AES 卡+复制替代；报文格式场景窄） |
| 密钥库                        | ✂ 按需求不做    |

> 方向：①不深耕 PHP/本机站点工作流；②激活 Jasypt/SM 国密；③接入更多服务（RustFS 等对象存储）；④工具箱布局重构（卡片小、空间浪费）；⑤Windows 适配立项。未否决的既有闭环条目（Brewfile 恢复/查询历史/webhook 等）并入 E 批延续。
> （空批）

### A 批：工具箱布局重构（P2，体感优先）
> ✅ **本批全部完成（3 项）**——明细见 git 历史（v0.71.0~0.75.0 ）。

### B 批：新服务接入（P2）
> ✅ **本批全部完成（4 项）**——明细见 git 历史（v0.71.0~0.76.0 ）。

### C 批：加密工具补全（P2，用户点名激活暂缓项）
> ✅ **本批全部完成（4 项）**——明细见 git 历史（v0.71.0~0.78.0（）。

### D 批：Windows 适配（P1 立项，分阶段推进）
> ✅ **本批全部完成（4 项）**——明细见 git 历史（至 v0.80.0）。

### F 批：自主规划（E/D 批收口后，对标补位 + 工作流独创）
> ✅ **本批全部完成（35 项）**——明细见 git 历史（至 v0.99.0）。

### E 批：既有闭环延续（未否决项，穿插实施）
> ✅ **本批全部完成（6 项）**——明细见 git 历史（至 v0.74.0）。

### G 批：1.0 后迭代（新方向，按优先级滚动）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| 首次启动向导：无 settings.json 时引导卡（语言/主题选择 + brew 检测状态 + 核心功能导览） | 界面美化 | P2 | ROADMAP v1.0 项 | ✅ 1.0.1 |
| 编辑器语法着色：nginx/ini/yaml 关键字轻量着色（overlay 层，纯前端零依赖） | 界面美化 | P3 | F32 延伸 | ✅ 1.0.2 |
| 自动更新（tauri-plugin-updater + 签名 + releases JSON） | 操作性 | P2 | ROADMAP v0.9 项（依赖 remote 建立） | ☐ |
| 文档站（VitePress，对标 docs.flyenv.com） | 文档 | P3 | ROADMAP v1.0 项 | ✅ 1.0.3 |
| 服务健康自愈报告月度导出（Markdown 落盘 reports/） | 操作性 | P3 | F36 延伸 | ✅ 1.0.2 |
| 系统负载趋势线：MetricsSample 加 load1（serde default 兼容旧数据）+ 总览第三条 Sparkline（跨重启连续） | 界面美化 | P3 | 自主规划 | ✅ 1.0.4 |
| 站点日志直达：nginx vhost 模板加 access/error_log 行（per-domain）+ 站点右键「错误/访问日志」FileViewer | 功能丰富性 | P3 | 自主规划（排障） | ✅ 1.0.5 |
| Crontab 下次触发列：每行表达式 cron_next 批量计算（复用 cron_expr，失败显示 —） | 操作性 | P3 | 自主规划 | ✅ 1.0.5 |
| 项目框架识别徽章：package.json / composer.json 推断框架（Next/Nuxt/Vue/React/Svelte/Tauri/Laravel 等，deps 优先级）+ Projects 卡徽章 + MCP projects 自动携带 | 功能丰富性 | P3 | 自主规划（G8） | ✅ 1.0.6 |

### H 批：1.0.6 后迭代（自主规划，按优先级滚动）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| Docker Compose 项目级操作：restart/stop/up -d（-f ConfigFiles + -p 项目名，动词白名单 + 名称守卫）+ Compose 项目行按钮组 + MCP stackdeck_compose_action | 功能丰富性 | P2 | 自主规划（F20/F22 延伸，对标 FlyEnv Docker 管理） | ✅ 1.0.7 |
| 站点批量探活：站点页头「全部探活」逐站 probe_port + 汇总 toast（X 正常 · Y 失败） | 操作性 | P3 | 自主规划（排障工作流） | ✅ 1.0.7 |
| Compose 项目日志：compose -p -f logs --tail + 项目行「日志」按钮（复用日志展示区）+ MCP stackdeck_compose_logs | 功能丰富性 | P3 | 自主规划（H1 延伸） | ✅ 1.0.8 |
| 诊断检查器 docker_daemon：CLI 已装但 daemon 未运行时 info 提示（Compose 管理不可用） | 操作性 | P3 | 自主规划（H1 配套） | ✅ 1.0.8 |
| 站点搜索过滤：页头搜索框按域名/路径过滤 + 无匹配空态 | 操作性 | P3 | 自主规划（Ports/Services 对齐） | ✅ 1.0.8 |
| 诊断检查器 crontab 语法：逐行 parse_cron 校验 5 段表达式，非法行 warn（复用 cron_expr） | 操作性 | P3 | 自主规划（F1 延伸） | ✅ 1.0.9 |
| 项目框架过滤：Projects 页框架 chips 一键过滤（G8 延伸） | 界面美化 | P3 | 自主规划（G8 延伸） | ✅ 1.0.9 |
| Redis 键空间统计：info keyspace/memory 解析（db 键数/过期数/内存）+ 键值浏览 tab 统计行 | 功能丰富性 | P3 | 自主规划（对标 FlyEnv Redis 客户端） | ✅ 1.1.0 |
| 文档站 1.0.x 补录：向导/站点独立日志/批量探活/搜索/Compose 操作/新检查器写入 docs | 文档 | P3 | 自主规划（文档跟进） | ✅ 1.1.0 |
| Webhook 测试发送：通知卡「发送测试」按钮即时验证 URL/格式（webhook_test 命令） | 操作性 | P3 | 自主规划（排障） | ✅ 1.1.1 |
| 网络吞吐趋势：netstat -ib 接口去重解析 + MetricsSample net_rx/net_tx（KB/s）+ 总览第 4 tile ↓↑ 读数 + 30s 回读 | 界面美化 | P3 | 自主规划（G6 延伸） | ✅ 1.1.1 |
| crontab 保存前快照 + 一键回滚：保存前自动快照（保留 5 份，恢复前当前内容先快照）+ 页头快照下拉/恢复按钮 | 操作性 | P3 | 自主规划（F1 延伸，配置安全网） | ✅ 1.1.2 |
| 端口关注变化 webhook 外送：notify_custom 通用推送命令 + portWatch 状态变化联动外送 | 操作性 | P3 | 自主规划（告警统一渠道） | ✅ 1.1.2 |
| Hosts 搜索过滤：页头搜索框按 IP/主机名/备注过滤行（v-show 保编辑索引），无匹配提示 | 操作性 | P3 | 自主规划（Sites/Ports 对齐） | ✅ 1.1.3 |
| 站点克隆：右键「克隆」复制 root/模板/端口/服务器到新站点弹窗（域名留空强制填写，保存生成新 id） | 操作性 | P3 | 自主规划（多环境站点工作流） | ✅ 1.1.3 |
| JSON → TypeScript 接口生成：粘贴 JSON 实时出 interface（嵌套展开/同形合并/混合 union，纯前端 + 6 vitest） | 功能丰富性 | P3 | 自主规划（DevToys 对标） | ✅ 1.1.4 |
| 数据库表名搜索：浏览视图 >8 张表时显示过滤输入框 | 操作性 | P3 | 自主规划（大库工作流） | ✅ 1.1.4 |
| Docker 容器详情 Modal：docker inspect 解析（端口映射/挂载/重启策略/网络/启动时间）+ 容器行「详情」按钮 | 功能丰富性 | P3 | 自主规划（H1 配套，Docker 管理闭环） | ✅ 1.1.5 |
| 事件时间线相对时间：「刚刚 / N 分钟前 / N 小时前 / N 天前」（>7 天回退完整时间，tooltip 绝对时间） | 界面美化 | P3 | 自主规划（时间线可读性） | ✅ 1.1.5 |
| 检查器 19 站点首页文件缺失：root 存在但无 index.html/htm/php → info（nginx autoindex 默认关，403 风险） | 操作性 | P3 | 自主规划（site_roots 延伸） | ✅ 1.1.6 |
| 日志查看器跳到底部 + 过滤匹配计数（N/M 行 tag） | 界面美化 | P3 | 自主规划（排障体验） | ✅ 1.1.6 |
| 站点批量启用/停用：页头按钮 confirm 后循环单站 toggle（conf/Hosts 随之同步），汇总 toast | 操作性 | P3 | 自主规划（H2 对齐） | ✅ 1.1.7 |
| WCAG 对比度检查器：前景/背景实时判定 AA/AAA（正文/大字号阈值）+ 预览样例（纯前端 + 6 vitest） | 功能丰富性 | P3 | 自主规划（DevToys 对标） | ✅ 1.1.7 |
| 设置页存储占用卡：数据目录一级条目体积（目录递归）+ 合计 + 刷新（storage_usage 命令） | 操作性 | P3 | 自主规划（数据治理） | ✅ 1.1.8 |
| Compose 项目容器「详情」按钮（复用 inspect Modal）+ Redis 键空间行点击切库 | 操作性 | P3 | 自主规划（H18/R159 延伸） | ✅ 1.1.8 |
| 端口表头排序：端口/进程/PID 三列点击切换升/降序（▲▼ 指示，未排序保持关注置顶） | 操作性 | P3 | 自主规划（对齐系统监控） | ✅ 1.1.9 |
| docs 补录 1.1.x：容器详情/JSON→TS/对比度/批量启停/克隆/检查器 19/Redis 统计入文档 | 文档 | P3 | 自主规划（文档跟进） | ✅ 1.1.9 |
| 站点快速启停：右键「启用/停用」+ 卡片 ON/OFF 徽章点击切换（免进编辑弹窗） | 操作性 | P3 | 自主规划（v1.2.0） | ✅ 1.2.0 |

### J 批：1.2.2 后迭代（自主规划，按优先级滚动）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| 项目收藏置顶：settings.pinnedProjects + Projects 页 ★ 置顶排序 | 操作性 | P3 | 自主规划 | ✅ 1.2.3 |
| 文本统计工具修活：原 tools.st* 死键补注册表+组件（含词频 Top5/去重，原设计功能全实现） | 功能丰富性 | P3 | 自主规划（历史死键修活） | ✅ 1.2.3 |
| crontab 保存前语法警告：crontab_validate 校验非法行（confirm 列行号，仍允许保存） | 操作性 | P3 | 自主规划（J1 延伸） | ✅ 1.2.4 |
| 项目搜索：名称/路径过滤（与框架 chips 叠加）+ 无匹配态 | 操作性 | P3 | 自主规划（Sites 对齐） | ✅ 1.2.4 |
| Docker 页 daemon 未运行提示条（docker_daemon_status + 诊断检查器共用 daemon_ok） | 界面美化 | P3 | 自主规划（H4 配套） | ✅ 1.2.5 |
| 数据库浏览每页行数选择（20/50/100，切换回第 1 页） | 操作性 | P3 | 自主规划（大表工作流） | ✅ 1.2.5 |
| 事件时间线自动刷新开关（10s 轮询，localStorage 记忆）+ 端口右键「复制 kill -9 命令」 | 操作性 | P3 | 自主规划（排障体验） | ✅ 1.2.6 |
| 快捷复制三件：服务右键复制 Web 地址、站点右键复制路径/站点 URL、项目右键复制路径 | 操作性 | P3 | 自主规划（日常微工作流） | ✅ 1.2.7 |
| Hosts 方案从剪贴板导入（自动命名 import-时分秒，与导出对称闭环）+ node 项目启动前依赖缺失提醒 | 操作性 | P3 | 自主规划（J 批收尾） | ✅ 1.2.8 |

### K 批：1.2.8 后迭代（自主规划，按优先级滚动）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| 站点 SSL 徽章点击重签（confirm 后 mkcert 覆盖生成）+ 站点页头 nginx 语法检查按钮 + 端口「只看关注」过滤 | 操作性 | P3 | 自主规划 | ✅ 1.2.9 |
| Docker 容器日志跟随（2s 轮询+滚底）+ 站点 proxy 端口快速预设（Nuxt/Vite/Java）+ 数据库浏览行过滤 | 操作性 | P3 | 自主规划 | ✅ 1.3.0 |
| 周一自动生成健康周报（体检线程顺带，6 天 mtime 判重）+ 健康卡「重启停机」一键（confirm 后逐个 restart） | 操作性 | P3 | 自主规划（L4 闭环） | ✅ 1.3.4 |
| 访问日志分析行数选择（500/1k/3k/5k 即时重析）+ nginx conf 保存后 toast action 一键 reload | 操作性 | P3 | 自主规划（L3/配置闭环） | ✅ 1.3.5 |
| crontab 快照与当前 diff 预览（复用 text_diff）+ 访问日志 Top 统计导出 CSV | 操作性 | P3 | 自主规划（L 批收口） | ✅ 1.4.0 |

### M 批：1.4.0 后迭代（自主规划，按优先级滚动）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| 一键支持诊断包：体检+系统信息+服务状态+运行中服务日志尾 → 单个 Markdown 落盘（reports 可从列表查看） | 操作性 | P2 | 自主规划（排障/求助工作流） | ✅ 1.4.1 |
| 体检新增「SSL 证书临期/已过期」检查项（复用 certs -checkend 判定，过期=error/30 天内=warn，一键重签修复） | 操作性 | P2 | 自主规划（M1 证书盲区补齐） | ✅ 1.4.2 |
| 开发缓存清理工具：npm/pnpm/yarn/pip/composer 缓存大小扫描 + 逐项/全部一键清理（官方命令，未装跳过） | 功能丰富性 | P3 | 自主规划（对标 DevToys/FlyEnv 空间清理） | ✅ 1.4.2 |
| 诊断包附加 SSL 证书状态段（域名/到期/状态一览，排障材料闭环） | 操作性 | P3 | 自主规划（M1+M2 闭环） | ✅ 1.4.3 |
| Crontab 框架调度模板：Laravel schedule:run / WordPress wp-cron 一键插入 | 操作性 | P3 | 自主规划 | ✅ 1.4.3 |
| PHP 运行参数调优：memory_limit/upload/超时白名单键 → 托管 conf.d/stackdeck-tuning.ini（值校验，绝不改用户 php.ini） | 功能丰富性 | P2 | 自主规划（对标 FlyEnv PHP 调参） | ✅ 1.4.3 |
| 服务日志错误关键字告警：60s 轮询运行中服务日志尾，ERROR/FATAL/panic 等命中 → 事件时间线 + webhook 外送（10 分钟去抖，首见建基线） | 功能丰富性 | P2 | 自主规划（独创，补被动体检盲区） | ✅ 1.4.4 |
| 数据库连接健康探测：mysqladmin/pg_isready 单击探测 + 延迟毫秒显示（数据库管理页状态芯片） | 功能丰富性 | P3 | 自主规划 | ✅ 1.4.4 |
| ⌘K 快捷动作扩展：一键生成支持诊断包（跳体检页） | 操作性 | P3 | 自主规划（M1 入口补齐） | ✅ 1.4.5 |
| 诊断包附加「最近事件」段（events 时间线尾 10 条，排障上下文） | 操作性 | P3 | 自主规划（M1 材料闭环） | ✅ 1.4.5 |
| 体检新增「非回环监听」提示：通配地址（*:N/0.0.0.0/[::]）监听的托管服务端口 → info 级安全提示 | 操作性 | P3 | 自主规划（安全维度） | ✅ 1.4.5 |
| 数据库定时备份：mysql --all-databases / pg_dumpall 全实例导出 → backups/db/，应用内到点调度（当日 marker 防重）+ 按保留份数清理 + 立即备份按钮 | 功能丰富性 | P2 | 自主规划（Laragon 式数据安全网） | ✅ 1.4.6 |
| 诊断包另存为：生成内容直接写入用户选择路径（saveFileDialog） | 操作性 | P3 | 自主规划（求助工作流） | ✅ 1.4.6 |
| 备份一键恢复：db_backup_list 行内「恢复」→ mysql stdin / psql -f 回灌（路径限定 backups/ + 双重确认 + 事件记录） | 功能丰富性 | P2 | 自主规划（备份闭环缺恢复半边） | ✅ 1.4.7 |
| 定时备份失败 webhook 告警（tick 内 notify_async，与 M7 告警同通道） | 操作性 | P3 | 自主规划（备份可靠性） | ✅ 1.4.7 |
| Laragon 式快速建站：项目页一键 Laravel（composer create-project）/ WordPress（wp core download）/ PHP 静态页骨架 | 功能丰富性 | P2 | 自主规划（对标 Laragon Quick create） | ✅ 1.4.8 |
| 项目行右键「在终端打开」（open -a Terminal） | 操作性 | P3 | 自主规划 | ✅ 1.4.8 |
| 快速建站后一键注册本地站点（save_site 复用：name.test 域名 + hosts 同步 + 模板匹配 wp/laravel） | 操作性 | P2 | 自主规划（M16→站点闭环） | ✅ 1.4.9 |
| 事件时间线一键复制 Markdown 表格（剪贴板，粘进周报/工单即用） | 操作性 | P3 | 自主规划 | ✅ 1.4.9 |

### F 批：用户反馈修复与打磨（2026-11-04，逐条来自用户）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| F1 总览「最近动态」最多展示 4 条（超出显示 +N） | 界面美化 | P1 | 用户反馈 | ✅ 1.5.0 |
| F2 网络速率/图表常显无数据：前端每 5s net_sample 差分实时计算，图表改画速率历史（不再依赖 60s 落盘采样） | 功能丰富性 | P1 | 用户反馈 | ✅ 1.5.0 |
| F3 工具箱整合试点：加密面板分区（哈希/HMAC/对称/非对称/密钥口令生成），对称加密下拉切换 GCM/CBC/ECB + 密钥 IV 生成；其余分类后续照此模式整理，不强行合并 | 界面美化 | P1 | 用户反馈 | ✅ 1.5.0 |
| F4 环境变量页关键 shell 文件（.zshrc/.zprofile/.bash_profile）一键查看 | 功能丰富性 | P1 | 用户反馈 | ✅ 1.5.0 |
| F5 设置页分类整理：通用只留外观/看护/通知；存储/迁移/快照/数据工具/MCP 归数据 tab；通用内嵌 about 卡与关于 tab 去重 | 界面美化 | P1 | 用户反馈 | ✅ 1.5.0 |
| F6 应用图标与 logo 美化（StackDeck 层叠卡片意象重绘 + 全尺寸重生成） | 界面美化 | P2 | 用户反馈 | ✅ 1.5.0 |
| F7 编码类整合 6→3：编解码器（Base64/Hex/URL）+ JSON 工具（转义/格式化）+ 文本统计 | 界面美化 | P1 | 用户反馈（F3 模式延续） | ✅ 1.5.1 |
| F8 生成器类整合 4→3：ID 生成（UUID/雪花）+ 假数据 + 二维码 | 界面美化 | P1 | 用户反馈（F3 模式延续） | ✅ 1.5.1 |
| F9 转换类整合 8→6：颜色工具（取色转换+对比度）+ JSON 转换（YAML/TS）合一，时间戳/进制/Cron/命名风格保持独立 | 界面美化 | P1 | 用户反馈（F3 模式延续） | ✅ 1.5.1 |
| F10 网络类整合 8→5：网络诊断（ping/DNS/通配解析）+ 解析计算（URL/IP）+ HTTP/代理/Mock 独立 | 界面美化 | P1 | 用户反馈（F3 模式延续） | ✅ 1.5.2 |
| F11 文件类整合 10→8：文件哈希/编码合一；修正 textStats 在编码类与文件类双注册的重复 | 界面美化 | P1 | 用户反馈（F3 模式延续） | ✅ 1.5.2 |
| M20 Mongo 定时备份：mongodump --archive 全实例导出纳入 db_backup 调度（.archive 后缀 + 清理兼容） | 功能丰富性 | P3 | 自主规划（备份覆盖面） | ✅ 1.5.3 |
| M21 快速建站注册后自动探活（probe_port http → toast 站点状态） | 操作性 | P3 | 自主规划（M18 闭环） | ✅ 1.5.3 |
| M22 端口页服务归属徽标：托管服务端口行显示服务名 tag | 界面美化 | P3 | 自主规划 | ✅ 1.5.3 |
| M23 Mongo 恢复：mongorestore --archive --drop 纳入备份恢复（双确认复用） | 功能丰富性 | P3 | 自主规划（M20 闭环） | ✅ 1.5.4 |
| M24 备份列表行 SHA-256 校验和一键复制 | 操作性 | P3 | 自主规划（备份可信度） | ✅ 1.5.4 |
| M25 文件查看器过滤常显 + ⚡错误行快筛 | 界面美化 | P3 | 自主规划 | ✅ 1.5.4 |
| M26 服务启动失败自动附最近日志尾（10 行拼进错误消息，排障免翻页） | 操作性 | P2 | 自主规划 | ✅ 1.5.5 |
| M27 端口页「只看托管」过滤（与 ⭐ 关注并列） | 界面美化 | P3 | 自主规划（M22 延续） | ✅ 1.5.5 |
| M28 端口右键「浏览器打开 http://localhost:N」（HTTP 服务即点即测） | 操作性 | P3 | 自主规划 | ✅ 1.5.5 |
| M29 诊断包附加「服务覆盖配置摘要」（配置漂移可见，排障材料） | 操作性 | P3 | 自主规划 | ✅ 1.5.6 |
| M30 服务详情资源历史导出 CSV（res_metrics 全量落盘数据，perf 报告用） | 操作性 | P3 | 自主规划 | ✅ 1.5.6 |
| M31 备份计划「上次执行日期」显示（.db-backup-last marker 读取） | 操作性 | P3 | 自主规划 | ✅ 1.5.7 |
| M32 健康周报纳入备份统计（近 7 天 db-backup 事件 成功/失败 计数段） | 功能丰富性 | P3 | 自主规划 | ✅ 1.5.7 |
| M33 诊断包「最近事件」段补来源列 | 操作性 | P3 | 自主规划 | ✅ 1.5.7 |
| M34 健康周报纳入证书状态段（总数/临期/过期计数） | 功能丰富性 | P3 | 自主规划 | ✅ 1.5.8 |
| M35 总览显示系统运行时长（kern.boottime → 天/时） | 界面美化 | P3 | 自主规划 | ✅ 1.5.8 |
| M36 环境页快捷查看纳入 /etc/hosts、/etc/resolv.conf（DNS 排查场景） | 操作性 | P3 | 自主规划 | ✅ 1.5.9 |
| M37 ⌘K 新动作「生成健康周报」（对称 M9 诊断包动作） | 操作性 | P3 | 自主规划 | ✅ 1.5.9 |
| M38 快速建站 ThinkPHP 模板（composer topthink/think；站点注册映射 thinkphp） | 功能丰富性 | P3 | 自主规划（站点模板对齐） | ✅ 1.5.10 |
| M39 端口页排序持久化（localStorage） | 界面美化 | P3 | 自主规划 | ✅ 1.5.10 |
| M40 定时备份行「Finder 显示」按钮（与手动备份列表对称） | 操作性 | P3 | 自主规划 | ✅ 1.5.10 |
| M41 快速建站 CodeIgniter 模板（composer codeigniter4/appstarter） | 功能丰富性 | P3 | 自主规划（模板矩阵补全） | ✅ 1.5.11 |
| M42 Hosts 方案切换前 diff 预览（行内「对比」→ text_diff 弹窗，复用 Crontab 样式） | 操作性 | P3 | 自主规划（误切换防线） | ✅ 1.5.11 |
| M45 首次启动引导向导（ROADMAP v1.0 项）：brew 检测 → 推荐服务启动 → 默认启动组；onboarded 字段新装 false/老用户 serde 默认 true | 功能丰富性 | P2 | ROADMAP v1.0（最后可做项） | ✅ 1.6.0 |
| M46 数据迁移包补全 projects（bundle 版本 1→2，serde default 兼容旧文件导入） | 功能丰富性 | P2 | 自主规划（迁移完整性） | ✅ 1.6.1 |
| M47 迁移包纳入 Hosts 方案（hosts_profiles: name+content，serde default 兼容） | 功能丰富性 | P3 | 自主规划（迁移完整性收尾） | ✅ 1.6.2 |
| M48 服务页状态筛选（全部/运行中/已停止） | 界面美化 | P3 | 自主规划 | ✅ 1.6.2 |
| M49 数据导入后就地刷新服务目录（services.load，免重启生效补全） | 操作性 | P3 | 自主规划 | ✅ 1.6.3 |
| M51 ⌘K 项目条目：运行中→停止、未运行→启动 dev server（懒加载 get_projects） | 操作性 | P3 | 自主规划（对称服务/站点条目） | ✅ 1.6.3 |
| M52 备份卡显示「下次执行」预览（今天/明天 + 时点） | 界面美化 | P3 | 自主规划（M31 延续） | ✅ 1.6.4 |
| M53 向导步骤 2「全选/清空」快捷按钮 | 界面美化 | P3 | 自主规划 | ✅ 1.6.4 |
| M54 端口排序三态循环（升→降→清除回扫描序） | 界面美化 | P3 | 自主规划 | ✅ 1.6.4 |
| M55 健康分趋势导出 CSV（趋势图旁 ⤓） | 操作性 | P3 | 自主规划 | ✅ 1.6.5 |
| M56 mock.ts 重复 case 清理（cron_describe_expr/cron_next_times 双写，vite 告警） | 操作性 | P3 | 自主规划（技术债） | ✅ 1.6.5 |
| M57 事件筛选加「告警」类（log-alert + db-backup 失败一屏可见） | 界面美化 | P3 | 自主规划 | ✅ 1.6.5 |
| M58 体检问题清单 severity 筛选 chips（全部/错误/警告/信息） | 界面美化 | P3 | 自主规划 | ✅ 1.6.6 |
| M59 端口 CSV 导出跟随筛选与排序（原为全量无视筛选） | 操作性 | P3 | 自主规划（行为修正） | ✅ 1.6.6 |
| M60 备份卡「超出保留 N 个」预览计数（到点自动清理可见化） | 界面美化 | P3 | 自主规划 | ✅ 1.6.7 |
| M61 服务行 watchdog 徽标（🛡 = 已开自动重启守护） | 界面美化 | P3 | 自主规划 | ✅ 1.6.7 |
| M62 工具箱导航重构：左栏去掉二级菜单，组面板内二级 tab 化；修复组键缺映射（regex/proxy/mockServer 等 13 卡恒不显示）+ 卡片级 sub 深链 | 界面美化 | P1 | 用户反馈 | ✅ 1.7.0 |
| M63 组内二级 tab 全覆盖（hashHmac=哈希/HMAC/SM3、codec、jsonTools、asymmetric、keygen、jasypt、ids、netDiag、parseCalc、fileConv） | 界面美化 | P1 | 用户反馈 | ✅ 1.7.0 |
| M64 对称加密细配置：密钥长度 AES-128/192/256、密钥编码 hex/base64、密文编码 base64/hex、PKCS7 填充徽标、🎲 按位数生成 | 界面美化 | P1 | 用户反馈 | ✅ 1.7.0 |
| M65 JWT 签发器：HS256/384/512 签发（iat/exp 自动注入）+ 签发即回验解码往返 | 功能丰富性 | P2 | 自主规划（对标 DevToys） | ✅ 1.8.0 |
| M66 HTML 片段实时预览（iframe sandbox 禁脚本安全渲染，邮件模板/富文本调试） | 功能丰富性 | P2 | 自主规划（对标 DevToys/日常邮件模板工作流） | ✅ 1.8.0 |
| M67 项目卡片 git 状态徽标：分支 + 未提交变更数（projects_git_status 批量） | 功能丰富性 | P2 | 自主规划（日常工作流） | ✅ 1.8.0 |
| M68 点叉后 Dock 图标点击无反应：CloseRequested 藏窗（既有）+ RunEvent::Reopen 处理（show+focus） | 操作性 | P1 | 用户反馈 | ✅ 1.8.1 |
| M69 窗口无法拖拽：根因 core:window:default 不含 allow-start-dragging（v0.17.0 换 startDragging API 后被 ACL 静默拒绝）→ capabilities 显式授权 + main 区顶部全宽拖拽带 | 操作性 | P1 | 用户反馈 | ✅ 1.8.1 |
| M71 DB 浏览器表数据落盘导出 CSV/JSON（reports/ + reveal，导出当前分页） | 操作性 | P2 | 自主规划（日常取数工作流） | ✅ 1.9.0 |
| M72 体检一键批量修复安全项（restart/start-php/sync-hosts/regen-cert 幂等循环，完成后自动重跑体检） | 操作性 | P2 | 自主规划（逐条点修太繁琐） | ✅ 1.9.0 |


| M74 服务详情进程资源徽标：CPU% + 内存 MB（pgrep -x + ps，批量命令） | 界面美化 | P2 | 自主规划（监控增强） | ✅ 1.10.0 |
| M75 服务列表行内 CPU 迷你徽标（复用 service_stats 批量，运行状态变化自动刷新） | 界面美化 | P2 | 自主规划（M74 延伸） | ✅ 1.11.0 |
| M76 项目卡片运行时长实时显示（● 运行中 · PID · 1h 23m，30s tick） | 界面美化 | P2 | 自主规划（日常工作流） | ✅ 1.11.0 |
| M78 检查器忽略项：单条忽略 + 已忽略计数与一键恢复（settings.checkupMutedIds 持久化，同 id 不再打扰） | 操作性 | P2 | 自主规划（体检降噪） | ✅ 1.12.0 |
| M79 体检新增服务升级检查：brew outdated ∩ catalog → warn + 单条修复（brew upgrade），不纳入批量 | 功能丰富性 | P2 | 自主规划（服务版本跟进） | ✅ 1.12.0 |
| M80 设置页搜索：关键词匹配卡片名 → 命中 chip 点击直达对应 tab | 操作性 | P2 | 自主规划（设置项日益增多） | ✅ 1.13.0 |
| M81 体检忽略项管理弹层：已忽略 id 列表 + 单条恢复（替代一键全恢复） | 操作性 | P2 | 自主规划（M78 增强） | ✅ 1.13.0 |
| M82 桌面系统通知：tauri-plugin-notification 替换失效的 web Notification（WKWebView 无该 API）——watchdog 恢复/体检告警点位 + 设置开关 | 功能丰富性 | P2 | 自主规划（修隐性失效） | ✅ 1.14.0 |
| M83 体检问题清单 CSV 导出（id/severity/title/fixId → reports/，复用 M71 落盘通道） | 操作性 | P2 | 自主规划（归档需求） | ✅ 1.14.0 |
| M84 导出文件管理卡：reports/ 全部导出文件列表 + Finder 定位 + 单条删除/一键清空（路径校验防任意删除） | 操作性 | P2 | 自主规划（导出散落多处需统一管理） | ✅ 1.15.0 |
| M85 失败事件桌面通知：最近动态新增 ok=false 事件（备份失败/看护失败/服务异常）→ desktop_notify（首轮跳过防历史打扰） | 功能丰富性 | P2 | 自主规划（M82 联动） | ✅ 1.15.0 |
| M86 服务日志导出：logs 工具行 ⬇ 当前 tail 内容 → reports/log-<svc>-*.txt（export 命令加 prefix 参数与 txt 类型） | 操作性 | P2 | 自主规划（日志归档） | ✅ 1.16.0 |
| M87 Ports 行右键「复制 URL」（http://localhost:{port} 一键复制） | 操作性 | P3 | 自主规划（联调高频） | ✅ 1.16.0 |
| M88 监听地址安全徽标：addr 为通配/0.0.0.0/:: 的端口 ⚠ 提示（局域网可达） | 界面美化 | P2 | 自主规划（安全提醒） | ✅ 1.17.0 |
| M89 总览健康分卡：最新体检分数 + 趋势次数 + 一键去体检 | 界面美化 | P2 | 自主规划（健康分前置） | ✅ 1.17.0 |
| M90 批量修复执行进度：⚡ 按钮实时显示 n/m（bulkProgress） | 界面美化 | P3 | 自主规划（M72 反馈增强） | ✅ 1.17.0 |
| M92 批量修复完成桌面通知：fixAllSafe 结束后 desktop_notify（长任务完成提醒） | 功能丰富性 | P3 | 自主规划（M82 闭环） | ✅ 1.18.0 |
| M93 通知测试按钮：Settings 通知卡「发送测试通知」（force 参数绕过开关，验证链路） | 操作性 | P2 | 自主规划（M82 验证入口） | ✅ 1.18.0 |
| M94 项目右键「复制启动命令」（p.command，联调粘终端） | 操作性 | P3 | 自主规划（复制细节补齐） | ✅ 1.19.0 |
| M95 体检行右键菜单：复制 ID / 复制详情 | 操作性 | P3 | 自主规划（复制细节补齐） | ✅ 1.19.0 |
| M96 服务详情端口 tag 点击复制端口号 | 操作性 | P3 | 自主规划（复制细节补齐） | ✅ 1.19.0 |
| M97 总览服务组卡片折叠：组标题点击折叠/展开（localStorage 记忆） | 界面美化 | P2 | 自主规划（组多时降噪） | ✅ 1.20.0 |
| M98 服务日志自动滚动：logContent 更新时跟随到底部（checkbox 可关） | 界面美化 | P2 | 自主规划（追日志高频） | ✅ 1.20.0 |
| M99 webhook 触发筛选：watch 端口恢复（up）事件可屏蔽（settings.notifyOnlyFailures） | 功能丰富性 | P2 | 自主规划（推送降噪） | ✅ 1.20.0 |
| M101 DB 浏览器分页跳页输入（大表直接跳页） | 操作性 | P3 | 自主规划 | ✅ 1.21.0 |
| M103 Ports 地址列排序（thSort 加 addr） | 操作性 | P3 | 自主规划（同网段端口聚合查看） | ✅ 1.21.0 |
| M104 剪贴板清空确认（危险操作补 confirmDialog） | 操作性 | P3 | 自主规划（防误删历史） | ✅ 1.21.0 |
| M105 设置恢复默认：备份 settings.json → 重置（前端 reload），双重确认 | 操作性 | P2 | 自主规划（排障兜底） | ✅ 1.22.0 |
| M106 总览健康分卡加 Sparkline 趋势（复用组件） | 界面美化 | P3 | 自主规划 | ✅ 1.22.0 |
| M107 体检清单导出跟随筛选：exportIssuesCsv 用 filteredIssues（severity 筛选 + 忽略过滤后） | 操作性 | P3 | 自主规划（M58 闭环） | ✅ 1.22.0 |
| M109 服务配置行「复制路径」按钮（configs tab） | 操作性 | P3 | 自主规划（复制细节延续） | ✅ 1.23.0 |
| M110 体检清单导出 JSON（M83 CSV 补 JSON 格式） | 操作性 | P3 | 自主规划（数据交换格式） | ✅ 1.23.0 |
| M111 服务卸载：brew uninstall（catalog 白名单校验）+ 详情页危险区双重确认 + 事件记录 | 操作性 | P2 | 自主规划（服务管理闭环：装/启停/升级/卸载） | ✅ 1.24.0 |
| M117 服务详情 configs tab「📦 安装目录」（brew --prefix + reveal Cellar） | 操作性 | P2 | 自主规划（排障直达） | ✅ 1.27.0 |
| M118 总览健康分卡环比：与上次分数差值 ↑↓ 着色 | 界面美化 | P3 | 自主规划 | ✅ 1.27.0 |
| M119 导出文件卡「打开目录」快捷（reveal reports/ 整目录） | 操作性 | P3 | 自主规划（M84 补全） | ✅ 1.27.0 |
| M120 导出文件应用内预览（Settings reports 👁 → Modal+FileViewer 尾 300 行） | 操作性 | P3 | 自主规划（M84 补全） | ✅ 1.28.0 |
| M122 crontab 备份导出（⤓ → reports/crontab-<ts>.txt + reveal） | 操作性 | P3 | 自主规划 | ✅ 1.28.0 |
| M123 服务详情版本 tab「⬆ 升级」单服务（brew_upgrade + 确认 + 完成刷新） | 操作性 | P2 | 自主规划（M110 单服务升级入口补全；M121 DB 行搜索/终端打开/端口导出等查重后砍掉——均已存在） | ✅ 1.28.0 |
| M124 端口行托管服务 tag 可点击 → 跳服务详情（/services?svc=） | 操作性 | P3 | 自主规划（M113 同向） | ✅ 1.29.0 |
| M125 服务详情信息 tab「最近动态」区块（events.json 按当前服务过滤前 5 条） | 功能丰富性 | P3 | 自主规划（M113 反向联动） | ✅ 1.29.0 |
| M126 体检问题行「⧉ 复制详情」（id/标题/说明，便于外部报告） | 操作性 | P3 | 自主规划 | ✅ 1.29.0 |
| M127 修复 db_browser mysql 分支标识符引用（[table] T-SQL 语法误用 → 反引号；DESCRIBE/COUNT/SELECT 三处，真机潜伏 bug） | 稳定性 | P1 | 自主发现（本机 mysql 未装从未暴露） | ✅ 1.30.0 |
| M128 db_table_rows 行过滤：filter 参数 → 全列 CONCAT_WS LIKE（列名取自 table_schema，标识符/单引号转义纯函数 + 单测；MCP 与前端同步） | 功能丰富性 | P2 | 自主规划（DB 浏览补全） | ✅ 1.30.0 |
| M129 MCP 第 43 工具 stackdeck_project_git_status（批量 git 分支/脏态，复用 M67 projects_git_status） | 功能丰富性 | P2 | 自主规划（AI 项目状态诊断） | ✅ 1.30.0 |
| M130 体检新增 PATH 重复条目检查（同目录多次出现 → info + 合并建议，check_path 扩展 + 单测） | 功能丰富性 | P3 | 自主规划（上轮砍掉的本轮补上） | ✅ 1.31.0 |
| M131 db_table_count 过滤联动（COUNT 带同源 WHERE，totalPages/行数随过滤正确；前端+mock 同步） | 功能丰富性 | P3 | 自主规划（M128 语义补全） | ✅ 1.31.0 |
| M132 体检新增站点 SSL 证书文件缺失检查（ssl 启用站点 .pem/.key 缺失 → error + regen-cert 单条修复闭环） | 功能丰富性 | P2 | 自主规划（certs 通路 mcp_data_dir/sites/certs 已存在，无需 AppHandle） | ✅ 1.32.0 |
| M133 服务详情日志「🧹 清空」（write_file truncate + 确认 + 刷新） | 操作性 | P3 | 自主规划（大日志运维） | ✅ 1.32.0 |
| M135 MCP 第 44 工具 stackdeck_db_count（COUNT(*) 统计，filter 与 db_rows 同源） | 功能丰富性 | P3 | 自主规划（AI 取数补全） | ✅ 1.33.0 |
| M136 计划任务行级禁用/恢复（预览行 ⏸ 注释停用 + 已禁用区 ▶ 恢复，编辑后需手动保存） | 操作性 | P3 | 自主规划（cron 运维高频） | ✅ 1.33.0 |
| FB1 修复磁盘扫描后页面空白（DiskOverview 缺 serde camelCase → top_files≠topFiles 渲染抛错崩掉整棵 Vue 树，后续页面全空白） | 稳定性 | P1 | 用户反馈（文件/SQLite/diff/分享空白同根因） | ✅ 1.34.0 |
| FB2 修复工具箱 npm「未找到」（find_binary 只扫固定目录，nvm 在 ~/.zshrc 初始化、GUI 进程 PATH 不含 → shell_which 经 $SHELL -lic 兜底；composer 同） | 稳定性 | P1 | 用户反馈 | ✅ 1.34.0 |
| FB3 剪贴板乱码（from_utf8_lossy 把二进制剪贴板内容转 U+FFFD 落盘 → strict UTF-8 采样 + 加载过滤自愈 + 采样守卫） | 稳定性 | P1 | 用户反馈 | ✅ 1.34.0 |
| FB4 暗色主题层级对比度（bg/panel/border 全组拉开：page 更深、panel 提亮、border 增强） | 界面美化 | P1 | 用户反馈 | ✅ 1.34.0 |
| M112 服务日志行级高亮：ERROR/WARN 行红/黄着色（追日志快速定位问题行） | 界面美化 | P2 | 自主规划（追日志体验） | ✅ 1.25.0 |
| M113 事件时间线行点击跳转对应服务详情 | 操作性 | P3 | 自主规划（事件溯源） | ✅ 1.25.0 |
| M115 设置页 tab 记忆：进入设置停留在上次浏览的 tab（localStorage） | 操作性 | P3 | 自主规划 | ✅ 1.26.0 |
| M116 Services 左栏服务组折叠（同 M97 模式，localStorage） | 界面美化 | P2 | 自主规划（服务多时降噪） | ✅ 1.26.0 |
| M43 Hosts diff 弹窗内一键「应用此方案」（预览即切换，免二次找按钮） | 操作性 | P3 | 自主规划（M42 闭环） | ✅ 1.5.12 |
| M44 项目运行中自动提取 dev server URL（日志正则）→ 可点击打开 | 操作性 | P3 | 自主规划 | ✅ 1.5.12 |
| FB5 用户反馈 8 项修复批（0.39.0）：①单实例锁（tauri-plugin-single-instance——Windows 可双开进程→双托盘图标+旧图标残留「退出不干净」；二次启动唤起主窗）+ 托盘菜单签名去重（前端 2~5s 轮询 set_menu，菜单打开中被重建打断点击→「右键无法完全退出」）②托管 spawn cwd 指向托管数据目录 services::<id>（原继承应用 cwd=安装目录，redis dump.rdb 落进 StackDeck 安装目录）+ scoop/便携 redis `--dir {data}` 显式落点 + ServiceInfo.managedDataDir 回填源 ③is_shared_process 共享进程名判定（java/python/node/dotnet——任意 java.exe 存活曾把 kafka/ES 判成已装且运行中）+ 端口归属映像名匹配（java 监听 9092 即 kafka）+ 端口运行态补 installed（zip 便携形态无登记源）④bin_present 入 Windows installed 判定（PATH/winget Links/choco shims/常见目录——官方 minio.exe 已装恒判「未安装」）+ win_portable_launch 便携启停表（minio/redis，数据落托管目录）+ find_binary 补 MinIO 常见落点 ⑤内置配置候选不再展示「未创建」（预定义路径未生成是噪声；用户显式覆盖路径保留缺失展示）⑥空配置/日志 tab 不再渲染（python/java 等 runtime 不再出现空 tab）⑦服务自定义 tab 实测回填（端口/consolePort/配置/日志/数据目录 live 值，scoop minio 取 current\data、其余回落托管目录；基线 diff 保存——回填默认值不固化成覆盖，保存按钮脏态门控）⑧健康采样只记 service+installed 并清理历史误采样（runtime/未安装恒 false 曾污染成「近期停机 40 次」假数据）+ 总览收纳（体检健康分并入 hero 瓦片删独立卡/环境模板卡默认收纳记忆/健康总览只看已装且默认前 6 行折叠/动态卡工具行拆行可换行防溢出 + 「加载更多」按钮漏传 {n} 渲染字面量修复） | 稳定性 | P1 | 用户反馈（Windows 实测 8 项） | ✅ 0.39.0 |
| FB6 端口一致性 + nginx 端口写入（0.39.0）：①服务页端口行与配置文件不一致——展示源是 catalog 静态候选（nginx 写死 80/443/8080），用户 conf 实际 listen 8092（实机印证）→ ServiceInfo.configPorts（svcport 解析 nginx listen / redis 等四服务 port 指令，已安装且 conf 存在时填充）+ 前端 displayPorts 优先展示 + 「端口来自配置文件解析」来源标注 + preferredPort 联动（Redis 浏览器等子功能端口跟随）②修改端口不写配置——端口写穿（svcport）只支持四服务且 nginx 无编辑入口，「服务自定义」tab 端口字段只写 settings.json 改展示从不碰 conf → nginx 端口编辑全链（parse_listen_line 纯函数：ipv4/ipv6/host:port/带参数/注释形态；save 按 old_port 成对替换 listen 行 ssl 等参数保留；多端口编辑弹窗按生效端口去重逐行改）+ svc_port_edit_save 加 old_port 参数 + 自定义 tab 端口字段加「仅影响展示与探活，写配置走信息 tab ✎」警示（语义澄清）③mock svc_port_edit_info/save 字段名 snake_case→camelCase 对齐（configFile 此前恒显示 — 的 mock 层暗坑）。cargo 361→365 / clippy 零 / vitest 52 / IAB 验收（8092 展示+多 listen 弹窗+保存重启确认）/ 实机 nginx.conf 8092 解析覆盖入单测 | 稳定性 | P1 | 用户反馈（服务端口与配置不一致/修改不生效） | ✅ 0.39.0 |
| FB7 手动实例服务启停（0.39.0）：minio 运行中但停止/启动报「尚未安装，请先安装（brew install minio）」——根因三层：①BrewBackend.action 用 `brew services list` 判安装，该表只含**有 service 定义**的 formula；实测 minio 来自 minio/aistor tap（`brew info --json` service=False）→ 恒判未安装（目录页用 brew list 判已装，两源不一致）②即便判过，`brew services stop` 也停不掉用户**手动启动**的实例（自定义数据目录/license 参数）③无 service 定义的服务没有可托管的启动方式 → 动作层重构：安装判定与目录页同源（brew list --formula --versions）→ 有 service 定义走 brew services → 无定义走进程级管理（停止：端口归属+声明进程名两源找 PID，归属校验防同族误杀，TERM→300ms→KILL，并**记录主进程 argv** 到 service_launch_cmds.json；启动：已在运行如实返回「应用外部启动」，否则按记录命令 nohup 拉起并重定向 logs/<id>.log，保留用户原参数）→ 实机 E2E 忽略型测试（--ignored 手动运行）：本机 minio pid 36188 stop→消失→start→新 pid 96675 argv 逐字一致+9000/9001 监听+启动命令已落盘。cargo 365→366（+1 记忆单测）+1 ignored E2E / clippy 零 | 稳定性 | P1 | 用户反馈（minio 已装且运行中却报未安装） | ✅ 0.39.0 |

### L 批：1.3.0 后迭代（自主规划，按优先级滚动）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| Redis 大键扫描（--bigkeys 解析 + 键值浏览「大键」面板）| 功能丰富性 | P3 | 自主规划 | ✅ 1.3.1 |
| 主题色自定义（accent 颜色选取，覆盖 --accent 变量） | 界面美化 | P3 | 自主规划 | ✅ 1.3.1 |
| nginx 访问日志分析：combined 格式解析 Top IP/路径/状态码 + 站点右键「访问日志分析」面板 | 功能丰富性 | P3 | 自主规划（排障利器） | ✅ 1.3.2 |
| 服务健康周报（health.json 7 天聚合可用率/停机次数 → reports/weekly-*.md）+ Docker 容器 CPU/内存列（stats --no-stream） | 功能丰富性 | P3 | 自主规划 | ✅ 1.3.3 |

### I 批：1.2 后迭代（自主规划，按优先级滚动）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| ⌘K 面板系统动作：一键体检（运行+跳转）/ 复制 MCP 配置（+已有打开数据目录/主题/刷新） | 操作性 | P3 | 自主规划 | ✅ 1.2.1 |
| 服务详情 CPU 历史持久化：后台 60s 采样运行中服务（res_metrics.json cap 120）+ 详情曲线预填跨重启可看 | 界面美化 | P3 | 自主规划 | ✅ 1.2.2 |
| Hosts 方案导出：方案行 ⤓ 一键复制内容到剪贴板（粘回即导入） | 操作性 | P3 | 自主规划 | ✅ 1.2.2 |

### WIN 批：Windows 深度适配（2026-11-06 立项，用户指示；盘点基线 WIN-PORTING.md，版本处于 0.x 预发布线）
| 条目 | 维度 | 优先级 | 来源 | 状态 |
| --- | --- | --- | --- | --- |
| WIN-C1 剪贴板监视 Windows 分支（PowerShell Get-Clipboard -Raw 替代 pbpaste，cfg 分离线程，严格 UTF-8） | 功能丰富性 | P1 | WIN-PORTING W2c 前置 | ✅ 0.35.0 |
| WIN-C2 GitHub Actions CI（macos test/clippy 门禁 + windows cargo check matrix + 前端 vue-tsc/vitest/build） | 操作性 | P1 | ROADMAP v0.9（remote 已建立） | ✅ 0.35.0 |
| WIN-W2b ScmBackend 服务控制：parse_sc_query + ScmBackend（start/stop/restart 经 sc，状态校验）+ service_backend 平台选择（scoop 清单映射后续） | 功能丰富性 | P1 | WIN-PORTING W2b | ✅ 0.35.0 |
| WIN-W2b2 SCM 服务名映射（catalog::win_scm_name：mysql→MySQL80/mariadb→MariaDB/postgresql→postgresql-x64-16/redis→Memurai，未列出回退 brew 名）+ sc query 1060 未安装早退；初版清单待 Win 实测回填 | 功能丰富性 | P1 | WIN-PORTING W2b | ✅ 0.35.0 |
| WIN-W2b3 警告清零续（报告 r6 的 3 个：netproxy service 参数 ×2 + parse_services；**数据回填结论：Win 测试机无目标服务安装，SCM 名清单保留发行版默认待用户装服务后实测**） | 稳定性 | P3 | win-reports/2026-11-06-r6 | ✅ 0.35.0 |
| D1 聚合包一键导出（体检/服务摘要/最近 50 事件/sysinfo → reports/bundle-<ts>.json 结构化 JSON + reveal；与 M13 md 诊断包共存——键名冲突事件后改 aggBundle* 唯一键；报障可直接供 AI/双机分析） | 操作性 | P2 | 自主规划（双机协同报障场景） | ✅ 0.36.0 |
| WIN-W2b4 scoop shim 探测数据层（scoop_shim_path 三级回退 + WinPresence 三态枚举 + win_presence_with 纯函数 2 组单测；运行时接线待 Windows 实测数据） | 功能丰富性 | P2 | WIN-PORTING W2b | ✅ 0.35.0 |
| WIN-W2b5 警告清零续（报告 r10 的 3 个：W2b4 数据层双平台 dead——无条件 allow + TODO 接线后移除；r10 同时确认托盘 7 参签名 Windows 启动不炸） | 稳定性 | P3 | win-reports/2026-11-06-r10 | ✅ 0.35.0 |
| MAC-T1 托盘系统代理开关（菜单项显示当前状态，点击 toggle：关→用上次参数恢复 / 开→恢复快照关闭；proxy-last.json 持久化上次参数；enable 时后端自动写入） | 功能丰富性 | P2 | 自主规划（ENVb 对称体验，Maccy 式快捷） | ✅ 0.36.0 |
| MAC-T2 托盘效率包：最近剪贴板子菜单（前 3 条点击复制回写，Maccy 对标）+ 书签快捷子菜单（一键 open_url） | 功能丰富性 | P2 | 自主规划（托盘效率三件套之三） | ✅ 0.36.0 |
| MAC-T3 托盘项目 dev server 子菜单（前 5 个 ●/○ 状态 + 启动/停止，start_project_inner/stop_inner 复用；**托盘效率三件套收官**） | 功能丰富性 | P2 | 自主规划 | ✅ 0.36.0 |
| WIN-W4d 体检页 Windows 限制提示（隐藏项原则收尾：关于页已有，体检问题卡同款 muted 行） | 界面美化 | P3 | WIN-PORTING W4 | ✅ 0.36.0 |
| WIN-W4b 开机自启 Windows 替代：launch_agents 注册表 Run 键分支（HKCU/HKLM reg query 只读枚举，parse_reg_run 纯函数单测）+ 前端解除 LaunchAgents 卡隐藏 + i18n 通用化 + mock 双平台样例 | 功能丰富性 | P2 | WIN-PORTING 七（开机自启=替代） | ✅ 0.36.0 |
| WIN-W5 计划任务 Windows 替代：schtasks_list 只读清单（schtasks /fo csv 经 chcp 65001 取 UTF-8，parse_schtasks_csv 纯函数含表头守卫）+ Crontab.vue isWin 切只读任务表（编辑器/保存/快照 mac 专属）+ mock 样例 | 功能丰富性 | P2 | WIN-PORTING 七（计划任务=替代） | ✅ 0.36.0 |
| WIN-INST Windows 一键安装分支：build_win_install_script scoop 模板（powershell 单命令单管道）+ install_service 平台分发（brew 检查/脚本/进程三处 cfg 门控）——scoop 包名映射待 Win 实测回填；附 r14 报告 launchd_list 7 处 mac 函数 dead_code 清零 | 功能丰富性 | P2 | win-reports/2026-11-06-r14 | ✅ 0.36.0 |
| FB4 卸载确认 window.prompt 修复（WKWebView 不支持静默返回 null——M111 后引入漏网，v0.5.1 审计时未存在）：confirm.ts 扩展 promptDialog 输入模式 + ConfirmHost 输入弹窗；附 WIN-UI 服务页 Windows 中性化（卸载按钮隐藏/安装弹窗 scoop 文案/未装提示 scoop 变体） | 稳定性 | P1 | 自查（v0.5.0 教训复扫） | ✅ 0.36.0 |
| WIN-W5b schtasks GBK 编码修复（r15 实测：zh-CN 输出走系统代码页 CP936，chcp 65001 包装无效）——encoding_rs GBK 解码（cfg(windows) 专属依赖）+ \\Microsoft\\ 系统任务过滤（is_user_task 纯函数）；附 r15 #1 build_install_script Windows 视角 dead_code 注解 | 稳定性 | P1 | win-reports/2026-11-06-r15 | ✅ 0.36.0 |
| MCP-M16 autostart_list 工具（暴露 launch_agents 平台分发：mac=LaunchAgents plist+launchctl / win=注册表 Run 键；AI 诊断双机自启项；工具数 44→45） | 功能丰富性 | P2 | 自主规划（MCP 双机诊断向） | ✅ 0.36.0 |
| WIN-INSTb 一键安装 scoop 预检（where.exe scoop 探测，缺失返回安装引导错误而非失败日志） | 操作性 | P2 | 自主规划（INST 接线补片） | ✅ 0.36.0 |
| 体检检查 23 自启项审计（autostart_issue 纯函数：>40 项 warn 提示复核；run_checks 经 launch_agents 平台分发天然跨平台）+ README 里程碑表补 0.x 线调整与 0.35/0.36 两行（滞后自 1.3.0）+ .gitignore 补 .zcode/ | 文档/健壮性 | P3 | 自主规划（r16 会话轮建议 + 文档债） | ✅ 0.36.0 |
| WIN-OPEN 打开类命令平台分支（util::open_with_system：mac=open / win=cmd start / linux=xdg-open；reveal_path=explorer /select；open_text/open_data_dir/open_url/open_site_url 共 5 处，mac 行为零改动） | 稳定性 | P1 | 自主规划（open 系审计） | ✅ 0.36.0 |
| WIN-TRASH 磁盘扫描回收站分支（build_win_trash_script 纯函数：Microsoft.VisualBasic SendToRecycleBin；trash_one 平台分发） | 稳定性 | P2 | 自主规划（open 系审计顺带） | ✅ 0.36.0 |
| WIN-MKCERT mkcert -install UAC 提权分支（util::win_run_elevated_ps1 通用 helper：临时 ps1 → Start-Process -Verb RunAs -PassThru；安装文案中性化）——open 系审计收官（dnsmasq/netproxy 已确认 W4 覆盖） | 稳定性 | P2 | 自主规划（open 系审计收官） | ✅ 0.36.0 |
| WIN-CURL 探活/HTTP 工具跨平台（util::curl_bin：mac=/usr/bin/curl / win=curl.exe 系统自带 / linux=curl；http_probe + http_tool 两处替换——Windows 健康探活/webhook 恢复） | 稳定性 | P1 | 自主规划（二进制审计续） | ✅ 0.36.0 |
| WIN-DNS dns_lookup Windows 分支（Resolve-DnsName | ConvertTo-Csv，parse_resolve_dns_csv 纯函数 A/AAAA/CNAME 提取；mac dig 零改动） | 稳定性 | P2 | 自主规划（二进制审计续） | ✅ 0.36.0 |
| 文档站 0.36.0 补录（porting.md 实现进度清单 + mcp.md 工具数 39→45）+ ⌘K 面板补「聚合诊断包」动作（act:aggBundle → diagnostic_bundle + reveal 路径 toast；D1 入口从体检页扩到全局命令面板） | 功能丰富性 | P3 | 自主规划（D1 入口补齐） | ✅ 0.36.0 |
| AUTOSTART-APP 应用自身登录自启（tauri-plugin-autostart 2.7 双平台自动覆盖 mac=LaunchAgent/win=注册表 Run；Settings 关于卡开关 + isTauri guard + autostart:default 权限）+ WIN-CPU 服务 CPU Windows 采样（CIM Win32_PerfFormattedData_PerfProc_Process 单次全进程表，PercentProcessorTime 免差分；parse_perf_rows 纯函数 _Total/Idle 过滤；失败回退 tasklist 内存路径——CPU 0 值尾巴收口）+ CRN-1 检查器 24 crontab 备份陈旧（非空+无快照或 >90 天 info；latest_snapshot_mtime + cron_snapshot_manual 手动快照命令挂修复动作）+ IO-1 Dashboard 磁盘 IO 速率（parse_iostat 纯函数取 iostat -d -c 2 disk0 末行 MB/s + read_disk_io 双 cfg 内部（Windows None 待 W3）+ MetricsSample.io_kb serde default + 前端第 5 tile 与历史恢复；单位统一 KB/s）+ MOCK-1 mock 覆盖审计（249 注册命令 vs 242 case）：补 docker_daemon_status/registry_current_cmd/registry_set_cmd/open_in_terminal/qr_decode_file/set_window_title/update_tray_menu 八缺口（install_service 流式豁免、nginx_test 前端无调用者剔除）——浏览器模式静默失败隐患清零 + FIX-1 reports-size 体检项挂 cleanup-old-reports 修复动作（一键清理接入诊断修复体系，SAFE_FIX_IDS 批量安全清单）+ ⌘K 补「打开数据目录」「清理旧报告」两动作（open_data_dir / cleanup_old_reports 直达；命令与文案全复用）+ MCP-M17 cleanup_old_reports 工具（46：AI 诊断闭环配套——读体检聚合包后可自主清理旧报告；CLN-1 同函数）+ AGENTS.md 版本时效核对（0.35.0→0.36.0）+ CLN-1 体检旧报告清理（cleanup_old_reports：生成类前缀 checkup-/auto-checkup-/weekly-/selfheal-/bundle- 按 mtime 清理、用户导出 crontab- 等不动、天数下限 7 防 误删 + is_cleanable_report 纯函数；体检页 🧹 按钮 + confirm + mock）+ UPD-1 检查更新未就绪时提供「打开 Releases 页」直达（updNotReady 态 + open_url 跨平台；用户可手动获取版本而无需等 updater 启用）+ 全站回归巡检（12 页 mock 遍历：总览/服务/站点/项目/端口/hosts/计划任务/环境/体检/设置/自启卡/Ping——零运行时错误；W4b/W5/OPEN/FB4/CURL/DNS/RES 五轮改动后回归） | 稳定性 | P2 | 自主规划（密集改动后回归） | ✅ 0.36.0 |
| WIN-RES 服务资源 Windows 采样（parse_tasklist_rows 纯函数 pid/映像/内存 MB，collect_usage_win 按 def.processes 过滤 .exe 归一；CPU 留 0 待差分采样；mac ps 零改动）+ schtasks parse 剥引号统一 strip（消除 trim_end 空尾字段隐患） | 功能丰富性 | P2 | 自主规划（观测层补全） | ✅ 0.36.0 |

> **里程碑 0.37.0（2026-11-07）**：WIN 批第二波收口——open 系审计全平台化（WIN-OPEN 5 处/WIN-TRASH 回收站/WIN-MKCERT UAC/WIN-CURL 探活/WIN-DNS 解析/WIN-RES 资源采样）、MCP 45→46（autostart_list/cleanup_old_reports）、体检 23 项（+自启审计）与旧报告清理、UPD-1 Releases 直达、⌘K 动作补齐、文档站/README 补录、全站 12 页回归零错误；r13~r16 四轮全绿（Windows 机 r17 起批量追测）。
> **里程碑 0.36.0（2026-11-06）**：WIN 批第一波批量收口——C1 剪贴板 / C2 CI / W2b ScmBackend+SCM 名映射 / W2c 观测层（ports/sysinfo/disk/cpu/boot）/ W2c2 hosts UAC / W4 前端降级矩阵 / PKG nsis / ENVa 环境枚举 / ENVb 注册表代理；双机协同落地（win-reports r1~r7 七轮闭环，Windows 侧连续全绿清零）；build.yml 通道修正。版本按政策小幅递增 0.35.0 → 0.36.0。

| **0.35.0/0.36.0 批量明细归档**：WIN 批第一波（C1 剪贴板/C2 CI/W2b SCM+W2b4 scoop/W2c 观测层/W2c2 hosts UAC/W2c2b-d 警告清零/W4 降级矩阵/PKG nsis/ENVa+ENVb/PRJ 运行时）、W4d/W4b 自启/W5 计划任务/INST+INSTb 安装/FB4 prompt 修复/W5b GBK 编码/M16 autostart_list/检查 23 自启审计/README 补账——15+ 行折叠，逐项见 git log 25045a3..7b2fb6d | 文档 | - | 归档压缩 | ✅ 0.36.0 |
| **0.37.0 批量明细归档**：OPEN 5 处打开类/TRASH 回收站/MKCERT UAC/CURL 探活/DNS 解析/RES 资源采样/M17 cleanup 工具(46)/CLN-1 报告清理/UPD-1 Releases 直达/FIX-1 修复体系/MOCK-1 mock 审计补八缺口/CRN-1 检查 24 crontab 备份/IO-1 磁盘 IO 第 5 指标/⌘K 动作补齐/12 页回归——见 git log 7918d9f..45c264c | 文档 | - | 归档压缩 | ✅ 0.37.0 |
| 0.37.0 后续：DIAG-1 服务详情「⧉ 诊断」一键复制（版本/状态/端口/资源/日志尾聚合剪贴板——报障与 AI 排障单服务粒度输入）+ 检查器 25 关注端口无监听（watchedPorts 状态快照预警，与 port_watch 变化外送互补；get_ports 平台分发天然跨平台） | 功能丰富性 | P3 | 自主规划 | ✅ 0.37.0 |
| 0.37.0 后续：CRN-1b 计划任务页立即备份直达 + 全站 11 页回归巡检零错误（覆盖 CRN-1b/UPD-2/DIAG-1/检查器 25/AUTOSTART/OPEN-2 六轮 UI 改动宿主页面） | 稳定性 | P3 | 自主规划 | ✅ 0.37.0 |
| PW-1 scan_listening Windows 分支（复用 ports::get_ports netstat 分发——关注端口事件/服务归属 lsof 盲区收口）+ WIN-IO 磁盘 IO Windows 分支（read_disk_io=Get-Counter 即时 Bytes/s、disk_io_sample=RawData 累计 MB 供前端差分；parse_counter_value 纯函数去千分位——观测层 Windows 真正全维度）+ 0.37.0 后续：AUDIT-3 硬编码二进制终扫（open 系后全库残留 22 处逐一判定：修 notify.rs webhook curl_bin 漏网 1 处；df/openssl 容错安全；其余均在平台分支内）+ DIAG-1b 诊断聚合文本抽纯函数（buildDiagLines 3 断言） | 稳定性 | P3 | 自主规划 | ✅ 0.37.0 |

| 0.37.0 后续：PD-1 服务进程详情 Windows 分支（tasklist 映像匹配 openFiles 降级 0；mac 臂块值化，cfg 双视角编译检查教训入册） | 稳定性 | P3 | 自主规划 | ✅ 0.37.0 |
| WIN-COPY copy_text Windows 分支（硬编码 /usr/bin/pbcopy 漏网——全站复制按钮 Windows 必坏；powershell Set-Clipboard + 临时 UTF-8 文件中转保中文不乱码，AUDIT-3 后第 2 处真漏网）+ WIN-W6 工具箱平台过滤（toolsRegistry macOnly 标记 + Tools.vue 侧边栏/搜索/深链过滤 + ⌘K 同策略 + isWin watch 兜底 appInfo 晚到 stale sub 回落；brewMaintain Windows 隐藏——W4 降级矩阵显示入口收尾） | 稳定性 | P2 | 自主规划（W4 遗留审计） | ✅ 0.37.0 |
| 0.37.0 后续：零 cfg 模块终扫（无平台分支模块的 mac 硬编码逐一判定 12 处）——WIN-OPENSSL certs 证书到期解析 openssl find_binary 兜底（原硬编码 /usr/bin/openssl Windows 静默空列表——Sites SSL 到期信息全灭）+ WIN-SQLITE sqlite_tool find_binary PATH 兜底（scoop/choco sqlite3.exe）+ WIN-DBRESET 数据库危险区 Windows 隐藏（db_reset 基于 brew services，防危险操作中途失败；列表/健康探测保留）+ docker_cli/dnsmasq(已 !isWin)/config_watch(已降级) 判定安全 | 稳定性 | P2 | 自主规划（零 cfg 模块审计） | ✅ 0.37.0 |
| 0.37.0 后续：检查器 26 开发缓存堆积（devcache_scan 总量 > 5GB info + fix_id 导航缓存清理页）+ 检查器 27 Docker 退出容器堆积（exited >10 info；未装/daemon 不可达自然跳过；fix_id 导航 Docker 页）+ Checkup 两个导航修复臂（router.push 模式，不入 SAFE_FIX_IDS）+ WIN-COLLAB 附录 11：r17 批量追测清单（r16 后 34 提交按 8 组给验证点——服务 Windows 机 r17 批量追测） | 功能丰富性 | P3 | 自主规划 | ✅ 0.37.0 |
| 0.37.0 后续：WIN-SITELOG 站点日志目录平台解析（nginx_log_dir 命令：mac 固定 brew 前缀 / Windows 探测 scoop+Program Files+常见 zip 布局候选，未找到返回 None）——Sites.vue 3 处硬编码 /opt/homebrew/var/log/nginx 改后端解析，Windows 无布局时右键隐藏错误日志/访问日志/日志分析三项（优雅降级而非必错）；r17 实测后按真实落点调整候选表 | 稳定性 | P2 | 自主规划（前端路径漏网审计） | ✅ 0.37.0 |
| 0.37.0 后续：i18n 平台措辞收口（svc.reveal 中性化「在文件管理器中显示」全局生效 + title="Finder"×4 改 t('svc.reveal') + hosts.saveHint 平台分支 saveHintWin「UAC 提权确认」/「管理员密码」双文案 Hosts.vue 两处接入）+ MOCK-1 对账复审（253 注册 vs 254 case，缺口仍仅 install_service 流式/nginx_test 无调用者两项既有豁免——nginx_log_dir 补 case 后无新增缺口） | 文档 | P3 | 自主规划 | ✅ 0.37.0 |
| 0.37.0 后续：TEST-2 前端 composables 测试补强（httpHistory 去重/上限 20/坏 JSON 容错 3 断言 + tasks withTask 注册清理/异常 finally/取消回调 4 断言；vitest 33→40；node 环境无 localStorage 须内存 stub——history.spec 同款坑）+ mock 体检报告补 docker-zombie 样例（检查 27 UI 可见性与 docker-clean 导航 IAB 验证 ✓） | 文档 | P3 | 自主规划 | ✅ 0.37.0 |
| 0.37.0 后续：WIN-KILLCMD 端口页复制结束命令平台分支（copy `kill -9` → win=`taskkill /F /T /PID`；copyKill 文案中性化「复制结束进程命令」；IAB clipboard override 捕获双态验证 kill -9/taskkill ✓）+ TEST-3 portWatch 差分抽纯函数 diffPortStates（首帧基线/上下线变化/新关注端口不算变化 4 断言，DIAG-1b 同型；vitest 40→44） | 稳定性 | P3 | 自主规划 | ✅ 0.37.0 |
| 0.37.0 后续：TEST-4 composables 测试收官（confirm 6 断言：确认/输入弹窗 resolve 语义 + 重叠弹窗旧 promise 立即兑现防悬挂；useCopy 2 断言：clipboard 优先/抛错回退 invoke copy_text——WIN-COPY 契约入回归保护；pinia setActivePinia + 浏览器 mock 分支在 node vitest 可直跑；vitest 44→52。至此 composables 仅余 contextMenu 无测试——纯透传无逻辑） | 文档 | P3 | 自主规划 | ✅ 0.37.0 |
| 0.37.0 后续：REG-13 全站 13 页回归巡检（WIN-COPY/W6/OPENSSL/SITELOG/i18n/KILLCMD/检查器26·27 七轮 UI 改动后）：mac 10 主页+3 工具子页全过、windows 7 平台页全过+特有断言（sites 危险区隐藏/crontab 只读清单）——零运行时错误。**巡检方法论三坑入册：①IAB goto 同文档只换 hash 不触发路由（须 location.hash 赋值）②关键词探测被侧边栏导航全文命中（侧栏含所有页面名）——必须锚定 h1/主区 ③setItem mockOs 后必须 reload（pinia appInfo 缓存跨导航存活）** | 稳定性 | P3 | 自主规划（密集改动后回归） | ✅ 0.37.0 |
| 0.37.0 后续：WIN-DEVCACHE devcache.rs Windows 适配（检查器 26 与缓存清理页的数据源）——①扫描路径平台映射 %LOCALAPPDATA%（npm-cache/pnpm/store/Yarn/Cache/pip/cache/Composer，rel_path_for 纯函数双视角测试）②Windows 无 du → std 递归求和 dir_size_mb（跳过无权限项）③清理命令 .cmd 须 cmd /C 执行（npm/pnpm/composer 落点；r17 实测回填）。cargo 332→333 | 稳定性 | P2 | 自主规划（检查器 26 数据源审计） | ✅ 0.37.0 |
| 0.37.0 后续：BATCH-1 Docker 页「▶ 全部启动」（循环全部 Compose 项目 up -d——对标 FlyEnv 一键启动；withTask 长操作反馈首个真实消费方 + 单项失败不中断计数上报 {ok}/{n} + confirm 数量确认 + 完成刷新；i18n 三键双字典，vitest i18n 守卫通过） | 功能丰富性 | P3 | 自主规划 | ✅ 0.37.0 |

> **里程碑 0.38.0（2026-11-07）**：0.37.0 后续 26 提交批量收口——Windows 深度适配第四波（WIN-COPY 全站复制/Set-Clipboard、WIN-W6 工具箱 macOnly 过滤、WIN-OPENSSL/SQLITE/DBRESET 零 cfg 终扫、WIN-SITELOG 日志目录、WIN-KILLCMD taskkill、WIN-DEVCACHE %LOCALAPPDATA% 映射、WIN-DISK Get-PSDrive——检查器 27 项数据源全平台就位）+ 体检检查器 25→27（devcache/Docker 堆积，导航类修复臂模式）+ 测试扩容（vitest 33→52：composables 全覆盖 + portWatch/确认弹窗契约）+ REG-13 全站 13 页双态巡检零错误 + BATCH-1 Docker 全部启动 + WIN-PORTING 盘点回填与 r17 八组追测清单（WIN-COLLAB 附录 11）。
| 0.38.0 首轮：TRAY-CHECKUP 托盘「立即体检」（菜单第二项，双语 label 静态表；后台 run_diagnostics → 系统通知健康分+error 数 + 时间线「托盘立即体检」manual 事件；失败也通知——长驻用户不开主窗口即可出健康分，跨平台纯后端） | 功能丰富性 | P3 | 自主规划 | ✅ 0.38.0 |
| 0.39.0（Windows 机升版）：WIN-PERF2 低配机「全部数据加载不出来」根修——①util::run_capture_timeout（spawn+try_wait 轮询+超时 kill+管道收容线程防死锁，mac 测试 sleep 限时 kill）②get_sysinfo Windows 4 次 PS spawn → SYS_COMBINED_CMD 单次合并（CPU/内存/磁盘/开机时间单行竖分隔）+ 3s TTL 快照 + parse_sys_combined 纯函数结构体（mac 6 断言）③全部 Windows PS spawn 接超时（CIM 8s/创建表 8s/Get-Counter 10s/剪贴板 4s）④前端在飞保护（App poll + Dashboard loadSys/sampleNet/sampleIo 四处）——线程池饿死链路全断；用户实测背景：16GB 满载办公本总览/服务/站点列表全加载不出、设置正常（纯文件读）——诊断=无超时 PS 挂死×5s 轮询堆叠→池饿死。性能铁律入册（memory/performance-rules.md） | 稳定性 | P1 | 用户反馈（低配机实测） | ✅ 0.39.0 |
| 0.39.0 后续：WIN-NET4 总览网络速率 Windows 分支（read_net_totals 原为 /usr/sbin/netstat -ib mac 专有——Windows 网络卡永远空白）——netstat -e 原生快速命令（铁律：5s tick 禁 PS spawn）+ parse_netstat_e 双语解析（en=Bytes/zh-CN=字节，千分位容错，3 断言）+ 8s 超时 + 零值判 None；docs 计数一致性巡检（MCP 56/体检 27/toolbox 无计数——全 ✓，Win 机文档纪律良好）+ 总览 null 降级确认（CPU/内存/磁盘 '—' 回退已在位） | 稳定性 | P2 | 自主规划（观测层缺口审计） | ✅ 0.39.0 |
| 0.39.0 后续：r17-65 spawn 超时纪律全库收口（mac 侧自查：性能铁律第 2 条在 Windows 高频轮询路径尚有 5 个裸 output()）——scm_state_all（sc query state= all，5s 轮询）+ tasklist_image_set（同）+ ports::win_entries（netstat -ano + tasklist 双 spawn，端口页轮询）全接 run_capture_timeout(10s)；cfg(windows) 代码本地不可编译验证——Windows 机下轮适配把关 | 稳定性 | P2 | 自主规划（铁律执行） | ✅ 0.39.0 |
| 0.39.0 后续：r17-66 spawn 超时收口第二波（无人值守路径优先）——自动体检线程三 spawn 接 run_capture_timeout(10s)：disk_free_bytes（WIN-DISK Get-PSDrive）+ docker_cli::list_containers（检查 27 与 Docker 页共用，daemon 僵住兜底）+ launchd_list reg_run_entries（检查 23 与自启卡共用 reg query）；剩余裸 output() 集中在用户手动动作路径（envs/projects/sqlite/redis 等）——按铁律第 1 条批量留待后续波次 | 稳定性 | P2 | 自主规划（铁律执行） | ✅ 0.39.0 |
| 0.39.0 后续：r17-67 WIN-IO 暖场——Get-Counter 首查需等性能计数器注册表暖场（实测 10-30s，低配机更久）→ 总览 IO 卡启动后长时间空白；应用启动 5s 后台线程空跑一次 read_disk_io（fire-and-forget 复用现有 10s 超时——铁律自洽：无人值守+离开关键路径+启动路径 +1 spawn）；lib.rs setup cfg(windows) 门控接线 | 稳定性 | P3 | 自主规划（低配机体验） | ✅ 0.39.0 |
| 0.39.0 后续：r17-69 低配机一键优化（设置通用卡新按钮：refreshSec 10s + clipboardWatch false 一键保存，可随时改回；AppSettings 类型补 clipboardWatch 字段——后端 serde camelCase 已有、仅 TS 类型缺失即 TS2353）+ i18n 双字典 + getting-started 低配机建议节；IAB 验证 5 秒→10 秒+已保存 ✓ | 功能丰富性 | P3 | 用户反馈延伸（低配机实测） | ✅ 0.39.0 |
| 0.39.0 后续：r17-69b **自伤修复**——r17-68 在 schtasks_list_inner 留下潜在 Windows 编译错（run_capture_timeout 返回 Option，原 Ok/Err match 是 cfg(windows) 盲区在 mac 永不编译）——全量回查 22 处调用点匹配形态（python 正则扫描 Ok( 邻近性，150/287 为 Result 构造误报人工复核排除），仅此 1 处真破损修 Some/None；cargo 359 | 稳定性 | P1 | 自查 | ✅ 0.39.0 |
| 0.39.0 后续：r17-70 spawn 超时第四波收尾（mac 侧 crontab -l 读取 / crontab 文件写入两处 native 快命令接 10s）——**该波 mac 代码本地可编译验证（与前四波 cfg(windows) 盲区互补）**，spawn 纪律跨平台完成；⬜ 待办复核：仅 updater（用户 Secrets）+ Windows 手动清单/环境依赖项，无 mac 可推进项 | 稳定性 | P3 | 自主规划（铁律执行） | ✅ 0.39.0 |
| 0.39.0 后续：r17-71 Dashboard 采样节奏联动 refreshSec（真发现：采样定时器硬编码 5s——低配机一键预设调 refreshSec=10 后本页 netstat/Get-Counter 采样并未放缓，预设半失效）——restartSampling() 提取 + watch refreshSec 重启 + 钳制 5~60s（下限防打爆后端/上限防趋势线断流）；IAB 总览回归五维卡零 NaN | 功能丰富性 | P2 | 自主规划（预设完整性审计） | ✅ 0.39.0 |
| 0.39.0 后续：r17-72 项目卡存活检查批量化（Dashboard tick 消费点续审计第二刀）——list_projects 原 N 项目逐个 spawn /bin/ps -p（每拍 N spawn 无超时，违反铁律 1/2）→ alive_pid_set 单次 ps -axo 全表 + HashSet 成员判定（mac 本地可编译验证）；其余 pid_alive 调用点（单项目动作/清扫）各 1 spawn 合规保留；IAB 总览回归零 NaN | 稳定性 | P2 | 自主规划（铁律执行） | ✅ 0.39.0 |
| 0.39.0 后续：r17-73 alive_pid_set 平台分支（r17-72 自查续刀）——/bin/ps 在 Windows 不存在，项目运行态**自功能上线起恒 false 的潜伏缺口**（批量化的 r17-72 只是延续了它）→ win=tasklist 全表复用 parse_tasklist_rows 提取 pid（1 spawn 10s 超时）/ unix=ps -axo 原样；cfg(windows) 臂待 Windows 机适配 | 稳定性 | P2 | 自主规划（跨平台自查） | ✅ 0.39.0 |
| 0.39.0 后续：r17-74 tick 第三刀——disk_io_sample 的 Win32_PerfRawData 独立 PS 查询合并进 SYS_COMBINED_CMD（第 7 字段 io 累计 MB，WinSysSnap.io_mb）——总览 tick PS spawn 2→1（快照 3s TTL 内 io/cpu/mem/磁盘全共享），6 段旧格式容错 None + 7 段断言；mac iostat 臂原样 | 稳定性 | P2 | 自主规划（铁律第 5 条执行） | ✅ 0.39.0 |
| 0.39.0 后续：r17-76 spawn 纪律机械守护（铁律第 2 条持久化到双机）——①基线棘轮单测（util tests 扫 src/*.rs 各文件 .output() occurrences 不得超基线表，新违规即红并提示改走 run_capture_timeout/例外说明；occurrences 口径与 grep -c 行数不同需同口径重算）②pid_alive 复用 alive_pid_set（修其 Windows 盲区+接超时）+ scan_projects 提升 N→1 ③**改写复用时语义丢失被既有测试抓获**：旧 pid_alive 排除僵尸态（doc 明说），集合版把 kill 后未回收子进程算活 → 2 个 kill 测试红 → ps -axo pid=,stat= 恢复 Z 过滤。测试 网=语义回归保护的活证明。cargo 359→360 | 稳定性 | P2 | 自主规划（铁律持久化） | ✅ 0.39.0 |
| 0.39.0 后续：r17-77 棘轮加固——①基线外新文件必须零裸 .output()（堵「新建 .rs 不在表中即逃逸」的绕过洞）②util.rs 基线计入测试自引用字面量（matches 扫描串+报错模板——自指计数是棘轮测试的固有坑）；cfg(windows) 波次继续待 Windows 机 | 稳定性 | P3 | 自主规划（铁律持久化） | ✅ 0.39.0 |
| 0.39.0 后续：r17-68 spawn 超时第三波（页面挂载+用户动作）——docker daemon_ok（checkup 17/Docker 页横幅共用 5s）+ crontab.rs 三处 schtasks（列表查询 10s 页面挂载 / task_action 15s / task_create 15s 用户动作）；**UAC 提权等待（win_run_elevated_ps1 内 Start-Process -Wait）属用户交互刻意不设超时**——铁律例外第一例入册；mac crontab 两处 native 快命令按波次计划延后 | 稳定性 | P2 | 自主规划（铁律执行） | ✅ 0.39.0 |
| 0.38.0 第二轮：REL-1 打包管线修复（tauri-action 未传 tagName——tag 推送只出 artifact 不建 GitHub Release，releases/latest 永远空：UPD-2 检查更新/updater latest.json/Windows 机免登录下载三链路全断）——tagName/releaseName/prerelease 三参补齐（workflow_dispatch 仍仅 artifact；双平台 matrix 追加上传同 Release）；v0.38.0 tag 重打指向 REL-1 commit（tag 检出的是 tag commit 的 yml——必须含管线修复） | 稳定性 | P1 | 自主规划（打包管线审计） | ✅ 0.38.0 |
| 0.38.0 第三轮：QUIET-1 勿扰时段（设置页通知卡新开关，23:00–08:00 桌面系统通知静音——时间线/webhook 照常；测试通知 force 绕过）+ 通知栈收口：system_notify 统一入口（desktop_notify 命令与托盘立即体检共用——**修复 TRAY-CHECKUP 只走 webhook 无桌面通知的缺口**）+ in_quiet_hours 纯函数 5 断言 + chrono 0.4 显式依赖（锁已有 lock 版本）。IAB 开关双态切换+保存验证 ✓ | 功能丰富性 | P3 | 自主规划 | ✅ 0.38.0 |
| 0.38.0 第四轮（**Windows 机 r17-1 首轮实机开发**，新协同策略生效）：①Windows 编译修复 4 处——services.rs `crate::sysinfo::fmt_uptime` 路径笔误 ×2（本模块 `format_uptime`）、sites.rs mkcert mac 分支未整体门控（`script` 作用域炸 Windows）、files.rs reveal_path 少 `.map(|_| ())`；②**WIN-PING** ping_host Windows 分支（硬编码 /sbin/ping → ping.exe `-n 4 -w 1000`，Ping 工具页 Windows 必坏的真漏网——中文 OEM 输出无英文统计行，parse 降级 fallback，深化解析后续立项）；③httpshare 测试 helper `/usr/bin/curl` ×2 → `util::curl_bin()` 复用；④6 处 mac-only 纯函数 dead_code 用 r14 先例 `#[cfg_attr(windows, allow(dead_code))]` 清零 + clippy --fix 清 21 处 Windows 路径冗余 return（cargo check/test/clippy 三零）；⑤17 处 unix/mac-only 测试门控（cfg(unix)/cfg(macos)）+ expand_home/ping 断言平台化——cargo 334→317（门控后在 Windows 跑的用例数）+ 新增 parse_path_dirs Windows 语义断言。r17 清单 H 全绿/A 数据源 5 项实机 ✓/G MCP stdio 46 工具+Unknown 分发 ✓；B/C/D/E/F 纯函数与 mock 层由既有测试覆盖，GUI 实测待手动 | 稳定性 | P1 | win-reports/2026-11-07-r1（r17 清单） | ✅ 0.38.0 |
| 0.38.0 第五轮（**Windows 机 r17-3**）：①**W2b per-OS 配置路径清单回填**——catalog 8 服务 configs 追加 Windows 候选（nginx/caddy/mysql/mariadb/postgresql/mongodb/redis/php；scoop current 布局 `~/scoop/apps/<id>/current/...` 经 expand_home 展开 + MSI/ProgramData 绝对路径正斜杠式；mac 上路径不存在自动过滤零改动）——config_watch 看护目标 Windows 从「只剩 hosts」变为可命中真实服务配置；实测：本机 `~/.npmrc`（node 跨平台配置）即已命中，新增 test_collect_watch_targets_windows_layouts 断言；②**F 组文案中性化**——get_crontab/save_crontab Windows 早返回「Windows 暂不支持 crontab：计划任务请使用『计划任务』页的 schtasks 只读清单」（原 os error 3 原文外泄；MCP 实测新文案 ✓）；③WIN-INSTb 预检逻辑实机确认（scoop 缺失机器 `where.exe scoop` exit=1 → 引导分支可达）。cargo 317→318 | 稳定性 | P2 | win-reports/2026-11-07-r3（WIN-PORTING 待办 W2b） | ✅ 0.38.0 |
| 0.38.0 第六轮（**Windows 机 r17-4**）：①**WIN-CRNE 计划任务 Windows 编辑器命令层**（WIN-PORTING 待办「crontab Windows 编辑器」第一小步）——`build_schtasks_args` 纯函数（run/end/enable/disable/delete 五动作参数构造；系统任务 `\Microsoft\` 拒绝复用 is_user_task；delete 带 /F 防 zh-CN 交互确认挂死）+ `schtasks_task_action` tauri command（GBK 解码同 W5b 手法）+ lib.rs 注册 + 8 断言单测——UI 按钮接线后续轮（需 mock 验证，届时再评估 MCP 工具扩容 46→47 与 Mac 文档同步）；②rabbitmq configs Windows 候选（`~/AppData/Roaming/RabbitMQ/`，Windows 发行版默认 %APPDATA% 布局）。cargo 318→319 | 功能丰富性 | P2 | win-reports/2026-11-07-r4（WIN-PORTING 待办 crontab 编辑器） | ✅ 0.38.0 |
| 0.38.0 第七轮（**Windows 机 r17-5**）：**WIN-CRNE UI 接线完成**（crontab Windows 编辑器收口）——Crontab.vue Windows 清单行内操作按钮组 ▶⏹⏸/⏻🗑（run/end/disable/enable/delete；enable|disable 按任务状态切换：已禁用行显示 ⏻；delete 走 confirmDialog 带「不可恢复」警示；acting 锁防连点）+ i18n 中英 8 keys（winHint 文案同步更新为「系统任务受保护」）+ mock schtasks_task_action case（用户任务成功/系统任务抛错——mock 同后端语义）。**mock 验证（vite 5190 + os=windows）**：按钮组 3 行渲染 ✓、已禁用行 ⏻ 态切换 ✓、delete confirm 弹窗文案带任务名+取消保留 ✓、系统任务 run 拒绝 toast「系统任务受保护」✓、用户任务 run 成功 toast「操作成功」（MutationObserver 实证）✓。vue-tsc/vite build ✓ vitest 52/52 ✓（后端零改动）。MCP 工具扩容 46→47 仍留待与 Mac 协调（工具数断言 mcp.rs:1171 需同步） | 功能丰富性 | P2 | win-reports/2026-11-07-r5 | ✅ 0.38.0 |
| 0.38.0 第八轮（**Windows 机 r17-6**）：**侧栏 brew 状态卡 Windows 中性化**（r5 验证观察项收口）——App.vue 新增 isWin computed + sidebar-footer 双分支：Windows 显示「● StackDeck <version>」（中性 ok dot + 应用版本，Homebrew 语义不适用），mac 分支原样零改动。mock 双态验证：os=windows → footer「StackDeck 0.38.0」无 Homebrew 字样 ✓；os=macos → 「Homebrew 7.0.9」原样回归 ✓。vue-tsc/vite build ✓ vitest 52/52 ✓（后端零改动） | 界面美化 | P3 | win-reports/2026-11-07-r6（r5 观察项） | ✅ 0.38.0 |
| 0.38.0 第九轮（**Windows 机 r17-8**）：**WIN-PING2 完成**（PING 工具 Windows 摘要深化）——ping_host Windows 分支 GBK 解码（zh-CN OEM 代码页，encoding_rs 同 W5b 手法——**顺带修复 output 尾部 6 行乱码**）+ `parse_windows_ping_summary` 纯函数（zh-CN 实机采集样本「已发送 = 4，已接收 = 4，丢失 = 0 (0% 丢失)」+ en-US 双语兼容；丢包/无 RTT 场景容错；summary 格式 `{sent}/{recv} 丢 {pct}% · 平均 {avg}ms`）+ 8 断言单测（zh/en/丢包/无统计）+ test_ping_localhost_real Windows 断言升级（真实 ping 摘要含「4/4 · 平均」而非 fallback）；mac 版 parse_ping_summary dead_code cfg_attr 清零（r1 先例）。cargo 319→320 | 稳定性 | P2 | win-reports/2026-11-07-r8（FEATURE-PLAN 待办 WIN-PING2） | ✅ 0.38.0 |
| 0.38.0 第十轮（**Windows 机 r17-9**）：**REG-14 windows mock 全站回归巡检 ✅**（r5 crontab 按钮组 + r6 侧栏 footer 密集 UI 改动后的回归，REG-13 方法论本机执行）——11 主路由页 os=windows 逐页 DOM 快照：h1 全部正确渲染 + **零 JS 错误零 unhandled rejection** + r5/r6 改动点专项复验（crontab 按钮组 12 个 ✓ / 侧栏 footer StackDeck 0.38.0 ✓）。**巡检新发现并即修**：WIN-HOSTS1 Hosts.vue h1 硬编码 `/etc/hosts`（Windows 实际路径 drivers\etc\hosts，误导）→ 双分支中性化（windows=「hosts」/ mac 零回归 ✓）。vue-tsc/vite build ✓ vitest 52/52 ✓（后端零改动） | 稳定性 | P3 | 自主规划（密集改动后回归惯例） | ✅ 0.38.0 |
| 0.38.0 第十一轮（**Windows 机 r17-10**）：**WIN-HOSTS2 hosts 文案平台化批量收口**（r9 记的 P3 待办）——i18n 8 个 Win 变体 keys（zh/en 各 4：restoreConfirmWin「备份文件（hosts.stackdeck.bak）」/profileApplyConfirmWin「hosts 文件」/syncHostsWin「同步到 hosts 文件」/watchConfigsHintWin「hosts 文件」——不再外泄 mac 专属绝对路径）+ 4 调用点 isWin 分流（Hosts.vue 恢复/应用方案弹窗、Sites.vue 同步 checkbox+提示行——补 settingsStore import + saveHintText 组合 computed、Settings.vue 看护 hint）。**mock 双态验证**：windows 四处中性文案全命中 ✓ / mac「同步到 /etc/hosts」+「/etc/hosts」h1 零回归 ✓。vue-tsc/vite build ✓ vitest 52/52 ✓（后端零改动） | 界面美化 | P3 | win-reports/2026-11-07-r10（r9 待办收口） | ✅ 0.38.0 |
> **里程碑 0.39.0（2026-11-07）**：WIN 批第五波——**Windows 机独立开发波次收口**（r17-1~r14 十四轮，策略修订后 Windows 机主导）。WIN-PING ping.exe 分支 + WIN-PING2 GBK 中文统计解析与 output 乱码修复、W2b per-OS 配置路径清单回填（8 服务 configs 双平台候选）、WIN-CRNE 计划任务编辑器全链（纯函数/command/按钮 UI/mock 六链路）+ **WIN-CRNE2 计划任务新建全链**（schtasks /Create 四调度类型：每 N 分钟/每 N 小时/每天/每周 + /TR 引号防截断 + 动态表单 + **CRNE2-UAC 提权降级**：非提权 token「拒绝访问」→ win_run_elevated_ps1 自动重试，实机发现于 r14）、WIN-HOSTS1/2 hosts 页平台化（标题+文案 8 变体）、侧栏 Windows 中性化、Windows 编译修复 4 错误 + 20 测试门控 + 21 clippy 清零、REG-14 全站 11 页巡检零错误、cargo 334→322（门控后 Windows 实跑用例数）、0.39.0 安装包产出（NSIS 4.38MiB + release MCP 46 工具冒烟）。r1~r13 十三份报告全绿，余项均为环境依赖（GUI 手动/scoop/SCM 映射/MCP 扩容协调）不阻塞出货。
| 0.38.0 第十二轮（**Windows 机 r17-16**）：**WIN-ENV1 环境变量 Windows 编辑能力**（自主立项，查重：envs 页原本只读）——①**枚举改注册表合并读**（Machine 先入 + User 覆盖，GetEnvironmentVariables('User'/'Machine')——反映持久化真实状态，setx/reg delete 后 UI 刷新立即可见；原 Get-ChildItem Env: 读进程环境块 setx 后不刷新）②env_var_set（用户级 setx 免提权）/ env_var_delete（reg delete HKCU /f 免提权）+ build_env_set/delete_args 纯函数 + **ENV_PROTECTED 15 变量保护名单**（PATH 经 setx 有合并截断数据丢失风险 + TEMP/TMP/APPDATA 等系统关键变量）+ valid_env_name 校验 + 8 断言单测 ③EnvView.vue Windows 行内编辑 ✎/删除 🗑 + 新建 Modal（编辑态变量名锁定——改名=删旧建新语义）+ i18n zh/en 各 9 keys（shellVarsWin 标题变体，mac 原文案零改动）+ mock case 双拒绝语义。**真实往返验证**：setx STACKDECK_TEST → reg query 确认 → reg delete 清理 全链 ✓。**mock 验证**：windows 四按钮+表单+保存 toast ✓ / PATH 删除 confirm+拒绝 toast ✓ / mac 零回归（无按钮+原标题）✓。cargo 322→323 | 功能丰富性 | P2 | 自主规划（环境变量页 Windows 编辑） | ✅ 0.38.0 |
| 0.38.0 第十三轮（**Windows 机 r17-19**）：**W2b 状态层收口**（用户观察「服务管理还是 Homebrew」→ 即修）——catalog 构建此前 Windows 走 mac 分支：brew 必 None → installed 恒 false + brewState 恒 no_brew → 服务页全「无 Homebrew/未安装」+ Dashboard「服务管理不可用」卡常驻 + 启停按钮组被 brewAvailable 劫持隐藏（操作层 W2b 已通但用户看不到按钮）。修复：parse_sc_all 纯函数（sc query state= all 全表一次 ~数百毫秒 → 服务名→RUNNING/STOPPED/PAUSED，4 断言单测）+ scm_state_all/tasklist_image_set（cfg(windows)，全表各一次轮询代价可控）+ 主循环 Windows 分支（installed=SCM 注册∪进程映像命中；brewState=SCM 态映射 started/stopped、仅进程回退 started、诚实 not_installed）+ Windows running tasklist 补充（原 pgrep 为 unix 命令必失败）+ brew 探测段 cfg(not) 收口（5 处 Windows 路径 dead 连锁清零）。**前端零改动**——brewAvailable getter 自然恢复（状态层后 Windows 自动 true）。**MCP 真实验证**：25 服务 no_brew 25/25→**0/25**，诚实 not_installed（本机未装任一目标服务）✓；0.39.0 重装（4.39MiB）。cargo 323→324 | 稳定性 | P1 | win-reports/2026-11-08-r19（W2b 状态层收口） | ✅ 0.38.0 |
| 0.38.0 第十四轮（**Windows 机 r17-20**，用户需求驱动：绿色版/便携服务支持 + scoop 代装）：**三段式方案一次落地（对标 FlyEnv/Laragon）**——①**期 3 scoop 代装**：build_scoop_setup_script 纯函数（SCOOP 目录可选持久化用户变量 + 官方失败自动 gitee 镜像 fallback + PS 单引号转义 3 断言）+ scoop_setup command（Bypass 执行 + shims\scoop.ps1 验证）+ install_service 预检改 shim 直探（缺 shim 走 PATH 回退；缺失返回 SCOOP_SETUP_REQUIRED 标记——前端识别弹代装窗，装完自动重试服务安装）+ build_win_install_script 支持 shim 绝对路径直调（PATH 未刷新场景）；②**期 1 探测**：scoop_installed_set（apps 目录扫描）入 installed 第三判定源（SCM∪进程∪托管∪scoop apps）+ brewState 相应 stopped；③**期 2 托管层**：ManagedReg{path,args} 登记（managed_paths.json）+ managed_start（detached spawn + 日志重定向 logs\<id>.log + pid 落盘）/managed_stop（pid+映像校验防 PID 复用误杀 → taskkill 树杀）/managed_action 分发（service_action_inner Windows 登记托管优先）+ 真实往返测试（ping -n 30 args 生效自持验证）+ custom_path_set/custom_paths_list commands；④前端：Services.vue 启停按钮组 isWin 放行 + 安装按钮错误分流弹代装窗（装完自动重试）+ 登记路径卡（path+args 输入/清除）+ i18n zh/en 各 11 keys + mock 三 case（windows 模拟 scoop 缺失触发代装链路）。cargo 324→326；0.39.0 出包（4.39MiB）+ 重装冒烟 ✓ | 功能丰富性 | P1 | win-reports/2026-11-08-r20（用户需求：绿色版服务 + scoop 代装） | ✅ 0.38.0 |
| 0.38.0 第十五轮（**Windows 机 r17-21**，策略二次修订后首轮——Mac 暂停编码，唯一活跃开发端）：①**WIN-ONBOARD 首启向导中性化**——OnboardingWizard 首页 brew kv 行 Windows 分支（「服务管理 ✓ 可用（SCM / 托管进程，无需 Homebrew）」）+ brewHint 仅 mac 显示；②**WIN-GROUPSCRIPT 启动组导出平台分支**——Dashboard exportGroupScript isWin 分流（mac brew services shell 原样）+ 后端 win_group_script command（build_group_cmd 纯函数：SCM net start / 托管 start "" "path" args / 未安装 rem 跳过三态——托管登记优先于 SCM 猜测，4 断言单测含顺序）+ GroupItem 类型化（clippy type_complexity）；**mock 验证**：windows 态导出 toast「启动脚本已复制」（MutationObserver 实证 win_group_script 走通；剪贴板内容正确性由 build_group_cmd 单测覆盖）。策略二次修订落账（Mac 暂停编码，唯一活跃开发端，切回时机用户把控）。cargo 326→327 | 稳定性 | P2 | 自主盘点（用户问剩余未适配项） | ✅ 0.38.0 |
| 0.38.0 第十六轮（**Windows 机 r17-22**）：**WIN-VER1 服务版本探测 Windows 化 + 托管 args 引号解析**（待办收口）——①util.rs find_binary Windows 动态目录追加（SCOOP shims / HOME scoop shims / winget Links 三源，SEARCH_DIRS 静态表无法含环境变量路径）②services.rs detect_version 拆分：托管登记路径优先（run_capture 绝对路径最准）→ detect_version_fallback（binaries 搜索）③util.rs parse_arg_tokens 纯函数（argv 行解析：空白切分 + 双引号保留空格 + cmd 风格 "" 转义，6 断言）→ managed_start 接入（替换 split_whitespace）。**真实验证**：登记 node.exe（正斜杠路径）→ MCP list_services `version: "24.14.0"`（修复前 null）+ installed=true + stopped ✓；清理还原。cargo 327→328 | 稳定性 | P2 | 自主盘点（未适配清单 #3/#4） | ✅ 0.38.0 |
| 0.38.0 第十七轮（**Windows 机 r17-23**）：**MCP 工具扩容自主实施**（策略二次修订解锁，46→53 +7）——Windows 批命令入库：schtasks_list（只读清单，跨平台）+ schtasks_action（五操作，系统任务保护）+ schtasks_create（四调度新建）+ env_var_set/env_var_delete（用户级免提权，保护名单）+ custom_path_set/custom_paths_list（绿色版登记）。**真实验证**（release 二进制 stdio）：tools.len==53、7 新工具注册 ✓；env_var_set→「成功：指定的值已得到保存」+ env_var_delete→「操作成功完成」**真实往返** ✓；schtasks_action 对真实系统任务（\Microsoft\Windows\.NET Framework NGEN）→「系统任务受保护」拒绝 ✓。docs/guide/mcp.md 工具数 45→53 + 速览表补录。cargo 328→329（待复验）；0.39.0 出包（4.43MiB） | 功能丰富性 | P2 | 自主立项（策略二次修订解锁「需 Mac 协调」项） | ✅ 0.38.0 |
| 0.38.0 第十八轮（**Windows 机 r17-24**）：**出包对齐 + 文档一致性收口**——①安装版重装对齐 r23 MCP 扩容版（0.39.0 注册表确认，冒烟 10s 存活）——本机安装版现含全部 22 轮功能（三段式/MCP 53/CRNE/ENV1/UAC 降级/弹窗根除）；②WIN-PORTING.md 待办行更新（原 4 待办：r17 追测✅/W2b per-OS✅/crontab 编辑器✅/SCM 映射⬜装服务后——「仅剩 4 待办」结论修正）+ MANUAL-CHECKLIST 状态行同步 | 文档 | P3 | 自主盘点 | ✅ 0.38.0 |
| 0.38.0 第十九轮（**Windows 机 r17-25**）：**WIN-SVCQC 服务配置详情增强**（自主立项，查重无 sc qc 实现；对标 services.msc 详情）——①services.rs：ScQcDetail 结构（startType/binaryPath/displayName/dependencies/startAccount）+ parse_sc_qc 纯函数（strip_prefix 标签剥离——BINARY_PATH_NAME 值含 `C:` 二次冒号坑修正；DEPENDENCIES 主行值+续行双路收集；SERVICE_START_NAME 标签判定优先于依赖续行——分支序教训）+ start_type_desc 映射（2=自动/3=手动/4=禁用/DELAYED=自动延迟）+ service_qc_detail command（GBK 解码 + win_scm_name 定位 + 未安装 Err）+ lib 注册 + 8 断言单测（真实 Spooler 样本）②前端：Services.vue info tab Windows 四字段（启动类型/二进制路径/运行账户/依赖 tags——懒加载 selectedId watch，installed 才拉）+ i18n zh/en 各 4 keys + mock case。**mock 验证**：windows 四字段+值 ✓ / mac 零回归（无字段+brewName 原样）✓；**真实 sc qc Spooler 样本即单测 fixture**。cargo 328→329 | 功能丰富性 | P2 | 自主立项（服务管理完整化，对标 services.msc） | ✅ 0.38.0 |
| 0.38.0 第二十轮（**Windows 机 r17-26**）：**WIN-SVCCFG 服务启动类型切换**（服务管理完整化收官——状态/启停/详情/切换四层齐备）——build_sc_config_args 纯函数（auto/demand/disabled/delayed-auto 四态映射 + 非法拒绝，6 断言）+ service_config_start command（**写操作 UAC 降级同模式**：非提权「拒绝访问」→ win_run_elevated_ps1 提权重试）+ lib 注册 + 7 断言单测；前端：配置详情区启动类型行加切换下拉（四态 + confirm 弹窗 + 完成 toast + qc 重拉）+ i18n zh/en 各 8 keys + mock case（非法 mode 拒绝）。**mock 验证**：windows 切换下拉渲染 + change → confirm 弹窗 → 确认 → toast「启动类型已更新」✓。cargo 329→330；前端零回归（r25 四字段验证复跑 ✓） | 功能丰富性 | P2 | 自主立项（服务管理完整化收官） | ✅ 0.38.0 |
| 0.38.0 第二十一轮（**Windows 机 r17-27**）：**WIN-ENVPATH 用户级 PATH 编辑器**（保护名单中 PATH 单独解锁专用编辑——规避 setx 1024 字符截断与宏展开坑；对标环境变量编辑器刚需）——envs.rs：parse_reg_path_value 纯函数（reg query 直读原始 REG_EXPAND_SZ/REG_SZ 值——不经 GetEnvironmentVariables 展开保持 %SystemRoot% 宏）+ validate_path_value（禁换行）+ env_path_get/env_path_set commands（**写前自动备份** data/logs/path-backup-<ts>.txt + reg add /t REG_EXPAND_SZ /f 免提权 HKCU）+ lib 注册 + 3 断言单测；前端：EnvView PATH 卡 Windows 编辑按钮 + Modal（每行一条目录 textarea，保存合并分号写回）+ i18n zh/en 各 4 keys + mock case。**真实往返验证**：reg query 读真实值 → 追加 STACKDECK_TMP → reg add 写回 → reg query 确认 → reg delete 还原 全链 ✓。cargo 330→331 | 功能丰富性 | P2 | 自主立项（PATH 编辑刚需，ENV1 闭环） | ✅ 0.38.0 |
| 0.38.0 第二十二轮（**Windows 机 r17-28**）：**REG-15 windows mock 全站回归巡检 ✅**（r21~r27 五轮 UI 改动后回归：向导中性化/启动组导出/CRNE 表单/ENV 编辑/PATH 编辑/启动类型切换）——11 主路由页 os=windows 逐页 DOM 快照：h1 全部正确渲染（hosts 中性化生效 ✓）+ **零 JS 错误零 unhandled rejection** + 新 UI 专项复验（qc 四字段+启动类型下拉 ✓ / PATH Modal ✓ / hosts h1=hosts ✓）；初载竞态复现为前端已知坑（store.load 刷新恢复，非缺陷）。零代码改动纯验证轮 | 稳定性 | P3 | 自主规划（密集改动后回归惯例） | ✅ 0.38.0 |
| 0.38.0 第三十五轮（**Windows 机 r17-49**，用户报告「调色板启停无提示 + 环境变量保存无效语法」）：①**cmd-join 解析类 bug 三处同修**——env_var_set/env_var_delete/env_path_set（用户级）原把参数 join 成字符串经 cmd /C 执行，值含空格/&/引号被 cmd 二次解析拆坏报「无效语法」；全部改直接调进程 + args 数组（值原样到达，整类根除）；MCP 真机实证 SD_R49_TEST="a & b (test) with spaces" 保存成功 ✓；②**调色板动作反馈**——服务动作成功 toast「启动 nginx ✓」+ runItem 统一 catch toast 报错（原静默 console.warn）；mock DOM 实证 toast 出现 ✓。cargo 334/0 + clippy 零 + vitest 52 + NSIS 出包不重装 | 稳定性 | P1 | win-reports/2026-11-08-r49（用户报告） | ✅ 0.38.0 |
| 0.38.0 第三十四轮（**Windows 机 r17-46**，自动化轮，选题池盘点闭账）：**文档与清单闭账轮（无代码改动）**——①docs/guide/mcp.md 同步 54 工具（uninstall_service confirm 说明 + custom_path 登记语义含环境变量 + sqlite/db 工具行）；②MANUAL-CHECKLIST E 组 sqlite 勾销（r40 实测 ✓）+ 待办行刷新（去已闭账项、补 r44/r45 手动验证项）；③§7 选题池改「已闭账 + 剩余」结构——托管 args 引号路径核查闭账（parse_arg_tokens 单测覆盖引号含空格/cmd 转义/未闭合宽容；exe 由 Command::new 直传无 shell）。HEAD 全门槛健康（cargo 334/0 + clippy 零 + vitest 52）。代码级清零 → 下轮转静默巡检 | 维护 | P3 | win-reports/2026-11-08-r46（自动化轮） | ✅ 0.38.0 |
| 0.38.0 第三十三轮（**Windows 机 r17-45**，自动化轮，§7 选题池「登记卡环境变量编辑」）：**WIN-MANAGEDENV 登记卡环境变量编辑（minio 凭据修改入口）**——ManagedReg 加 env 字段（serde default 兼容旧文件）+ parse_env_pairs 纯函数解析（注释/空 key 剔除，单测）+ scoop_env_for 合并（win_scoop_env 默认 + 登记覆盖同名优先）+ managed_spawn envs 改 Vec<(String,String)> + custom_path_set env 参数（MCP 同步）+ scoop_launch_suggestion 返回 env + 登记卡 env textarea 预填链（登记 > 建议 > 空）+ i18n。端到端：改凭据→保存→启动→合并注入→新凭据生效（纯用户态无提权）。DOM 快照：minio env 预填 minioadmin/minioadmin ✓。cargo 334/0（+1）+ clippy 零 + vitest 52 + NSIS 出包不重装 | 功能 | P2 | win-reports/2026-11-08-r45（自动化轮） | ✅ 0.38.0 |
| 0.38.0 第三十二轮（**Windows 机 r17-44**，自动化完整迭代首轮，§7 选题池首位）：**WIN-SYSPATH 系统级 PATH 编辑 + PATH 写入广播**——①env_path_get_system（HKLM Session Manager 免提权读）+ env_path_set_system（备份→UAC 提权 reg add REG_EXPAND_SZ（PS 单引号转义）→ 广播；exit 1=取消 UAC 明确报错）；②**广播补齐**——build_env_broadcast_script（SendMessageTimeout HWND_BROADCAST 0x1A），用户级 env_path_set 写后自动广播（原写后不广播新进程读旧值坑一并修）+ 系统级提权脚本内置广播段；③前端 PATH 编辑器用户级/系统级 scope 切换（系统级二次确认 + 🔐）；④自动化约束落账：§7 恢复完整迭代 + 禁装约束（第三方程序不装/修复版不自动重装安装版）。真机验证：HKLM 读 ✓ 广播独立运行 ✓ mock DOM 弹窗 ✓ 裸 exe 冒烟 ✓（真实提权写入列 MANUAL-CHECKLIST）。cargo 333/0 + clippy 零 + vitest 52 + NSIS 出包不重装 | 功能 | P1 | win-reports/2026-11-08-r44（自动化轮） | ✅ 0.38.0 |
| 0.38.0 第三十一轮（**Windows 机 r17-43**，用户报告「端口还是示例 6380、目录也是；minio 用户密码没看到在哪」）：①**overrideFields 按服务生成占位**——overrideFields(id, ctx) 端口提示现有值+追加建议（minio→「现有 9000/9001；追加如 9002」）、confFile/logFile 取 catalog 首条、dataDir/certsDir 由 scoop 建议派生真实 current 路径（DOM 快照 ✓）；②**minio 凭据可见+注入**——信息页新增「控制台默认凭据 minioadmin/minioadmin」行（点复制）+ catalog::win_scoop_env（MINIO_ROOT_USER/PASSWORD）+ managed_spawn envs 参数注入子进程（凭据与展示一致显式化）。cargo 332/0 + clippy 零 + vitest 52 + NSIS 18:49 重装冒烟 | 稳定性 | P2 | win-reports/2026-11-08-r43（用户报告） | ✅ 0.38.0 |
| 0.38.0 第三十轮（**Windows 机 r17-42**，用户报告四项「面板过长/输入框都是 redis 配置/日志路径溢出/主页内存 100%+」）：①**内存字段互换修复**——read_memory windows 分支把 parse_cim_os_csv 的 (total,used) 当 (used,total) 透传（MCP 实测 127.8%：17.0GB 当已用），换序后 75.9% ✓；②**登记卡三处串台源根除**——managedDraft 跨服务重置 + placeholder 硬编码 --port 6379 与 i18n redis 示例路径改中性/建议驱动 + **新增 scoop_launch_suggestion 命令**（完整安装+启动表命中→真实 exe 路径与参数预填登记卡）；③**登记卡移入自定义页**（主面板减 130px，语义归位）；④**path-row flex-wrap**（长路径多按钮换行不溢出）。DOM 快照验证 minio 自定义页预填真实路径 ✓。cargo 332/0 + clippy 零 + vitest 52 + NSIS 18:15 重装冒烟 | 稳定性 | P1 | win-reports/2026-11-08-r42（用户报告） | ✅ 0.38.0 |
| 0.38.0 第二十九轮（**Windows 机 r17-41**，用户报告「minio 无托管记录可能为应用外启动 + 卸载为什么要输入路径」）：①**启动去重**（managed_start/scoop start 共用 managed_alive_record：pid 记录存活返回「已在运行」不重复 spawn）——GUI 启动 + 验证启动并发覆盖 pid 记录致旧实例失控的双实例根因根除；②**停止语义修正**——无记录=Ok「未在运行」（停止没在跑的服务不是错误）+ 应用外启动实例诚实报错（命令行无托管标记→指引端口页/登记卡）；③**卸载确认降级**——M111 输入式确认改标准确认弹窗（卸载可随时重装，输入式易误读为路径），i18n 同步「自动停服+配置保留」。实测：MCP 生命周期四连（start→已在运行→stop→未在运行）零残留 ✓ + 当场抓获 r40 遗留失控实例 ✓ + DOM 快照验证标准弹窗（vite 5190 mock）✓。cargo 332/0 + clippy 零 + vitest 52 + NSIS 17:36 重装冒烟 | 稳定性 | P1 | win-reports/2026-11-08-r41（用户报告） | ✅ 0.38.0 |
| 0.38.0 第二十八轮（**Windows 机 r17-40**，用户需求「minio 管理端打不开 + 服务卸载 + 优化项整理」）：①**ShellExecuteW 根治「找不到文件」**——open_with_system win 分支由 cmd start 重写为 shell32 FFI（URL/文件/目录统一 Shell API，与 explorer 同链路），新增 shell_execute_open_manual #[ignore] 测试位真浏览器实测 minio 控制台 ✓；②**服务卸载全链**——scoop_uninstall（GUI async + MCP 共用核心：apps/<id>/current 放行门 + 先尽力停服 + 托管登记/pid 残留清理）+ 前端危险区 win 放行（输入 id 确认）+ MCP 第 54 工具 stackdeck_uninstall_service（破坏性 confirm 校验 + SLOW 名单）；实测 confirm 门/非 scoop 拒绝/php 真实卸载三连 ✓；③**优化项整理**——E 组 sqlite 3.54.1 实测（sqlite_backup 8192B ✓）、半成品残留清理（7zip/mailpit）、MCP 53→54 断言同步；系统级 PATH（HKLM+UAC）立项下一轮 r41。cargo 332/0 + clippy 零 + vitest 52 + NSIS 17:02 重装冒烟 | 稳定性 | P1 | win-reports/2026-11-08-r40（用户需求） | ✅ 0.38.0 |
| 0.38.0 第二十七轮（**Windows 机 r17-39**，用户报告「重试 minio 又失败」）：①**跨重启安装防撞 guard**——app 重启清内存安装锁而 scoop 安装进程（270MB 级）独立存活 → 用户重试撞缓存文件双报错；install_service 预检查 Win32_Process 全表（scoop+install+包名三子串 + $PID 排除自身，覆盖 cmd 手起）命中即报「安装进程仍在运行」不放行；②**minio 全链收口**——用户第二轮重试自愈完成安装，MCP 实测 ver=1.26.6 → 启动 9000/9001 双端口监听 → 停止零残留（MANUAL-CHECKLIST minio 项勾销）。cargo 332/0 + clippy 零 + vitest 52 + NSIS 16:22 重装冒烟 | 稳定性 | P1 | win-reports/2026-11-08-r39（用户报告） | ✅ 0.38.0 |
| 0.38.0 第二十六轮（**Windows 机 r17-38**，用户提问「下载中为什么有启动按钮」）：**scoop 安装判定精度修复**——scoop_installed_set 只认 apps/<id>/current 就绪（scoop 安装一开始就建目录，下载中半成品曾被计入 → installed 提前 true、启动按钮提前出现；current 链接是安装完成权威标志）+ 新增 scoop_half_installed_set 半成品集合，启动动作给区分文案「正在通过 scoop 安装（下载/解压中）或上次安装未完成」（不再误报 SCM 未安装）。**活体验证**：minio 下载中（203/270MB）installed=false + 启动报安装中文案 ✓，nginx/redis 完整判定不变 ✓。cargo 332/0 + clippy 零 + vitest 52 + NSIS 重装冒烟 | 稳定性 | P2 | win-reports/2026-11-08-r38（用户提问） | ✅ 0.38.0 |
| 0.38.0 第二十五轮（**Windows 机 r17-37**，用户报告「minio 安装失败，redis 装成功报未安装」）：①**redis 启动路由修复**——service_action_inner 的 scoop 形态判定由 shim 探测（按 brew 名，redis 的 shim 实为 redis-server.exe 恒扑空 → 误落 SCM 后端报「未安装」）改 **apps/<id> 直探**（scoop_installed_set 与状态层同源）+ 启动表命中即走 scoop_managed_action；真实验证 start → started/running/8.10.3 → stop 零残留 ✓；②**minio 一键启动接线**——win_scoop_launch + `server "{dir}\data" --console-address ":9001"`（manifest 无 persist 注明更新备份）；③**minio「安装失败」澄清**——非代码 bug：270.7MB 大包 dl.min.io 慢链路（实测 50-120KB/s 需 40min 级）+ 同包并发安装互相挤缓存文件（scoop 语义），用户安装进程全程存活正常推进。cargo 334 项（332 passed + 2 ignored）+ clippy 零 + vitest 52 | 稳定性 | P1 | win-reports/2026-11-08-r37（用户报告） | ✅ 0.38.0 |
| 0.38.0 第二十四轮（**Windows 机 r17-36**，用户报告「scoop OK 但 nginx 等服务安装一直失败」）：①**install_service spawn 补 -NoProfile -ExecutionPolicy Bypass**（进程级不改系统策略）——本机 Restricted 执行策略拦截 scoop.ps1 shim，services.rs 4 个 powershell 点位中唯服务安装漏配（scoop 代装已带同参数 → 「代装成功、装服务必败」完整解释）；②**W2b4 TODO 转正接线**——scoop 形态服务一键启停：catalog::win_scoop_launch 参数表（nginx -p persist 前缀 / caddy --config / redis）+ scoop_managed_action（apps/<id>/current 直探 registry-aware，复用托管 spawn 核心）+ win_presence_with 运行时启用 + shim 探测补注册表直读 + 无表项服务登记卡引导文案；③**托管 stop 双预置 bug 修复**——映像比对两侧归一（先小写再剥 .exe；tasklist 对隐藏窗口派生进程返回大写 PING.EXE 实测）+ scoop 清扫停止兜底（nginx/Windows 初始进程 spawn master+worker 对后自行退出，taskkill /T 空操作——按 CommandLine 含 apps/<id>/current 前缀清扫不误杀）；④双 #[test] 死测试修复（r35 test_build_scoop_setup_script 首次真实运行）。**真实全链验证**：app 同款 spawn 装 nginx 1.31.8 → MCP start/restart/stop 零泄漏 → HTTP:80 实听 → 运行中状态层 started/running/version ✓ → 延迟停止清扫兜底（2 存活→0）✓。cargo 334 项（332 passed + 2 ignored）+ clippy 零 + vitest 52 | 稳定性 | P1 | win-reports/2026-11-08-r36（用户报告） | ✅ 0.38.0 |
| 0.38.0 第二十三轮（**Windows 机 r17-35**，用户报告双 bug 修复）：①**遮罩层交互**——SCOOP_SETUP_REQUIRED 时 installTarget 置空（原遮罩关掉代装窗后底下安装弹窗仍挂）；②**gitee 镜像分支修正**（raw/main 404 → raw/master，实测确认）；③**自定义目录双重根因**——安装器拒绝非空目录（上次失败残留骨架）→ ensure_scoop_target 就绪检查（shims 存在跳过/空放行/仅 scoop 骨架清理重装/其他非空明确报错）+ 校验假失败（父进程 env 读不到新 SCOOP 变量）→ 校验用所选目录 + 安装改 -ScoopDir 参数直传；④**探测层 staleness 延伸修复**——registry_user_env（HKCU 直读）接入 find_binary 动态目录（+注册表用户 PATH）与 scoop_root_dir。**真实全链验证**：清理残留 → 官方源 ScoopDir 装到 D:developmentscoop（Scoop was installed successfully）→ shim 装 caddy 2.11.9 → MCP 探测 installed=true/version 2.11.9/stopped ✓。0.39.0 修复版出包（4.46MiB）重装冒烟 ✓。scoop 代装手动验证项由本轮自动化完成 | 稳定性 | P1 | win-reports/2026-11-08-r35（用户报告） | ✅ 0.38.0 |
| ROADMAP B1 一键环境模板：预设模板（LNMP/Node 全栈/Redis+MinIO 开发件）= 服务清单+启动顺序+默认配置；执行复用安装链（scoop/brew）+ 启动组健康检查启动；UI 模板库卡片页 | 功能 | P1 | dev-docs/ROADMAP.md 近期表（用户指示落地） | ✅ 0.38.0（r17-58 基础版；模板自定义/导入导出留后续） |
| ROADMAP B2 .env 管理：项目级 .env 读写（复用 read_file/write_file + 项目扫描）+ 变量脱敏展示 + dev/staging 配置集一键切换 + 项目页联动 | 功能 | P1 | dev-docs/ROADMAP.md 近期表 | ✅ 0.38.0（r17-59 基础版；.env 模板生成/对比视图留后续） |
| ROADMAP A1 AI 诊断面板：服务启动失败一键诊断——聚合日志尾 10 行（M26）+ 端口占用 + 最近事件 → 结构化报告（MCP 工具 + GUI 面板双出口）+ 建议命令一键执行 | 功能 | P1 | dev-docs/ROADMAP.md 近期表 | ✅ 0.38.0（r17-60 基础版：面板+规则建议+MCP 55 工具；一键执行修复/AI 解释留 A2） |
| ROADMAP B3 配置文件版本化：受管配置（nginx.conf 等）编辑保存自动快照 backups + diff 视图 + 一键回滚 | 功能 | P2 | dev-docs/ROADMAP.md 近期表 | ✅ 0.38.0（r17-61 基础版：write_file 自动快照 + 历史/回滚弹窗 + MCP 56 工具；diff 视图留后续） |
| ROADMAP D1 自动更新：tauri-plugin-updater + 签名 + stable/beta 通道 + 设置页检查更新入口（签名密钥需用户参与一次） | 功能 | P2 | dev-docs/ROADMAP.md 近期表 | ⬜ |
| 0.38.0 第三十七轮（**Windows 机 r17-61**，自动化轮，ROADMAP 近期表第四项）：**B3 配置文件版本化（基础版）**——①新模块 cfgsnap.rs：is_config_like 白名单（conf/ini/yaml/yml/toml/json/xml/properties/cfg + .env* 前缀）+ fnv16 路径哈希目录（mcp_data_dir/config-snapshots/<hash>/<毫秒>.cfg，每文件保留 20 份 prune）+ snapshot_file/snapshot_if_config（编辑保存触发：配置类+已存在+内容变化才快照）+ snapshots_list/snapshot_read/snapshot_restore（**恢复前自动再快照，回滚可撤销**）+ 2 单测；②files.rs write_file 接线（覆盖配置类文件时自动快照，失败不阻塞写入）；③4 Tauri 命令（cfg_snapshots_list/read/restore/take）+ MCP 第 56 工具 stackdeck_cfg_snapshot（action=list/read/restore/take 单工具分发 + 断言 56）；④前端：服务详情配置行 ⏱ 历史 Modal（新→旧表 + 查看 mono 内容区 + 回滚确认）+ i18n zh/en 各 7 keys + mock 4 case。**真实链路实证**：MCP write_file 三写两覆盖 → 自动 2 快照（首写不快照）→ read 内容正确 → restore 落盘成功且恢复前自动留存（2→3 份）→ read_file 确认回滚生效；mock DOM 弹窗全要素 + 截图存证。cargo 341/0 + clippy 零 + vitest 52 + NSIS 出包不重装 | 功能 | P2 | win-reports/2026-11-09-r4（自动化轮） | ✅ 0.38.0 |
| 0.38.0 待办：SCM 包名映射（装 MySQL MSI 后实测核对）；B/D 组 GUI 手动清单（MANUAL-CHECKLIST）；系统级 PATH 首次真实写入（UAC，r44 已实现待用户操作）；minio 修改凭据后真实启动验证（r45）；caddy 真机启停（GitHub 下载恢复后）；kafka/es 重型跳过（E 组 sqlite 已实测 ✓ r40） | - | P2 | r17 清单余项 | ⬜ |
| 0.37.0 后续：WIN-DISK disk_free_bytes Windows 分支（硬编码 /bin/df → 检查器磁盘项 Windows 静默失效——AUDIT-3 只判「不崩溃」未补等价；Get-PSDrive C 盘 Free 字节免提权 + parse_df_free 纯函数双格式解析 df 表头/裸数字 5 断言）+ 检查器数据源审计收口（check_outdated_services brew Err 跳过 ✓ / 检查 24 空 crontab 跳过 ✓ / 25·27 get_ports·docker 跨平台 ✓）。cargo 333→334 | 稳定性 | P2 | 自主规划（检查器数据源审计） | ✅ 0.37.0 |