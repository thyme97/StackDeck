// httpHistory 纯逻辑：去重（method+url）、上限 20、最新在前、坏 JSON 容错
// vitest node 环境无 localStorage——内存 stub（history.spec 同款）
import { beforeEach, describe, expect, it } from 'vitest'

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
}
;(globalThis as Record<string, unknown>).localStorage = new MemStorage()

import { loadHttpHistory, pushHttpHistory } from '../composables/httpHistory'

describe('httpHistory', () => {
  beforeEach(() => localStorage.removeItem('httpHistory'))

  it('push 去重同 method+url 且最新在前', () => {
    pushHttpHistory('GET', '/a', 200)
    pushHttpHistory('POST', '/b', 404)
    pushHttpHistory('GET', '/a', 500)
    const list = loadHttpHistory()
    expect(list).toHaveLength(2)
    expect(list[0]).toMatchObject({ method: 'GET', url: '/a', status: 500 })
    expect(list[1]).toMatchObject({ method: 'POST', url: '/b' })
  })

  it('上限 20 条裁剪最旧', () => {
    for (let i = 0; i < 25; i++) pushHttpHistory('GET', `/u${i}`, 200)
    const list = loadHttpHistory()
    expect(list).toHaveLength(20)
    expect(list[0].url).toBe('/u24')
    expect(list.some((x) => x.url === '/u0')).toBe(false)
  })

  it('坏 JSON 返回空数组不抛错', () => {
    localStorage.setItem('httpHistory', '{oops')
    expect(loadHttpHistory()).toEqual([])
  })
})
