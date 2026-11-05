# win-reports — Windows 测试报告目录

> 本目录由 **Windows 测试机独占写入**（含自动化轮询任务）；Mac 端只读，永远不要往这里写文件。
> 协同规范全文见 [`../dev-docs/WIN-COLLAB.md`](../dev-docs/WIN-COLLAB.md)。

## Windows 侧用法

1. 复制 `TEMPLATE.md` → 命名 `YYYY-MM-DD-r<N>-<短hash>.md`（N 为当日轮次，从 1 起）
2. 填写报告；**「被测 commit:」行保持模板固定格式**（完整 40 位 sha，自动化靠它判断新提交）
3. 收尾：`git add win-reports/` → commit → push（被拒先 `git pull --rebase origin main`）

规则提醒：

- 截图**不入库**，存本机 `D:\project\StackDeck-win-shots\`，报告里只写文件名
- 禁止 `git add -A` / `git add .`，只 add 本目录
- 某层测试失败后，后续层级标「未执行」

## Mac 侧用法

- 正常 `git pull` 即可带回报告，看文件名最大的那份
- 每轮 Windows 相关改动（commit 带 `[win]` 前缀）请在 commit message 尾部附 `WIN-VERIFY:` 逐条清单，Windows 冒烟时会逐项对照回答
- 报告全绿即可打 `v*` tag 走 CI 出包
