// json2ts 纯函数测试（H16）
import { describe, expect, it } from 'vitest'
import { jsonToTs } from '../utils/json2ts'

describe('json2ts', () => {
  it('基础：原始字段 + 嵌套对象展开 + null', () => {
    const r = jsonToTs(
      'user',
      JSON.stringify({ id: 1, name: 'a', tags: ['x', 'y'], meta: { depth: 2, opt: null } })
    )
    expect(r.error).toBe('')
    expect(r.code).toContain('export interface UserMeta {')
    expect(r.code).toContain('depth: number')
    expect(r.code).toContain('opt: null')
    expect(r.code).toContain('tags: string[]')
    expect(r.code).toContain('meta: UserMeta')
    // 父接口在子之后（输出顺序不敏感，只断言两者都存在）
    expect(r.code).toContain('export interface User {')
  })

  it('同形对象数组合并为单一接口（无冗余 union）', () => {
    const r = jsonToTs('Cart', JSON.stringify({ items: [{ sku: 'a', qty: 1 }, { sku: 'b', qty: 2 }] }))
    expect(r.error).toBe('')
    expect(r.code).toContain('items: CartItems[]')
    expect(r.code).not.toContain('|')
    expect(r.code.match(/export interface CartItems \{/g)?.length).toBe(1)
  })

  it('混合原始类型数组输出 union；空数组 unknown[]', () => {
    const r = jsonToTs('M', JSON.stringify({ vals: [1, 'a'], empty: [] }))
    expect(r.code).toContain('(number | string)[]')
    expect(r.code).toContain('empty: unknown[]')
  })

  it('根为数组输出 type 别名；根名非法字符清洗为 PascalCase', () => {
    const r = jsonToTs('my-list', JSON.stringify([1, 2]))
    expect(r.code).toBe('export type MyList = number[]')
  })

  it('特殊键名加引号', () => {
    const r = jsonToTs('R', JSON.stringify({ 'weird-key': 1, '2x': true }))
    expect(r.code).toContain('"weird-key": number')
    expect(r.code).toContain('"2x": boolean')
  })

  it('非法 JSON 返回 error', () => {
    const r = jsonToTs('R', '{oops')
    expect(r.code).toBe('')
    expect(r.error).toContain('JSON 解析失败')
  })
})
