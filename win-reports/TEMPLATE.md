# Win 测试报告 {YYYY-MM-DD}-r{N}

- 被测 commit: {完整40位sha}（{短hash} "{subject}"）
- 触发方式: 自动轮询 / 手动会话
- 测试机环境: Windows 11 x64 · rustc {版本} · node {版本} · npm {版本}

## 结论速览

| 层级 | 内容 | 结果 | 耗时 |
| --- | --- | --- | --- |
| L0 | 同步（pull + npm install） | PASS | |
| L1a | cargo check | | |
| L1b | vitest 单测 | | |
| L2a | vue-tsc + vite build | | |
| L2b | tauri build（exe / NSIS） | | |
| L3 | 最小冒烟（进程存活 10s） | | |

结果填 PASS / FAIL / 未执行。产物（构建成功时）：`src-tauri/target/release/...` 列出实际路径。

## WIN-VERIFY 清单对照

> 抄录被测 commit message 中的 WIN-VERIFY 清单，逐项标注 PASS / FAIL / 未测；无清单则写「本轮无清单」。

| # | 验证项 | 结果 | 备注 |
| --- | --- | --- | --- |
| 1 | | | |

## 失败详情

> 每个失败层：报错原文（含 file:line，编译错误给第一段完整 error）+ 复现命令。无失败写「无」。

## 冒烟记录

> 启动行为、窗口/托盘现象、异常截图文件名（存于本机 D:\project\StackDeck-win-shots\，不入库）。未做冒烟写「未执行」。

## 建议修复方向

> 给 Mac ZCode 的提示；全绿写「无，可进入下一轮」。
