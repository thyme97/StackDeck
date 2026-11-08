# MCP Server

StackDeck 内置 stdio MCP 服务器（56 个工具），AI 客户端可直接管理本地环境。

## 接入

```json
{
  "mcpServers": {
    "stackdeck": {
      "command": "/Applications/StackDeck.app/Contents/MacOS/stackdeck",
      "args": ["--mcp"]
    }
  }
}
```

## 工具速览

| 工具 | 说明 |
| --- | --- |
| stackdeck_list_services / service_action / service_diagnose / uninstall_service | 服务目录 / 启停 / 诊断（状态+端口+日志+建议） / 卸载（破坏性，需 confirm 与 id 一致） |
| stackdeck_list_sites / open_site | 站点与打开 |
| stackdeck_list_ports / probe_port | 端口与探活 |
| stackdeck_read_hosts / write_hosts | hosts 读写（提权） |
| stackdeck_get_crontab / save_crontab | 计划任务 |
| stackdeck_list_versions / service_resources | 版本与资源 |
| stackdeck_diagnostics / checkup_scores / checkup_diff_report | 体检与健康分 |
| stackdeck_cron_next / cron_describe | cron 解析 |
| stackdeck_s3_buckets / s3_objects | S3 对象存储 |
| stackdeck_docker_ps / compose_projects | Docker 与 Compose |
| stackdeck_read_file / write_file | 受限文件读写 |
| stackdeck_cfg_snapshot | 配置文件版本历史：list/read/restore/take（write_file 覆盖配置类文件自动快照，每文件保留 20 份） |
| stackdeck_schtasks_list / schtasks_action / schtasks_create | Windows 计划任务：清单 / 操作（run/end/enable/disable/delete）/ 新建（系统任务受保护） |
| stackdeck_env_var_set / env_var_delete | Windows 用户级环境变量设置 / 删除（免提权，系统关键变量受保护） |
| stackdeck_custom_path_set / custom_paths_list | 绿色版服务程序路径/参数/环境变量登记 / 清单（登记后走托管启停） |
| stackdeck_autostart_list / cleanup_old_reports | 自启项清单 / 旧报告清理 |
| stackdeck_sqlite_backup / db_query / db_tables 等 | SQLite 备份 / 数据库查询 / 表清单 |
| … | 备份 / 事件 / 快照 / 配置校验等 |

全部工具经 smoke 测试（结构合法、无漏分发）。
