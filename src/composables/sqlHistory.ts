// SQL 查询历史（E 批）：localStorage 共享（数据库浏览 + SQLite 查看器），最新在前，去重上限 20
export interface SqlHistoryItem {
  sql: string
  target: string // 目标描述（如 mysql:myapp 或 /path/demo.db）
  ts: number
}

const KEY = 'sqlHistory'
const CAP = 20

export function loadSqlHistory(): SqlHistoryItem[] {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '[]')
  } catch {
    return []
  }
}

export function pushSqlHistory(sql: string, target: string) {
  const q = sql.trim()
  if (!q) return
  const list = loadSqlHistory().filter((x) => x.sql !== q)
  list.unshift({ sql: q, target, ts: Date.now() })
  localStorage.setItem(KEY, JSON.stringify(list.slice(0, CAP)))
}
