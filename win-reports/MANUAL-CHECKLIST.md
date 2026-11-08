# Windows 侧手动验证清单（r17-17 建，2026-11-08 r17-24 状态更新）

> 以下项需要 GUI 交互 / UAC 弹窗确认 / 真实服务安装，自动化无法点击或改变机器环境，按页组织供一次性手动实测。
> 自动化已验证的部分标 ✅（数据层/纯函数/mock 层）；手动只补「真实交互」最后一公里。
> 每完成一项在 [ ] 打 x，并在对应轮次报告补记结果。

## 前置

- [x] 安装 0.39.0 安装包（2026-11-08 重装修复版：r17-18 终端无限弹窗根除——AllocConsole 隐藏控制台，45s 长跑 conhost 零新增实测；含 r16 WIN-ENV1）：`src-tauri/target/release/bundle/nsis/StackDeck_0.39.0_x64-setup.exe`，装于 %LOCALAPPDATA%\StackDeck
- [x] 安装版对齐最新包（2026-11-08 r17-24 重装：r20 三段式绿色版支持 + r23 MCP 扩容 53 工具，DisplayVersion 0.39.0 注册表确认）——服务页「程序路径登记」/「一键安装 scoop」/ 计划任务按钮在本安装版全部可用

## 设置页（D 组余项）

- [ ] 自启开关往返：开 → 注册表 HKCU\...\Run 出现条目 → 关 → 消失（自动化已验 autostart_list 读取 ✓，开关增删待手动）
- [ ] 检查更新卡：未配 updater 时应显示「打开 Releases 页」直达按钮（UPD-1）

## crontab 页（WIN-CRNE 全链余项）

- [ ] 行内操作按钮真实执行：▶ run / ⏹ end / ⏸ disable / ⏻ enable（每次操作后 schtasks /Query 对照状态；系统任务按钮应报「系统任务受保护」）
- [ ] 🗑 删除按钮：confirm 后 schtasks /Query 确认消失
- [ ] ＋ 新建任务：UAC 提权弹窗（非提权 token 下「拒绝访问」→ 自动 UAC 重试，r14 实现）→ 确认后 schtasks /Query 确认创建；测试后 schtasks /Delete 清理

## 端口 / 项目 / 站点页（B 组余项）

- [ ] 端口页：复制结束命令（win=taskkill /F /T /PID）；关注端口事件与服务归属
- [ ] 项目页：终端打开（cmd /K 新窗口弹出并定位目录）；日志/目录打开（explorer /select 定位）
- [ ] 站点页：浏览器打开；mkcert -install UAC 弹窗（提权 helper 首次实机）
- [ ] 全站每个复制按钮：粘贴核对中文不乱码（WIN-COPY 数据层已验 ✓，按钮逐一确认）

## 环境变量页（WIN-ENV1 余项）

- [ ] 新建/编辑变量真实 setx：保存后重开应用确认持久化（mock 已验 ✓；真实链路 setx→reg query→delete 已验 ✓）
- [ ] PATH 等保护名单变量：编辑/删除按钮应报「系统关键变量，禁止编辑/删除」

## 服务页（r17-36 W2b4 scoop 一键启停余项）

- [ ] minio 真机启停（r17-37 待办）：scoop 安装完成后（270MB 下载 + shim/current 阶段）服务页启动 → 9000/9001 端口监听 → 停止零残留（redis/nginx 已实测 ✓）
- [ ] caddy 真机启停：下载恢复后 scoop install caddy → 服务页启动/停止（nginx 已实测 ✓；caddy 表项 `run --config "{dir}\Caddyfile"` 待验——需先放一个 Caddyfile）
- [ ] GUI 全链复测：服务页 nginx 安装 → 启动 → 状态变绿（started/running）→ 停止（r36 为 MCP/后端实测，GUI 按钮链路待用户复测）
- [ ] 无表项 scoop 服务（如 mysql）点启动应显示登记卡引导文案（非 SCM 报错）

## 环境依赖项（不装重型服务则跳过）

- [x] E 组：SQLite 工具实测（r40：scoop sqlite 3.54.1 已装，sqlite_backup 对测试库出 8192B 备份 ✓）
- [ ] SCM/scoop 包名映射回填：装任一 mysql/redis/memurai 后服务页核对 SCM 名映射（W2b2 初版清单待实机）
- [ ] 检查 26 devcache：装 npm/pip 并产生 >5GB 缓存后体检扫描出真实大小

## 已知预期行为（非 bug）

brew 维护卡 / PHP 扩展 / Quick Look / 数据库危险区在 Windows 隐藏；工具箱 env 分类 6 项；openFiles 显示 0（tasklist 降级）；无 Docker Desktop 时检查 27 静默跳过。
