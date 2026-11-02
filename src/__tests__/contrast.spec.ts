// WCAG 对比度纯函数测试（H23）
import { describe, expect, it } from 'vitest'
import { contrastRatio, luminance, parseHex, wcagLevels } from '../utils/contrast'

describe('contrast', () => {
  it('parseHex：3/6 位与非法输入', () => {
    expect(parseHex('#ffffff')).toEqual([255, 255, 255])
    expect(parseHex('000')).toEqual([0, 0, 0])
    expect(parseHex('#00ff00')).toEqual([0, 255, 0])
    expect(parseHex('#12345')).toBeNull()
    expect(parseHex('zzzzzz')).toBeNull()
  })

  it('黑/白对比度 = 21；同色 = 1', () => {
    expect(contrastRatio('#000000', '#ffffff')).toBeCloseTo(21, 1)
    expect(contrastRatio('#123456', '#123456')).toBeCloseTo(1, 5)
  })

  it('亮度单调性：白 > 灰 > 黑', () => {
    const w = luminance('#ffffff')!
    const g = luminance('#808080')!
    const b = luminance('#000000')!
    expect(w).toBeGreaterThan(g)
    expect(g).toBeGreaterThan(b)
  })

  it('灰白 ≈ 3.95：大字号 AA 过、正文 AA 不过', () => {
    const r = contrastRatio('#808080', '#ffffff')!
    expect(r).toBeGreaterThan(3)
    expect(r).toBeLessThan(4.5)
    const lv = wcagLevels('#808080', '#ffffff')!
    expect(lv.aaLarge).toBe(true)
    expect(lv.aaNormal).toBe(false)
  })

  it('#767676 白对：正文 AA 过、AAA 不过（≈4.55:1）', () => {
    const lv = wcagLevels('#767676', '#ffffff')!
    expect(lv.aaNormal).toBe(true)
    expect(lv.aaaNormal).toBe(false)
  })

  it('非法颜色返回 null', () => {
    expect(contrastRatio('#fff', 'nope')).toBeNull()
    expect(wcagLevels('x', '#ffffff')).toBeNull()
  })
})
