// HTTP 请求历史（F16）：localStorage，最新在前，去重上限 20（sqlHistory 同构）
export interface HttpHistoryItem {
  method: string
  url: string
  status: number
  ts: number
}

const KEY = 'httpHistory'
const CAP = 20

export function loadHttpHistory(): HttpHistoryItem[] {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '[]')
  } catch {
    return []
  }
}

export function pushHttpHistory(method: string, url: string, status: number) {
  const list = loadHttpHistory().filter(
    (x) => !(x.method === method && x.url === url)
  )
  list.unshift({ method, url, status, ts: Date.now() })
  localStorage.setItem(KEY, JSON.stringify(list.slice(0, CAP)))
}
