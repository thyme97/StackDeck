// markdown renderer 纯函数测试（F15）
import { describe, expect, it } from 'vitest'
import { escapeHtml, mdToHtml } from '../utils/markdown'

describe('escapeHtml', () => {
  it('escapes all five entities', () => {
    expect(escapeHtml('<a href="x">&\'</a>')).toBe(
      '&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;'
    )
  })
})

describe('mdToHtml', () => {
  it('renders headings/lists/code/links', () => {
    const html = mdToHtml('# T\n\n- a **b**\n\n[link](https://x.y)\n\n```\ncode\n```')
    expect(html).toContain('<h1>T</h1>')
    expect(html).toContain('<strong>b</strong>')
    expect(html).toContain('<a href="https://x.y"')
    expect(html).toContain('<pre><code>')
  })

  it('XSS: script tags are escaped', () => {
    const html = mdToHtml('<script>alert(1)</script>')
    expect(html).not.toContain('<script>')
    expect(html).toContain('&lt;script&gt;')
  })

  it('XSS: javascript: links are rejected', () => {
    const html = mdToHtml('[x](javascript:alert(1))')
    expect(html).not.toContain('<a href')
    expect(html).toContain('[x](javascript:alert(1))')
  })

  it('ordered list and blockquote', () => {
    const html = mdToHtml('1. one\n2. two\n\n> quoted')
    expect(html).toContain('<ol>')
    expect(html).toContain('<li>one</li>')
    expect(html).toContain('<blockquote>quoted</blockquote>')
  })
})
