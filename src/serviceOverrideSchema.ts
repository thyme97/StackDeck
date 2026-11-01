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

export function overrideFields(id: string): OverrideFieldSpec[] {
  return SCHEMAS[id] ?? GENERIC
}
