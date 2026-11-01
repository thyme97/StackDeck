# MCP Server

StackDeck 内置 stdio MCP 服务器（39 个工具），AI 客户端可直接管理本地环境。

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
| stackdeck_list_services / service_action | 服务目录与启停 |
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
| … | 备份 / 事件 / 快照 / 配置校验等 |

全部工具经 smoke 测试（结构合法、无漏分发）。
