// 服务自定义覆盖字段 schema（与 catalog::override_schema 镜像）：按服务渲染定制化字段
export type OverrideKind = 'port' | 'config' | 'log'

export interface OverrideFieldSpec {
  key: string
  kind: OverrideKind
  /** i18n 键：svc.f.<label> */
  labelKey: string
  /** 输入占位（中性示例，不绑定具体服务名） */
  placeholder: string
}

const PORT = { kind: 'port' as const, labelKey: 'svc.f.port', placeholder: '如 6380' }
const CONSOLE_PORT = { kind: 'port' as const, labelKey: 'svc.f.consolePort', placeholder: '如 9001' }
const CONF = { kind: 'config' as const, labelKey: 'svc.f.confFile', placeholder: '~/etc/my.conf' }
const DATA = { kind: 'config' as const, labelKey: 'svc.f.dataDir', placeholder: '~/data' }
const CERTS = { kind: 'config' as const, labelKey: 'svc.f.certsDir', placeholder: '~/certs' }
const LOG = { kind: 'log' as const, labelKey: 'svc.f.logFile', placeholder: '~/logs/app.log' }
const LOG_DIR = { kind: 'log' as const, labelKey: 'svc.f.logDir', placeholder: '~/logs/' }

const SCHEMAS: Record<string, OverrideFieldSpec[]> = {
  minio: [
    { key: 'port', ...PORT },
    { key: 'consolePort', ...CONSOLE_PORT },
    { key: 'dataDir', ...DATA },
    { key: 'certsDir', ...CERTS },
    { key: 'logFile', ...LOG }
  ],
  rustfs: [
    { key: 'port', ...PORT },
    { key: 'consolePort', ...CONSOLE_PORT },
    { key: 'dataDir', ...DATA },
    { key: 'certsDir', ...CERTS },
    { key: 'logFile', ...LOG }
  ],
  redis: [
    { key: 'port', ...PORT },
    { key: 'confFile', ...CONF },
    { key: 'logFile', ...LOG },
    { key: 'dataDir', ...DATA }
  ],
  memcached: [{ key: 'port', ...PORT }, { key: 'confFile', ...CONF }, { key: 'logFile', ...LOG }, { key: 'dataDir', ...DATA }],
  mysql: [{ key: 'port', ...PORT }, { key: 'confFile', ...CONF }, { key: 'dataDir', ...DATA }, { key: 'logFile', ...LOG }],
  mariadb: [{ key: 'port', ...PORT }, { key: 'confFile', ...CONF }, { key: 'dataDir', ...DATA }, { key: 'logFile', ...LOG }],
  postgresql: [{ key: 'port', ...PORT }, { key: 'confFile', ...CONF }, { key: 'dataDir', ...DATA }, { key: 'logFile', ...LOG }],
  nginx: [{ key: 'port', ...PORT }, { key: 'confFile', ...CONF }, { key: 'logDir', ...LOG_DIR }],
  httpd: [{ key: 'port', ...PORT }, { key: 'confFile', ...CONF }, { key: 'logDir', ...LOG_DIR }],
  caddy: [{ key: 'port', ...PORT }, { key: 'confFile', ...CONF }, { key: 'logDir', ...LOG_DIR }],
  php: [{ key: 'confFile', ...CONF }, { key: 'logFile', ...LOG }]
}

const GENERIC: OverrideFieldSpec[] = [
  { key: 'port', ...PORT },
  { key: 'confFile', ...CONF },
  { key: 'logFile', ...LOG }
]

export function overrideFields(id: string, ctx?: OverrideCtx): OverrideFieldSpec[] {
  const base = SCHEMAS[id] ?? GENERIC
  if (!ctx) return base
  // r17-43：占位按当前服务真实值生成（端口提示现有值、目录提示 scoop 真实路径），不再全局通用示例
  return base.map((f) => ({ ...f, placeholder: placeholderFor(f.key, ctx) }))
}

export interface OverrideCtx {
  ports?: number[]
  configs?: string[]
  logs?: string[]
  /** scoop 建议派生的 current 目录（有则目录类字段提示真实路径） */
  scoopDir?: string
}

function placeholderFor(key: string, ctx: OverrideCtx): string {
  const ports = ctx.ports ?? []
  const nextPort = ports.length ? Math.max(...ports) + 1 : 6380
  switch (key) {
    case 'port':
      return ports.length ? `现有 ${ports.join('/')}；追加如 ${nextPort}` : PORT.placeholder
    case 'consolePort':
      return ports.length ? `现有 ${ports.join('/')}；追加如 ${nextPort}` : CONSOLE_PORT.placeholder
    case 'confFile':
      return ctx.configs?.[0] ?? CONF.placeholder
    case 'logFile':
      return ctx.logs?.[0] ?? LOG.placeholder
    case 'logDir':
      return ctx.logs?.[0] ?? LOG_DIR.placeholder
    case 'dataDir':
      return ctx.scoopDir ? `${ctx.scoopDir}\\data` : DATA.placeholder
    case 'certsDir':
      return ctx.scoopDir ? `${ctx.scoopDir}\\certs` : CERTS.placeholder
    default:
      return GENERIC.find((f) => f.key === key)?.placeholder ?? ''
  }
}
