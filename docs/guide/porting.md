# Windows 适配说明

macOS 是当前主平台。Windows 移植已完成依赖盘点（`dev-docs/WIN-PORTING.md`）与接口抽象：

## 已就绪

- `ServiceBackend` trait（macOS = BrewBackend；Windows 首批 ScmBackend/ScoopBackend 实现位）
- `util::platform`：hosts 路径 / 提权脚本 / lsof 探测的平台决策点
- `find_binary` 支持 `.exe` 与 PATH 扫描
- CI workflow（macOS + Windows matrix）已就绪，push 后即生效

## 首版降级原则

18 项功能按 **可用（9）/ 替代（7）/ 隐藏（2）/ 后续（1）** 处理：

- 替代：`sc`/scoop 服务、`netstat -ano` 端口、UAC 提权 hosts、scoop/winget 安装
- 隐藏：Quick Look、PHP 扩展管理
- 详见 dev-docs/WIN-PORTING.md 第七节
