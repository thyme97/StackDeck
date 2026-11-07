// portWatch 纯函数：关注端口状态差分（首帧基线/上线/下线/新关注端口不算变化）
import { describe, expect, it } from 'vitest'
import { diffPortStates } from '../composables/portWatch'

describe('diffPortStates', () => {
  it('首帧 prev=null 只建基线不出变化', () => {
    const r = diffPortStates(null, [3000, 5173], new Set([3000]))
    expect(r.changes).toEqual([])
    expect(r.next.get(3000)).toBe(true)
    expect(r.next.get(5173)).toBe(false)
  })

  it('上线/下线变化各报一条', () => {
    const prev = new Map([
      [3000, false],
      [5173, true]
    ])
    const r = diffPortStates(prev, [3000, 5173], new Set([3000]))
    expect(r.changes).toContainEqual({ port: 3000, up: true })
    expect(r.changes).toContainEqual({ port: 5173, up: false })
    expect(r.changes).toHaveLength(2)
  })

  it('新关注端口（prev 无记录）不算变化', () => {
    const prev = new Map([[3000, true]])
    const r = diffPortStates(prev, [3000, 8080], new Set([3000, 8080]))
    expect(r.changes).toEqual([])
    expect(r.next.get(8080)).toBe(true)
  })

  it('状态不变零变化', () => {
    const prev = new Map([
      [3000, true],
      [5173, false]
    ])
    const r = diffPortStates(prev, [3000, 5173], new Set([3000]))
    expect(r.changes).toEqual([])
  })
})
