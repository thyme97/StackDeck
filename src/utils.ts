// 通用小工具

/// 统一的错误文案：剥掉 Tauri invoke 错误的 "Error: " 前缀
export const errText = (e: unknown): string =>
  String(e).replace(/^Error:\s*/, '')

/// 行数据转 CSV：含逗号/引号/换行的字段加引号（引号翻倍），其余原样
export function toCsv(columns: string[], rows: string[][]): string {
  const esc = (cell: string) =>
    /[",\n]/.test(cell) ? `"${cell.replace(/"/g, '""')}"` : cell
  return [columns.map(esc).join(','), ...rows.map((r) => r.map(esc).join(','))].join('\n')
}
