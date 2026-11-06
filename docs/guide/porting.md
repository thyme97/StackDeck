# Windows 适配说明

macOS 是当前主平台。Windows 移植已完成依赖盘点（`dev-docs/WIN-PORTING.md`）与接口抽象：

## 已就绪

- `ServiceBackend` trait（macOS = BrewBackend；Windows 首批 ScmBackend/ScoopBackend 实现位）
- `util::platform`：hosts 路径 / 提权脚本 / lsof 探测的平台决策点
- `find_binary` 支持 `.exe` 与 PATH 扫描
- CI workflow（macOS + Windows matrix）已就绪，push 后即生效

## 0.35/0.36 实现进度（2026-11-07）

Windows 深度适配已大规模落地（全部经双机测试机 r1~r16 报告验证编译与构建）：

- **服务控制**：ScmBackend（`sc query/start/stop` + 常见服务名映射）
- **观测层**：netstat -ano 端口 / CIM 系统信息 / PSDrive 磁盘 / tasklist 资源采样（内存）
- **一键安装**：scoop 分支 + scoop 预检（where.exe）
- **系统操作**：UAC 提权 hosts 写入、mkcert -install 提权、磁盘清理回收站（SendToRecycleBin）
- **打开类**：URL/目录/文件全平台（cmd start / explorer /select）
- **网络**：注册表系统代理读写、HTTP 探活（curl.exe）、DNS 查询（Resolve-DnsName）
- **计划任务**：schtasks 只读清单（CP936/GBK 解码 + 系统任务过滤）
- **自启动**：注册表 Run 键枚举（HKCU/HKLM）
- **MCP**：autostart_list 双机自启查询（45 工具）

## 首版降级原则

18 项功能按 **可用（9）/ 替代（7）/ 隐藏（2）/ 后续（1）** 处理：

- 替代：`sc`/scoop 服务、`netstat -ano` 端口、UAC 提权 hosts、scoop/winget 安装
- 隐藏：Quick Look、PHP 扩展管理
- 详见 dev-docs/WIN-PORTING.md 第七节
