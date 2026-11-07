# WIN-COLLAB — 双机协同规范（Mac 开发 ↔ Windows 编译测试）

> 状态：**2026-11-07 策略修订（用户指示）**——Windows 机从「只编译测试报告」升级为「**Windows 适配开发 + 编译测试验证**」，与 Mac 共同开发；自动化任务已按新策略重建（每隔 20 分钟，见 §7）。旧「Windows 不写代码」条款作废，以本文修订后版本为准。
> 关联文档：`dev-docs/WIN-PORTING.md`（移植技术路线与回填状态）；`win-reports/`（测试报告目录，Windows 独占写）。

## 1. 角色与写权限

| 机器 | 职责 | 写权限范围 |
| --- | --- | --- |
| Mac（ZCode） | G/M/FB 批与跨平台核心开发；读 Win 报告 → 修复 → push main | main 全部路径，**但永不写 `win-reports/`** |
| Windows（ZCode） | **WIN 批主导实施**（Windows 深度适配开发 + 实机数据回填 + Windows 侧 bug 直接修复，不再「只报告不修」）+ 编译、测试、冒烟、出报告 | `win-reports/` + WIN 适配相关代码（src/、src-tauri/、docs/、dev-docs/） |

## 2. 数据流

```
Mac ZCode（G/M/FB 批）──push──► origin/main ◄──push── Windows ZCode（WIN 批开发 + 报告）
     ▲                                                  │
     └─────读报告 → 修复 → push◄──origin/main◄──pull--rebase─┘
全绿后打 v* tag → GitHub Actions build.yml 自动出 dmg / NSIS 双平台包
```

## 3. 三条铁律

1. 分工边界：Windows 主导 WIN 批（Windows 深度适配）实施与 Windows 侧 bug 修复；G/M/FB 批与跨平台核心重构仍归 Mac——Windows 遇到非 WIN 范围问题只记录到 win-reports/，不实施。
2. **目录所有权单向划分**：`win-reports/` 归 Windows 独占写、Mac 永不写；代码路径双方都可写但各自主导自己的批次；push 前 `git pull --rebase origin main`，rebase 冲突 abort 保留现场，**绝不强推、绝不改历史**。
3. **验证门槛不过不提交不推送**：cargo test 全绿 + clippy 零告警 + npm run build 通过；UI 改动 mock 模式验证。**禁止安装重型服务（MySQL/PostgreSQL/Redis/Docker 等）做验证**——只用 mock 与项目自带测试，依赖真实服务的行为按预期降级断言。

## 4. Git 纪律（Windows 侧标准动作）

```
# 开轮：拿代码
git pull --rebase origin main
npm install --no-audit --no-fund

# …WIN 批实施 + 测试（见 §5）…

# 收尾：出报告 + 提交
git add <本轮实际修改的具体路径>              # 禁止 git add -A；工具链噪音（lockfile version 回写）先 checkout -- 恢复
git commit -m "feat(win): …"                  # conventional commits；报告 commit: test(win): report <日期>-r<N> <短hash>
git pull --rebase origin main && git push     # push 被拒时重试一次；rebase 冲突 abort 保留现场，本轮不推
```

- Windows 永不 merge、不改历史、不强推；提交限定本轮 WIN 工作与报告相关文件。
- Mac 端无需特殊操作：正常 `git pull` 即可带回最新报告与 WIN 批代码，看文件名最大的报告。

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

## 7. 自动化任务定义（**2026-11-07 已按新策略重建**）

- 触发周期：**每 20 分钟**（2026-11-07 用户指示，替代旧 30 分钟测试轮询任务 automation-4fd4a3a1，旧任务已删除）。
- 行为：Windows 侧看护 + 迭代开发——续跑中断工作 → pull → 按本文件追测清单/FEATURE-PLAN WIN 批选题 → 实施 → 验证门槛 → 报告 → 提交推送。
- 运行状态：任务 automation-ccb41bb2（2026-11-07 启动）；**内嵌提示词可能滞后，各轮运行先读本文件、以本节原文为准**。
- **锁规则沿用 §5**：锁文件 40 分钟内存在则跳过本轮；禁止安装重型服务验证（见 §3 铁律 3）。

CronCreate 参数：

```
title:       StackDeck Win 迭代开发轮（每隔20分钟）
cron:        */20 * * * *   （intervalUnit=minute, interval=20）
recurring:   true
prompt:      ↓ 下方提示词原文照抄
```

自动化提示词原文（创建时逐字使用，不在此改写逻辑；要改先改本文件再删旧任务重建）：

```
这是 StackDeck 双机协同中 Windows 侧的看护 + 迭代开发任务（2026-11-07 用户指示：本机从「只编译测试报告」升级为「Windows 适配开发 + 编译测试验证」，Windows 机主导 WIN 批收尾，与 Mac 共同开发）。Git Bash 环境，仓库即当前工作区根目录。

【必读优先】动手前先完整阅读 dev-docs/WIN-COLLAB.md（协同规范，选题优先级/铁律/锁规则以其最新版为准，含 §7 本定义与 §11 追测清单）与根目录 AGENTS.md（本机规则，不入库）；本提示词与两文件冲突时一律以文件为准。

【职责一：续跑】先检查是否有被中断的未完成工作（Todo 未完成项、代码已改未验证、报告未写完未推送、git 未提交改动、锁文件未清理）。有则从中断处继续做完，再进入职责二。

【职责二：按计划迭代开发】每轮：
1. 锁检查：锁文件 /c/Users/Administrator/.zcode/stackdeck-win-test.lock，若存在且修改时间距今不足 40 分钟，本轮直接结束；否则创建/覆盖。本轮任何结束路径都先删除锁文件再退出；每完成一个阶段 touch 一次。
2. 同步：git pull --rebase origin main（rebase 冲突则 abort 保留现场、删锁结束并说明）；npm install --no-audit --no-fund（lockfile 未变时秒级）。
3. 选题优先级：① dev-docs/WIN-COLLAB.md 中未完成的 Windows 实测清单（当前为 §11 r17 八组追测清单——逐组实测，每组给 ✅/❌ + 报错原文 + file:line；涉及 cfg(windows) 的项本机实测是唯一把关，需要真实服务安装/GUI 交互的项标「待手动」并说明）；② dev-docs/FEATURE-PLAN.md WIN 批未完成项（P1→P2→P3）与 WIN-PORTING.md 待办（SCM/scoop 包名映射回填、W2b per-OS 配置路径清单、crontab Windows 编辑器——依赖实机的数据由本机采集回填）；③ win-reports/ 最新报告中未修复的 ❌ 项——本机直接修复，不再转交 Mac；④ 其他批次 Windows 相关项。立项前 grep 后端命令名+前端视图双查重避免重复；每轮实施 1~3 项，小步迭代；跨平台核心重构（mac 共享代码大改）不实施，记录到 win-reports/ 建议 Mac 处理。
4. 实施注意：Windows 专有代码用 cfg(windows) 门控，mac 行为零改动；serde 字段与前端 camelCase 对齐；#[tauri::command] 不定义在 crate 根模块；测试样例含引号用 raw string r#"..."#；批量编辑脚本锚点必须 grep 实际内容且唯一。
5. 验证门槛（全部通过才算完成；失败先修复再继续）：cd src-tauri && cargo test 全绿 + cargo clippy 零告警；npm run build（vue-tsc + vite）通过；UI 改动用浏览器 mock 模式验证——vite 必须在项目根目录启动、端口 5190（5173/5174 被占用），验证用 evaluate 关键词 + DOM 快照，截图超时改用快照。**禁止安装重型服务（MySQL/PostgreSQL/Redis/Docker/PHP-FPM 等）做验证**——只用 mock 与项目自带测试；依赖真实服务的行为按预期降级断言。
6. 时间允许时 npx tauri build 出 exe + 最小冒烟（启动等 10 秒进程存活即 PASS 并结束进程；启动即退记 FAIL）；产物路径写进报告。
7. 完成后：dev-docs/FEATURE-PLAN.md 对应项打 ✔（新增项先立项再实施，标注来源与优先级）；按 win-reports/TEMPLATE.md 写报告（命名 <日期 YYYY-MM-DD>-r<N>-<短hash>.md，N 为当日已有报告数加一；「被测 commit:」行完整 40 位 sha 固定格式不得改动；截图按 §6 存本机 shots 目录不入库，报告里只写文件名）。
8. 提交：git add 本轮实际修改的具体路径（src/ src-tauri/ dev-docs/ win-reports/ docs/ 等，禁止 git add -A）；conventional commits（Windows 相关打 [win] 前缀或 win scope；报告 message：test(win): report <日期>-r<N> <短hash>）；工具链噪音（package-lock.json version 字段回写等）不提交，git checkout -- 恢复。版本政策：0.x 预发布线，版本号只在里程碑收口时小幅递增且不得超过 1.0.0，递增时同步 package.json / tauri.conf.json / Cargo.toml / mock appInfo。git push 被拒时 git pull --rebase origin main 重试一次；再拒或 rebase 冲突则 abort 保留本地改动不推送、删锁结束并说明——绝不强推、绝不改历史。
9. 结束：删锁，用简短文字汇报——本轮迭代项、验证结果、git 状态（提交号或未提交原因）；失败项说明原因，不留损坏代码。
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
| MSVC Build Tools | ✅ `D:\development\VS2022BuildTools`（0.39.0 出包验证 ✓） |
| WebView2 | ✅ Win11 内置 |
| npm 依赖 | ✅ 已装，前端基线全绿（build + vitest 52/52） |
| **Windows 机开发波次（2026-11-07 策略修订后）** | ✅ r17-1~r17 共 16 轮报告全绿（`win-reports/2026-11-07-r1~r16`）——r17 八组追测 + WIN-PING/PING2 + W2b per-OS + WIN-CRNE 全链 + WIN-HOSTS1/2 + REG-14 巡检 + WIN-ENV1 + 0.39.0 出包；手动余项汇总 `win-reports/MANUAL-CHECKLIST.md` |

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
