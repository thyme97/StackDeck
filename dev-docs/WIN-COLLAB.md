# WIN-COLLAB — 双机协同规范（Mac 开发 ↔ Windows 编译测试）

> 状态：规范已落地；自动化任务**未启动**（启动参数与提示词原文见 §7，等用户确认后再创建）。
> 关联文档：`dev-docs/WIN-PORTING.md`（移植技术路线，Mac 维护）；`win-reports/`（测试报告目录，Windows 独占写）。

## 1. 角色与写权限

| 机器 | 职责 | 写权限范围 |
| --- | --- | --- |
| Mac（ZCode） | 全部代码编写与修改；读 Win 报告 → 修复 → push main | main 全部路径，**但永不写 `win-reports/`** |
| Windows（ZCode） | 编译、测试、冒烟、出报告；**不改任何代码** | **仅 `win-reports/`**（本次规范文件为一次性 bootstrap 例外，由用户授权） |

## 2. 数据流

```
Mac ZCode 写代码 ──push──► origin/main ──pull──► Windows ZCode 编译 + 测试
     ▲                                                  │
     └─────读报告 → 修复 → push◄──origin/main◄──push 报告┘
全绿后 Mac 打 v* tag → GitHub Actions build.yml 自动出 dmg / NSIS 双平台包
```

## 3. 三条铁律

1. main 上的一切代码变更只发生在 Mac；Windows 对 main 只 `git pull --ff-only`。
2. **目录所有权单向划分**：`win-reports/` 归 Windows 独占写、Mac 永不写；其余路径归 Mac、Windows 永不写。两边 rebase 在文件层天然无交集，冲突在结构上不会发生。
3. Windows 发现问题只报告不修：给出报错原文（含 file:line）+ 复现命令 + 建议修复方向，由 Mac ZCode 应用。

## 4. Git 纪律（Windows 侧标准动作）

```
# 开轮：拿代码
git pull --ff-only origin main
npm install --no-audit --no-fund

# …执行测试（见 §5）…

# 收尾：出报告
git add win-reports/                          # 只允许这个路径，禁止 -A / .
git commit -m "test(win): report <日期>-r<N> <短hash>"
git pull --rebase origin main && git push     # push 被拒时吞并 Mac 期间的提交再推
```

- Windows 永不 merge、不改历史、不动 `win-reports/` 以外的路径。
- Mac 端无需特殊操作：正常 `git pull` 即可带回最新报告，看文件名最大的那份。

## 5. 测试分级与锁

| 层级 | 内容 | 命令 | 说明 |
| --- | --- | --- | --- |
| L0 | 同步 | `git pull --ff-only` + `npm install` | lockfile 未变时秒级 |
| L1a | Rust 编译检查 | `(cd src-tauri && cargo check)` | 最先暴露编译错误 |
| L1b | 前端单测 | `npm run test`（vitest） | |
| L2a | 类型检查 + 前端构建 | `npm run build`（vue-tsc + vite） | |
| L2b | 整包构建 | `npx tauri build` | 产物 exe + NSIS；增量快 |
| L3 | 冒烟 | 启动 exe 观察存活 10s + 按本轮 WIN-VERIFY 清单逐项 | 自动化只做最小冒烟；完整冒烟在手动会话执行 |

某层失败即停止后续层，报告中失败的层之后的层级标「未执行」。

**锁规则**：任何测试执行（自动化或手动会话）开始前检查锁文件
`/c/Users/Administrator/.zcode/stackdeck-win-test.lock`——若存在且修改时间距今不足 40 分钟，本轮跳过；
否则以当前时间创建/覆盖。执行中每完成一层 `touch` 一次锁文件；结束（含任何提前退出路径）前删除。

## 6. 报告规范

- 位置 `win-reports/`，命名 `YYYY-MM-DD-r<N>-<短hash>.md`（N 为当日轮次，从 1 起）。
- 内容按 `win-reports/TEMPLATE.md` 填写。
- **头部「被测 commit:」行必须是完整 40 位 sha 且保持模板固定格式**——自动化轮询靠它判断是否出现新提交，不得改动该行结构。
- 失败层之后标「未执行」；截图默认**不入库**：存本机 `D:\project\StackDeck-win-shots\`（bash 路径 `/d/project/StackDeck-win-shots/`），报告里只写文件名。
- 全绿时结论速览全部 PASS，并在「建议修复方向」写「无，可进入下一轮」。

## 7. 自动化任务定义（**未启动**）

- 触发周期：每 30 分钟（暂定，可随时调整）。
- 行为：与最新报告基线对比后**无代码变更**（仅报告/文档差异）时 fetch + 比对后静默退出（约 5 秒）；有代码变更时自动执行 L0 → L1a → L1b → L2a → L2b → 最小冒烟，并自动推送报告到 `win-reports/`。
- 运行状态：任务 automation-4fd4a3a1（2026-11-06 启动）内嵌提示词为修订前文本，**以本文件提示词原文为准**（每轮运行先读本文件）；重建任务时按下方原文创建。
- **启动前置条件**：`rustc` / `cargo` 在 PATH 可用（Rust + MSVC 环境装完），否则首轮报告全是环境错误。
- **启动方式**：用户确认后，ZCode 调用 CronCreate 按下方参数创建。

CronCreate 参数：

```
title:     StackDeck Win 编译测试轮询（每30分钟）
cron:      */30 * * * *   （intervalUnit=minute, interval=30）
recurring: true
prompt:    ↓ 下方提示词原文照抄
```

自动化提示词原文（创建时逐字使用，不在此改写逻辑；要改先改本文件再重建任务）：

```
这是 StackDeck 双机协同的 Windows 编译测试轮询任务。仓库在 D:\project\StackDeck，Git Bash 环境。动手前先完整阅读仓库 dev-docs/WIN-COLLAB.md，严格遵守其中铁律。

最高约束：绝不修改、新增或删除 win-reports/ 以外的任何文件；绝不执行任何会改动代码的命令；git 写操作仅限「新增 win-reports/ 下的报告文件并推送」。

步骤：
1. 锁检查：锁文件为 /c/Users/Administrator/.zcode/stackdeck-win-test.lock。若存在且修改时间距今不足 40 分钟，本轮直接结束；否则以当前时间创建或覆盖它。本轮任何结束路径都先删除锁文件再退出。
2. 进入 /d/project/StackDeck，git fetch origin main，git rev-parse origin/main 记为目标 sha（完整 40 位）。
3. 判定是否有新工作：读 win-reports/ 下**按修改时间最新**（`ls -t` 取第一，勿用文件名字典序——r10 会排在 r9 之前）的报告，解析其「被测 commit:」行中的 40 位 sha 为基线。若无任何报告 → 有新工作，继续。否则执行 git diff --name-only <基线sha> <目标sha> -- . ":(exclude)win-reports/**" ":(exclude)dev-docs/**"：diff 为空（两提交间仅报告/文档变更，无代码）→ 删锁后静默结束，不产出任何东西；diff 非空 → 有新工作，继续。（修订 2026-11-06：①防 Windows 自身报告/文档提交触发空转；②排序改 mtime，修复 r10 字典序错位）
4. git pull --ff-only origin main，然后 npm install --no-audit --no-fund。每完成一层 touch 一次锁文件。
5. 依次执行并记录关键输出：
   a. cd src-tauri && cargo check —— 统计 error/warning 数；失败时完整抄录第一段 error（含 file:line）
   b. npm run test —— 记录用例通过/失败数；失败时抄录失败详情
   c. npm run build —— vue-tsc 类型检查 + vite 构建
   d. npx tauri build —— 记录 exe 与安装包产物路径
   任一层失败即停止后续层（报告中标「未执行」），进入第 6 步。
6. 若第 5 步全部成功，做最小冒烟：启动 src-tauri/target/release/ 下的 stackdeck.exe，等 10 秒检查进程仍存活——存活记 PASS 并结束该进程；启动即退或无进程记 FAIL。截图（仅失败或异常时）存 /d/project/StackDeck-win-shots/（不入库），报告里只写文件名。
7. 按 win-reports/TEMPLATE.md 撰写报告，命名 win-reports/<今日日期 YYYY-MM-DD>-r<N>-<短hash>.md，N 为当日已有报告数加一。报告头部「被测 commit:」必须是完整 40 位 sha，格式不得改动。用 git log 查看被测 commit 的 message，如有 WIN-VERIFY 清单则逐项对照填写。
8. 提交前若 git status --porcelain 显示 win-reports/ 以外存在本地改动（典型：npm install 对 package-lock.json 的回写，属工具链噪音），先 git checkout -- 这些文件恢复为 HEAD 内容；绝不提交或暂存 win-reports/ 以外的文件。然后 git add win-reports/ 并 commit（message：test(win): report <日期>-r<N> <短hash>），git push；若被拒，git pull --rebase origin main 后重试一次；仍失败则保留报告文件，结束并说明。
9. 删除锁文件，最后只输出一行本轮结论（各层 PASS/FAIL 摘要）。
```

## 8. Mac 侧配套约定

1. **`[win]` 标记**：Windows 相关改动的 commit message 打 `[win]` 前缀；无标记的提交 Windows 只跑 L1/L2 回归，不做细测。
2. **每轮验证清单**：Windows 相关改动在该轮 commit message 尾部附 `WIN-VERIFY:` 清单（逐条可验证项）。Windows 冒烟时逐项对照并在报告中回答 PASS / FAIL / 未测。清单放 commit message 里是为了不越目录所有权界线。
3. **出货前自检（建议）**：Mac 上 `rustup target add x86_64-pc-windows-msvc` 后，push 前跑 `cargo check --target x86_64-pc-windows-msvc`，可提前抓住大部分 Windows 编译错误，减少往返轮次。
4. **收尾发布**：某轮报告全绿后，Mac 打 `v*` tag，现有 `.github/workflows/build.yml` 自动产出双平台安装包，无需改动。

## 9. 调整与退出条款

- 出现以下任一信号，切换为独立 `win-test` 报告分支（成本为零）：push 冲突成为常态；需要大量二进制入库；要求 main 历史 100% 由 Mac 提交。
- 版本号冻结 v1.0.0 期间，报告与提交一律不带版本号，只用「日期-轮次」标识。
- 自动化周期 30 分钟为暂定值：嫌重可拉长，赶进度可缩短；改动走「改本文件 §7 → 删旧任务 → 按新参数重建」。

## 10. 环境状态（Windows 一次性准备）

| 项 | 状态 |
| --- | --- |
| Node v24.14.0 / npm 11.9.0 | ✅ |
| Git 2.55.0 | ✅ |
| Rust stable 1.99.1（MSVC 目标） | ✅ 自定义布局：RUSTUP_HOME/CARGO_HOME 均在 `D:\development\` |
| MSVC Build Tools | ✅ `D:\development\VS2022BuildTools`（链接验证待首个构建轮） |
| WebView2 | ✅ Win11 内置 |
| npm 依赖 | ✅ 已装（202 包），前端基线全绿（build + vitest 30/30） |
| 基线轮 | ✅ 2026-11-06-r1：工具链验证通过；cargo check 抓到 projects.rs 2 个 unix 专有 API 未门控（详见报告） |

## 11. r17 批量追测清单（2026-11-07 Mac 侧整理；r16=6b40962 之后 34 提交）

> Windows 机 pull 后按组验证，报告按组给 ✅/❌ + 报错原文 + file:line。涉及 cfg(windows) 的项 Mac 本地无法验证，Windows 实测是唯一把关。

| 组 | 提交 | 验证点 |
| --- | --- | --- |
| A 观测层采样 | b6a0f34 / 01cd85b / e4163c9 / 7409eb8 / 3e8ecee(uptime) / WIN-RES 0ec24fd | 服务详情 CPU（CIM 性能计数器）、内存（tasklist）、uptime（CIM CreationDate）；Dashboard 第 5 卡磁盘 IO KB/s（Get-Counter）；关注端口事件与服务归属（netstat 分发）；进程详情（tasklist 映像匹配，openFiles 显示 0 为预期降级） |
| B 打开/复制类（+WIN-KILLCMD 2411de9：端口页复制结束命令 win=taskkill /F /T /PID） | 81ca7a1 / 7918d9f / a19ad9c / 3e8ecee(终端) / fc46ba8(WIN-COPY) | 日志/目录打开（explorer）、删除进回收站、站点浏览器打开、项目终端打开（cmd /K）、**全站每个复制按钮**（诊断复制/命令复制——pbcopy 漏网修复验证）；mkcert -install UAC 弹窗 |
| C 体检 23~27（+WIN-DISK c 前缀：disk_free_bytes win=Get-PSDrive C 盘 Free 字节——检查器磁盘项恢复有效）（+WIN-DEVCACHE devcache.rs：Windows 缓存路径 %LOCALAPPDATA% 映射 + 无 du 递归求和 + cmd /C 清理执行——r17 重点验证 npm/pip 等扫描出真实大小） | 98ba07c / c680034 / e6ab664 / 920a945 / 55cceb8 / a81f364 | 体检跑通出报告；检查 26 devcache（Windows 扫描 npm/pip 缓存目录存在性）、检查 27 Docker exited（无 Docker Desktop 时静默跳过）；旧报告清理按钮；⚠ Windows 本地残留报告可能被清——先备份再测 |
| D 设置/自启/更新 | 342ab31 / 14d4194 / cfa0ad5 | Settings 自启卡开关（注册表 Run 增删）；检查更新（未配 updater 时应有 Releases 直达按钮） |
| E 工具箱平台过滤 | fc46ba8(W6) / a81f364(DBRESET/SQLITE/OPENSSL) | 工具箱侧边栏环境分类应显示 6 项（无 brew 维护）；⌘K 搜 brew 无工具结果；数据库页（mysql）无危险区；SQLite 工具装 scoop sqlite 后可用 |
| F 计划任务/环境变量 | W5b 已 r15 测 / CRN-1b f0ce410 | 计划任务页「立即备份」按钮（Windows 下预期降级提示或跳过） |
| G MCP 冒烟 | 04d31ae | stdio 冒烟 46 工具（tools.len()==46）+ Unknown 分发 |
| H 基线 | 98ba07c..a81f364 全量 | cargo test 全绿（Windows 视角编译=唯一 cross-check）；前端 build+vitest |

已知预期行为（非 bug）：brew 维护卡/PHP 扩展/Quick Look/数据库危险区在 Windows 隐藏；mock appInfo os=windows 时工具箱 env 分类计数 6。
