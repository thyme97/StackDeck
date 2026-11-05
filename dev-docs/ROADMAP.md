# StackDeck 开发路线图

> 基线：**v1.0.0（149 轮迭代）** · 更新：2026-11-06
> **版本体系（2026-11-06 用户指示）**：尚未正式上线，版本回退 0.x 预发布线（当前 **0.36.0**），后续迭代保持在 1.0.0 以下；1.0.0 保留给正式上线。
> 节奏：1.0 稳定里程碑达成；后续按 G 批滚动（FEATURE-PLAN.md）
>
> **v1.0 达成快照**：cargo test 244 + vitest 12 + MCP 39 工具 smoke + 全站 UI 巡检，clippy 零告警；36 项自主规划（F 批）+ 方向调整五批（A~E）全部收口；DMG/CI 通道就绪。

## 历史基线（v0.7.2，已被 v1.0 覆盖）

- **服务管理**：21 服务/运行时目录、启停/安装/日志/配置/多版本切换/资源占用/Web 管理页直达、进程与端口归属校验（防同族误报）
- **站点**：vhost 生成、hosts 托管块、mkcert SSL、探活、PHP 依赖警告、nginx -t
- **工具**：端口(批量条)、hosts(表格/原始/撤销)、crontab(语义预览)、环境变量(应用级注入)、项目 dev server(进程组/日志)、工具箱 21 项
- **平台**：MCP 21 工具、托盘(状态/双语)、⌘K + 快捷键矩阵、启动组、服务可见性、导出导入、趋势线、Overlay 标题栏
- **质量**：64 测试、clippy 零告警、构建管线(app:build + app:dmg)、git 版本控制

## v0.8 — 诊断与数据安全（近期，2~4 周）

主题：从"工具集"到"产品"的关键一跃——让用户不用懂配置也能知道哪里坏了。

### 1. 诊断体检中心（核心）
- 新增 `diagnostics.rs`：可插拔检查器（trait `Checker` + 内置 12+ 项）
- 检查项：站点域名未注册 hosts / conf 语法无效 / php-fpm 未运行（PHP 站点）/ 端口冲突 / 启动组成员未安装 / 证书缺失 / PATH 失效目录 / 磁盘 <10% / brew 服务 error 态
- 每项输出：严重级别 + 描述 + 一键修复（串联已有能力：sync hosts / start service / mkcert / nginx -t）
- 前端：新「体检」页，健康分 + 问题清单 + 修复历史
- 验收：12 检查器各带单测；前端页面巡检通过

### 2. 配置变更快照与回滚
- 统一写入层 `writes.rs`：sites conf / hosts / crontab 写入前自动快照至 `snapshots/<timestamp>/`，保留最近 20 版
- 前端：变更历史列表 + 行级 diff 视图 + 一键恢复（复用提权写入）
- 验收：快照/恢复单测 + UI 走查

### 3. 通知与错误落盘
- tauri-plugin-notification：服务由运行→停止（非手动）时系统通知、安装完成通知
- 前端 errorHandler 写入 `logs/error.log` 滚动文件 + 设置页查看入口

## v0.9 — 分发与效率（中期，1~2 月）

1. **GitHub Actions CI**：cargo test + clippy + vue-tsc + tauri build，PR 门禁
2. **自动更新**：tauri-plugin-updater + 签名密钥 + releases JSON（依赖 GitHub Releases 渠道建立）
3. **站点深化**：per-site access/error 日志、自定义配置片段注入、站点复制
4. **PHP 扩展管理**：`php -m` 解析 + ini 可视化开关（限 brew php）
5. **项目增强**：框架识别（package.json deps 推断）+ 图标、dev server 启动后端口自动探测并生成可点击链接
6. **端口关注列表**：常用端口监控 + 占用/释放通知
7. **Homebrew 维护**：`brew cleanup` 预估释放空间 + 一键执行

## v1.0 — 稳定里程碑

- macOS 签名与公证（codesign + notarytool，需 Apple Developer ID）
- 首次启动引导向导（检测 brew → 推荐服务 → 创建第一个站点 → 配置启动组）
- 文档站（VitePress）
- 前端测试（Vitest 组件测试）+ tauri-driver E2E 冒烟
- 性能预算：冷启动 <1s、目录刷新缓存命中 <50ms

## v1.1+ — 长期方向

- **跨平台**：`ServiceProvider` trait 抽象服务层（brew → scoop/winget/apt/dnf），Windows 服务控制、Linux systemd；UI 层不变
- **插件机制**：前端动态面板 + Rust sidecar 命令注册
- **MCP 深化**：写能力（带确认协议）、MCP Resources（日志/配置暴露）、prompt 模板库（"诊断 502""加 SSL"标准工作流）

## 非目标

Docker 编排、远程服务器管理、数据库/Redis 图形客户端、云同步、多用户——保持本地环境管理器的产品边界。

## 风险与依赖

| 风险 | 影响 | 缓解 |
| --- | --- | --- |
| 自动更新需 GitHub 发布渠道 | v0.9 关键路径 | 先建 repo + CI；无渠道时只做本地版本检查 |
| updater 签名密钥保管 | 安全 | 密钥不入库，本地安全存储 |
| 跨平台工作量 | v1.1+ | trait 抽象先行，平台实现可拆分贡献 |
| nginx -t 需真实 nginx | 体检项部分降级 | 检查器需容错并标注"未安装跳过" |
