// G2：语法着色纯函数测试
import { describe, expect, it } from 'vitest'
import { highlightConfig, langForPath } from '../utils/highlight'

describe('langForPath', () => {
  it('maps extensions to langs', () => {
    expect(langForPath('/etc/nginx/nginx.conf')).toBe('nginx')
    expect(langForPath('/Users/x/.env.local')).toBe('ini')
    expect(langForPath('/srv/docker-compose.yml')).toBe('yaml')
    expect(langForPath('/x/unknown.txt')).toBe('generic')
  })
})

describe('highlightConfig', () => {
  it('colors comments and keeps escaping', () => {
    const html = highlightConfig('# note\nkey = "v<>&"', 'ini')
    expect(html).toContain('hl-comment')
    expect(html).toContain('&lt;&gt;&amp;')
    expect(html).not.toContain('<script>')
  })

  it('nginx keyword directive gets kw class', () => {
    const html = highlightConfig('server {\n    listen 8080;\n}', 'nginx')
    expect(html).toContain('hl-kw')
    expect(html).toContain('hl-num')
  })

  it('yaml keywords and strings', () => {
    const html = highlightConfig('services:\n  image: "nginx:latest"', 'yaml')
    expect(html).toContain('hl-kw')
    expect(html).toContain('hl-str')
  })

  it('nginx keyword directives get kw class', () => {
    const html = highlightConfig('worker_processes auto;', 'nginx')
    expect(html).toContain('hl-kw')
  })

  it('empty lines preserved', () => {
    expect(highlightConfig('a\n\nb', 'generic')).toBe('a\n\nb')
  })
})
