// WCAG 对比度计算（H23）：零依赖纯函数。
// 相对亮度按 WCAG 2.x 公式（sRGB 线性化），对比度 = (L1+0.05)/(L2+0.05)，范围 1~21。

/** #rgb / #rrggbb（可带 #）→ [r,g,b]；非法返回 null */
export function parseHex(hex: string): [number, number, number] | null {
  let h = hex.trim().replace(/^#/, '')
  if (/^[0-9a-fA-F]{3}$/.test(h)) h = h.split('').map((c) => c + c).join('')
  if (!/^[0-9a-fA-F]{6}$/.test(h)) return null
  return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16)]
}

/** 相对亮度（WCAG 2.x） */
export function luminance(hex: string): number | null {
  const rgb = parseHex(hex)
  if (!rgb) return null
  const [r, g, b] = rgb.map((v) => {
    const c = v / 255
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4)
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}

/** 对比度 1~21；任一颜色非法返回 null */
export function contrastRatio(a: string, b: string): number | null {
  const la = luminance(a)
  const lb = luminance(b)
  if (la == null || lb == null) return null
  const [hi, lo] = la >= lb ? [la, lb] : [lb, la]
  return (hi + 0.05) / (lo + 0.05)
}

export interface WcagLevels {
  ratio: number
  aaNormal: boolean
  aaLarge: boolean
  aaaNormal: boolean
  aaaLarge: boolean
}

/** WCAG 等级判定：正文 AA ≥4.5 / 大字号 AA ≥3 / 正文 AAA ≥7 / 大字号 AAA ≥4.5 */
export function wcagLevels(a: string, b: string): WcagLevels | null {
  const ratio = contrastRatio(a, b)
  if (ratio == null) return null
  return {
    ratio,
    aaNormal: ratio >= 4.5,
    aaLarge: ratio >= 3,
    aaaNormal: ratio >= 7,
    aaaLarge: ratio >= 4.5
  }
}
