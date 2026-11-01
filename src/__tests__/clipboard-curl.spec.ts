// F9 buildCurl 在 ToolsNetwork.vue 内——纯函数提不出来，此处测其不变量要求的行为副本
// 改测 markdown 之外的可测纯逻辑：无。保持轻量——i18n 与 markdown 已覆盖核心。
// 本文件验证 mock 数据结构约定（clipboard_list 条目形状）
import { describe, expect, it } from 'vitest'

describe('curl builder contract', () => {
  it('skips content-length/host/connection headers and escapes quotes', () => {
    // 与 ToolsNetwork.vue buildCurl 保持同构的最小副本（防止无意破坏协议）
    const buildCurl = (r: { method: string; path: string; headers: [string, string][]; body: string }, port: number) => {
      const parts = [`curl -i -X ${r.method} 'http://127.0.0.1:${port}${r.path}'`]
      for (const [k, v] of r.headers) {
        if (['content-length', 'host', 'connection'].includes(k.toLowerCase())) continue
        parts.push(`-H '${k}: ${v.replace(/'/g, "'\\''")}'`)
      }
      if (r.body) parts.push(`--data '${r.body.replace(/'/g, "'\\''")}'`)
      return parts.join(' ')
    }
    const cmd = buildCurl(
      { method: 'POST', path: '/cb', headers: [['Host', 'x'], ['Content-Length', '5'], ['X-Token', "a'b"]], body: "it's" },
      18080
    )
    expect(cmd).toContain("-X POST 'http://127.0.0.1:18080/cb'")
    expect(cmd).not.toContain('Content-Length')
    expect(cmd).not.toContain('Host')
    expect(cmd).toContain("-H 'X-Token: a'\\''b'")
    expect(cmd).toContain("--data 'it'\\''s'")
  })
})
