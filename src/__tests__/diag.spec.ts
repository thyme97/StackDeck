import { describe, expect, it } from 'vitest'
import { buildDiagLines } from '../utils'

describe('buildDiagLines（DIAG-1b 诊断聚合格式）', () => {
  const svc = { id: 'redis', version: '7.4.1', running: true, installed: true, ports: [6379] }

  it('全字段聚合', () => {
    const lines = buildDiagLines(svc, { cpu: 1.23, memMb: 155.9 }, 'log line 1\nlog line 2', '/var/log/redis.log')
    expect(lines[0]).toBe('StackDeck 服务诊断 — redis')
    expect(lines[1]).toContain('7.4.1')
    expect(lines[1]).toContain('运行中')
    expect(lines[2]).toBe('端口: 6379')
    expect(lines[3]).toContain('CPU: 1.2%')
    expect(lines[3]).toContain('156 MB')
    expect(lines[4]).toContain('日志尾 (/var/log/redis.log)')
    expect(lines[4]).toContain('log line 2')
  })

  it('无资源与日志时跳过对应行', () => {
    const lines = buildDiagLines({ ...svc, running: false, version: null }, null, null, null)
    expect(lines).toHaveLength(3)
    expect(lines[1]).toContain('—')
    expect(lines[1]).toContain('停止')
  })

  it('空端口渲染为 —', () => {
    const lines = buildDiagLines({ ...svc, ports: [] }, null, 'x', '/l')
    expect(lines[2]).toBe('端口: —')
  })
})
