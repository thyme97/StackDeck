// F27：sqlHistory / httpHistory composable 测试（localStorage stub）
import { beforeEach, describe, expect, it } from 'vitest'

// vitest node 环境无 localStorage——内存 stub
class MemStorage {
  private m = new Map<string, string>()
  getItem(k: string) {
    return this.m.has(k) ? this.m.get(k)! : null
  }
  setItem(k: string, v: string) {
    this.m.set(k, String(v))
  }
  removeItem(k: string) {
    this.m.delete(k)
  }
  clear() {
    this.m.clear()
  }
}

beforeEach(() => {
  ;(globalThis as unknown as { localStorage: unknown }).localStorage = new MemStorage()
})

describe('sqlHistory', () => {
  it('dedupes and caps at 20, newest first', async () => {
    ;(globalThis as unknown as { localStorage: MemStorage }).localStorage.clear()
    const mod = await import('../composables/sqlHistory')
    for (let i = 0; i < 25; i++) mod.pushSqlHistory(`SELECT ${i}`, 'mysql:t')
    let h = mod.loadSqlHistory()
    expect(h.length).toBe(20)
    expect(h[0].sql).toBe('SELECT 24')
    expect(h[1].sql).toBe('SELECT 23')
    // 去重：同 SQL 重新 push 提到最前
    mod.pushSqlHistory('SELECT 10', 'mysql:t')
    h = mod.loadSqlHistory()
    expect(h[0].sql).toBe('SELECT 10')
    expect(h.filter((x) => x.sql === 'SELECT 10').length).toBe(1)
  })
})

describe('httpHistory', () => {
  it('dedupes same method+url and caps at 20', async () => {
    ;(globalThis as unknown as { localStorage: MemStorage }).localStorage.clear()
    const mod = await import('../composables/httpHistory')
    for (let i = 0; i < 22; i++) mod.pushHttpHistory('GET', `http://x/${i}`, 200)
    let h = mod.loadHttpHistory()
    expect(h.length).toBe(20)
    expect(h[0].url).toBe('http://x/21')
    // 同 method+url 去重
    mod.pushHttpHistory('GET', 'http://x/5', 404)
    h = mod.loadHttpHistory()
    expect(h[0].url).toBe('http://x/5')
    expect(h[0].status).toBe(404)
    expect(h.filter((x) => x.url === 'http://x/5').length).toBe(1)
  })
})
