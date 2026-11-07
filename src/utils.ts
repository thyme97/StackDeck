// 通用小工具

/// 统一的错误文案：剥掉 Tauri invoke 错误的 "Error: " 前缀
export const errText = (e: unknown): string =>
  String(e).replace(/^Error:\s*/, '')

/// 行数据转 CSV：含逗号/引号/换行的字段加引号（引号翻倍），其余原样
// DIAG-1：单服务诊断聚合文本（报障/AI 排障输入；格式固定便于下游解析）
export function buildDiagLines(
  svc: { id: string; version: string | null; running: boolean; installed: boolean; ports: number[] },
  res: { cpu: number; memMb: number } | null,
  logTail: string | null,
  logPath: string | null
): string[] {
  const lines: string[] = []
  lines.push(`StackDeck 服务诊断 — ${svc.id}`)
  lines.push(`版本: ${svc.version ?? '—'} | 状态: ${svc.running ? '运行中' : '停止'} | 已安装: ${svc.installed ? '是' : '否'}`)
  lines.push(`端口: ${svc.ports.join(', ') || '—'}`)
  if (res) {
    lines.push(`CPU: ${res.cpu.toFixed(1)}% | 内存: ${res.memMb.toFixed(0)} MB`)
  }
  if (logTail && logTail.trim() && logPath) {
    lines.push(`日志尾 (${logPath}):
${logTail.trim()}`)
  }
  return lines
}

export function toCsv(columns: string[], rows: string[][]): string {
  const esc = (cell: string) =>
    /[",\n]/.test(cell) ? `"${cell.replace(/"/g, '""')}"` : cell
  return [columns.map(esc).join(','), ...rows.map((r) => r.map(esc).join(','))].join('\n')
}

/// 相对时间（H19）：刚刚 / N 分钟前 / N 小时前 / N 天前（>7 天回退本地日期时间）
export function timeAgo(ms: number, t: (k: string, p?: Record<string, string | number>) => string): string {
  const diff = Date.now() - ms
  if (diff < 60_000) return t('time.justNow')
  if (diff < 3_600_000) return t('time.minAgo', { n: Math.floor(diff / 60_000) })
  if (diff < 86_400_000) return t('time.hourAgo', { n: Math.floor(diff / 3_600_000) })
  if (diff < 7 * 86_400_000) return t('time.dayAgo', { n: Math.floor(diff / 86_400_000) })
  return new Date(ms).toLocaleString()
}
