// 浏览器开发模式下的 mock 数据（npm run dev 直接在浏览器里调试 UI）
import { overrideFields } from '../serviceOverrideSchema'
import type {
  ActionResult,
  AppInfo,
  AppSettings,
  CatalogGroup,
  EnvInfo,
  HostsFile,
  MkcertInfo,
  PortEntry,
  ProbeResult,
  ProjectWithState,
  ReadResult,
  Site,
  SysInfo
} from '../types'

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

const groups: CatalogGroup[] = [
  {
    key: 'web',
    services: [
      {
        id: 'nginx',
        group: 'web',
        kind: 'service',
        brewName: 'nginx',
        installed: true,
        version: '1.27.4',
        brewState: 'started',
        ports: [80, 443, 8080],
        configPorts: [8092],
        portProcesses: [{ port: 80, process: 'nginx' }, { port: 443, process: 'nginx' }],
        running: true,
        listeningPorts: [80, 443],
        configs: [
          { path: '/opt/homebrew/etc/nginx/nginx.conf', isDir: false },
          { path: '/opt/homebrew/etc/nginx/servers/', isDir: true }
        ],
        logs: [
          { path: '/opt/homebrew/var/log/nginx/error.log', isDir: false },
          { path: '/opt/homebrew/var/log/nginx/access.log', isDir: false }
        ],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/nginx'],
        error: null
      },
      {
        id: 'httpd',
        group: 'web',
        kind: 'service',
        brewName: 'httpd',
        installed: true,
        version: '2.4.62',
        brewState: 'stopped',
        ports: [80, 443, 8080],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [{ path: '/opt/homebrew/etc/httpd/httpd.conf', isDir: false }],
        logs: [{ path: '/opt/homebrew/var/log/httpd/error_log', isDir: false }],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/apachectl'],
        error: null
      },
      {
        id: 'caddy',
        group: 'web',
        kind: 'service',
        brewName: 'caddy',
        installed: false,
        version: null,
        brewState: 'not_installed',
        ports: [80, 443, 2019],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [],
        logs: [],
        binaries: [],
        webUrl: null,
        error: null
      }
    ]
  },
  {
    key: 'database',
    services: [
      {
        id: 'mysql',
        group: 'database',
        kind: 'service',
        brewName: 'mysql@8.4',
        installed: true,
        version: '8.4.3',
        brewState: 'stopped',
        ports: [3306, 33060],
        portProcesses: [],
        running: false,
        listeningPorts: [3306],
        configs: [{ path: '/opt/homebrew/etc/my.cnf', isDir: false }],
        logs: [{ path: '/opt/homebrew/var/mysql/*.err', isDir: false }],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/mysql'],
        error: null
      },
      {
        id: 'postgresql',
        group: 'database',
        kind: 'service',
        brewName: 'postgresql@17',
        installed: true,
        version: '17.2',
        brewState: 'stopped',
        ports: [5432],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [
          { path: '/opt/homebrew/var/postgresql@17/postgresql.conf', isDir: false }
        ],
        logs: [],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/psql'],
        error: null
      },
      {
        id: 'mongodb',
        group: 'database',
        kind: 'service',
        brewName: 'mongodb-community',
        installed: false,
        version: null,
        brewState: 'not_installed',
        ports: [27017],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [],
        logs: [],
        binaries: [],
        webUrl: null,
        error: null
      },
      {
        id: 'rustfs',
        group: 'database',
        kind: 'service',
        brewName: 'rustfs',
        installed: false,
        version: null,
        brewState: 'not_installed',
        ports: [9000, 9001],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [{ path: '/opt/homebrew/var/rustfs', isDir: true, exists: false }],
        logs: [{ path: '/opt/homebrew/var/log/rustfs.log', isDir: false, exists: false }],
        webUrl: 'http://127.0.0.1:9001',
        binaries: [],
        error: null
      },
      {
        id: 'minio',
        group: 'database',
        kind: 'service',
        brewName: 'minio',
        installed: true,
        version: 'RELEASE.2025-09-07T16-13-09Z',
        brewState: 'stopped',
        ports: [9000, 9001],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        // 首次启动前数据目录/证书/plist 均未生成 → exists: false（UI 显示"未创建"）
        // 脚本启动时运行时探测会追加真实数据目录（exists: true，模拟）
        configs: [
          { path: '/opt/homebrew/var/minio', isDir: true, exists: false },
          { path: '/opt/homebrew/etc/minio/certs', isDir: true, exists: false },
          { path: '/Users/demo/Library/LaunchAgents/sh.brew.minio.plist', isDir: false, exists: false },
          { path: '/Users/demo/soft/minio/data', isDir: true, exists: true }
        ],
        logs: [{ path: '/opt/homebrew/var/log/minio.log', isDir: false, exists: false }],
        webUrl: 'http://127.0.0.1:9001',
        binaries: ['/opt/homebrew/bin/minio'],
        error: null
      }
    ]
  },
  {
    key: 'cache',
    services: [
      {
        id: 'redis',
        group: 'cache',
        kind: 'service',
        brewName: 'redis',
        installed: true,
        version: '7.4.1',
        brewState: 'started',
        ports: [6379],
        portProcesses: [{ port: 6379, process: 'redis-server' }],
        running: true,
        listeningPorts: [6379],
        configs: [{ path: '/opt/homebrew/etc/redis.conf', isDir: false }],
        logs: [{ path: '/opt/homebrew/var/log/redis.log', isDir: false }],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/redis-server'],
        error: null
      },
      {
        id: 'memcached',
        group: 'cache',
        kind: 'service',
        brewName: 'memcached',
        installed: true,
        version: '1.6.33',
        brewState: 'stopped',
        ports: [11211],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [],
        logs: [],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/memcached'],
        error: null
      }
    ]
  },
  {
    key: 'message',
    services: [
      {
        id: 'rabbitmq',
        group: 'message',
        kind: 'service',
        brewName: 'rabbitmq',
        installed: false,
        version: null,
        brewState: 'not_installed',
        ports: [5672, 15672],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [],
        logs: [],
        binaries: [],
        webUrl: 'http://127.0.0.1:15672',
        error: null
      }
    ]
  },
  {
    key: 'runtime',
    services: [
      {
        id: 'php',
        group: 'runtime',
        kind: 'service',
        brewName: 'php',
        installed: true,
        version: '8.3.14',
        brewState: 'started',
        ports: [9000],
        portProcesses: [{ port: 9000, process: 'php-fpm' }],
        running: true,
        listeningPorts: [9000],
        configs: [{ path: '/opt/homebrew/etc/php/8.3/php.ini', isDir: false }],
        logs: [{ path: '/opt/homebrew/var/log/php-fpm.log', isDir: false }],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/php'],
        error: null
      },
      {
        id: 'node',
        group: 'runtime',
        kind: 'runtime',
        brewName: 'node',
        installed: true,
        version: '24.2.0',
        brewState: 'unknown',
        ports: [],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [{ path: '/Users/demo/.npmrc', isDir: false }],
        logs: [{ path: '/Users/demo/.npm/_logs/', isDir: true }],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/node'],
        error: null
      },
      {
        id: 'python',
        group: 'runtime',
        kind: 'runtime',
        brewName: 'python@3.13',
        installed: true,
        version: '3.13.1',
        brewState: 'unknown',
        ports: [],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [],
        logs: [],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/python3'],
        error: null
      },
      {
        id: 'go',
        group: 'runtime',
        kind: 'runtime',
        brewName: 'go',
        installed: true,
        version: '1.23.4',
        brewState: 'unknown',
        ports: [],
        portProcesses: [],
        running: false,
        listeningPorts: [],
        configs: [],
        logs: [],
        webUrl: null,
        binaries: ['/opt/homebrew/bin/go'],
        error: null
      }
    ]
  }
]

let flipCount = 0
// mock PHP 托管扩展（php_ext_toggle 在 mock 模式下的内存态）
let phpExtManaged: string[] = ['redis']
// mock hosts 方案（hosts_profile_* 在 mock 模式下的内存态）
let mockProfiles: { name: string; savedAtMs: number; entryCount: number }[] = [
  { name: 'dev', savedAtMs: Date.now() - 86400000, entryCount: 3 },
  { name: 'prod', savedAtMs: Date.now() - 172800000, entryCount: 5 }
]
// mock 数据库列表（db_create/db_drop 在 mock 模式下的内存态）
let mockDbs: { name: string; system: boolean }[] = [
  { name: 'myapp', system: false },
  { name: 'blog', system: false },
  { name: 'information_schema', system: true },
  { name: 'mysql', system: true },
  { name: 'performance_schema', system: true },
  { name: 'sys', system: true }
]
const ports: PortEntry[] = [
  { port: 80, pid: 921, command: 'nginx', user: 'root', addr: '*:80' },
  { port: 443, pid: 921, command: 'nginx', user: 'root', addr: '*:443' },
  { port: 3306, pid: 4566, command: 'mysqld', user: 'thyme', addr: '*:3306' },
  { port: 6379, pid: 1200, command: 'redis-server', user: 'thyme', addr: '*:6379' },
  { port: 9000, pid: 3391, command: 'php-fpm', user: 'thyme', addr: '*:9000' },
  { port: 5173, pid: 8810, command: 'node', user: 'thyme', addr: 'localhost:5173' },
  { port: 49152, pid: 929, command: 'rapportd', user: 'thyme', addr: '*:49152' }
]

const hostsRaw = `##
# Host Database
#
# localhost is used to configure the loopback interface
# when the system is booting.  Do not change this entry.
##
127.0.0.1 localhost
255.255.255.255 broadcasthost
::1 localhost
# 127.0.0.1 dev.local
127.0.0.1 api.example.com admin.example.com # 本地接口
`

const sysinfo: SysInfo = {
  cpuUsage: 12.6,
  memTotal: 16 * 1024 * 1024 * 1024,
  memUsed: 9.2 * 1024 * 1024 * 1024,
  load1: 1.85,
  load5: 2.1,
  load15: 1.94,
  bootSecs: Math.floor(Date.now() / 1000) - 3 * 86400 - 5 * 3600,
  diskTotalMb: 494384,
  diskUsedMb: 79420,
  diskUsedPct: 16.1
}

let mockShareRunning = false
let mockSettingsState: Record<string, unknown> = {
  theme: 'dark',
  locale: 'zh',
  refreshSec: 5,
  envOverrides: { HTTP_PROXY: 'http://127.0.0.1:7890', NODE_OPTIONS: '--max-old-space-size=4096' },
  enabledServices: null,
  watchedPorts: [80, 3306, 5173],
  bookmarks: [
    { id: 'b1', label: 'Vite Dev', url: 'http://localhost:5173' },
    { id: 'b2', label: 'RabbitMQ 管理', url: 'http://127.0.0.1:15672' }
  ],
  defaultGroupId: 'g-dev',
  serviceGroups: [
    { id: 'g-dev', name: '日常开发', services: ['nginx', 'mysql', 'redis', 'php'] }
  ],
  autoRestart: ['nginx', 'mysql'],
  dbBackupEnabled: true,
  dbBackupHour: 3,
  dbBackupKeep: 7
}

const appInfo: AppInfo = {
  os: 'macos',
  name: 'StackDeck',
  version: '0.39.0',
  brewPath: '/opt/homebrew/bin/brew',
  brewVersion: 'Homebrew 7.0.9',
  mcpCommand: '/Applications/StackDeck.app/Contents/MacOS/stackdeck'
}

// ===== Phase 2 mock =====

const mockSites: Site[] = [
  {
    id: 'site-1',
    domain: 'myapp.test',
    server: 'nginx',
    root: '/Users/thyme/Projects/myapp/public',
    port: 80,
    php: true,
    ssl: false,
    template: 'none',
    mode: 'static',
    proxyPort: 0,
    enabled: true,
    createdAt: 1730000000
  },
  {
    id: 'site-2',
    domain: 'shop.test',
    server: 'nginx',
    root: '/Users/thyme/Projects/shop',
    port: 443,
    php: false,
    ssl: true,
    template: 'none',
    mode: 'static',
    proxyPort: 0,
    enabled: true,
    createdAt: 1730001000
  },
  {
    id: 'site-3',
    domain: 'docs.test',
    server: 'caddy',
    root: '/Users/thyme/Projects/docs/dist',
    port: 80,
    php: false,
    ssl: false,
    template: 'spa',
    mode: 'static',
    proxyPort: 0,
    enabled: false,
    createdAt: 1730002000
  },
  {
    id: 'site-4',
    domain: 'api.test',
    server: 'nginx',
    root: '',
    port: 80,
    php: false,
    ssl: false,
    template: 'none',
    mode: 'proxy',
    proxyPort: 3000,
    enabled: true,
    createdAt: 1730003000
  }
]

const mkcert: MkcertInfo = {
  installed: true,
  path: '/opt/homebrew/bin/mkcert',
  caroot: '/Users/thyme/Library/Application Support/mkcert',
  certs: [
    { domain: 'shop.test', path: '/ certs/shop.test.pem' },
    { domain: 'api.test', path: '/ certs/api.test.pem' }
  ]
}

const sampleCrontab = `# 每天凌晨 2 点清理日志
0 2 * * * /Users/thyme/scripts/clean-logs.sh
# 每分钟同步一次数据
*/1 * * * * /Users/thyme/scripts/sync.sh >> /tmp/sync.log 2>&1
`

// ===== 项目 mock =====

const mockProjects: ProjectWithState[] = [
  {
    id: 'proj-a1',
    name: 'myapp',
    path: '/Users/thyme/Projects/myapp',
    type: 'node',
    command: 'npm run dev',
    autoDetected: true,
    framework: 'Vite',
    running: { pid: 51230, startedAt: 1793120000 }
  },
  {
    id: 'proj-b2',
    name: 'shop-api',
    path: '/Users/thyme/Projects/work/shop-api',
    type: 'php',
    command: 'php artisan serve',
    autoDetected: true,
    running: null
  },
  {
    id: 'proj-c3',
    name: 'stackdeck',
    path: '/Users/thyme/Projects/Personal/StackDeck',
    type: 'rust',
    command: 'cargo run',
    autoDetected: true,
    running: null
  }
]

const sampleEnv = `# .env (mock)
DB_HOST=127.0.0.1
DB_PORT=3306
DB_USERNAME=root
DB_PASSWORD=s3cret! # dev only

# app
APP_NAME=StackDeck
APP_KEY=base64:AbCdEf123456
GITHUB_TOKEN=ghp_demo1234567890
URL=https://example.com
`

const sampleConf = `# nginx.conf (mock)
worker_processes  1;

events {
    worker_connections  1024;
}

http {
    include       mime.types;
    default_type  application/octet-stream;
    sendfile      on;

    server {
        listen       8080;
        server_name  localhost;

        location / {
            root   html;
            index  index.html index.htm;
        }
    }
}
`

export async function mockInvoke<T>(
  cmd: string,
  args: Record<string, unknown>
): Promise<T> {
  await sleep(120)
  switch (cmd) {
    case 'get_catalog': {
      // 应用用户自定义覆盖（字段图：port 类并入端口，路径类按 kind 进 configs/logs）
      const ovs = (mockSettingsState.serviceOverrides ?? {}) as Record<string, Record<string, string>>
      const kinds: Record<string, string> = {}
      for (const g of groups) for (const svc of g.services) for (const f of overrideFields(svc.id)) kinds[`${svc.id}.${f.key}`] = f.kind
      const merged = structuredClone(groups).map((g: CatalogGroup) => ({
        ...g,
        services: g.services.map((svc) => {
          const ov = ovs[svc.id]
          if (!ov) return svc
          const ports = [...svc.ports]
          const configs = [...svc.configs]
          const logs = [...svc.logs]
          for (const [key, value] of Object.entries(ov)) {
            const kind = kinds[`${svc.id}.${key}`]
            if (!value?.trim()) continue
            if (kind === 'port') {
              for (const v of value.split(',')) {
                const p = Number(v.trim())
                if (Number.isInteger(p) && p > 0 && !ports.includes(p)) ports.push(p)
              }
            } else {
              const list = kind === 'log' ? logs : configs
              if (!list.some((x) => x.path === value)) list.push({ path: value, isDir: value.endsWith('/'), exists: false })
            }
          }
          return { ...svc, ports, configs, logs }
        })
      }))
      return merged as unknown as T
    }
    case 'get_catalog_orig':
      return structuredClone(groups) as T
    case 'refresh_versions':
      return undefined as T
    case 'service_action': {
      const id = args.id as string
      for (const g of groups) {
        const s = g.services.find((x) => x.id === id)
        if (s) {
          if (args.action === 'start') {
            s.running = true
            s.brewState = 'started'
          } else if (args.action === 'stop') {
            s.running = false
            s.brewState = 'stopped'
          }
        }
      }
      return { ok: true, output: `${id} ${args.action} (mock)` } as T
    }
    case 'app_info':
      return { ...appInfo, os: localStorage.getItem('mockOs') ?? 'macos' } as T
    case 'get_ports': {
      const list = structuredClone(ports) as PortEntry[]
      // 测试钩子：window.__flipPort 指定端口按调用次数交替出现/消失，用于验证关注端口通知
      const flip = (globalThis as unknown as { __flipPort?: number }).__flipPort
      if (flip) {
        flipCount++
        const idx = list.findIndex((e) => e.port === flip)
        if (idx >= 0 && flipCount % 2 === 0) list.splice(idx, 1)
      }
      return list as unknown as T
    }
    case 'check_port': {
      const p = ports.find((e) => e.port === args.port)
      return (p ? structuredClone(p) : null) as T
    }
    case 'kill_port':
      return { ok: true, output: '已结束 (mock)' } as ActionResult as T
    case 'read_hosts':
      return {
        entries: [],
        raw: hostsRaw,
        writableHint: '(mock) 保存时将弹出管理员密码窗口'
      } as unknown as T
    case 'write_hosts':
      return { ok: true, output: '已保存 (mock)' } as ActionResult as T
    case 'restore_hosts_backup':
      return { ok: true, output: '已恢复 (mock)' } as ActionResult as T
    case 'read_path':
      return {
        path: args.path as string,
        isDir: false,
        content: String(args.path).endsWith('.env')
          ? sampleEnv
          : sampleConf,
        entries: null,
        truncated: false
      } as unknown as T
    case 'tail_file':
      return `[mock] 2026-10-27 12:00:01 nginx ready\n[mock] 2026-10-27 12:00:02 WARN upstream slow\n[mock] 2026-10-27 12:00:03 ERROR upstream connect failed\n[mock] 2026-10-27 12:00:07 GET /api/health 200` as T
    case 'reveal_path':
    case 'open_text':
    case 'copy_text':
    case 'open_data_dir':
    case 'quick_look':
      return undefined as T
    // SQLite 查看器（mock 内存示例库）
    case 'sqlite_list_tables':
      return ['orders', 'users'] as T
    case 'sqlite_table_count':
      return 2 as T
    case 'sqlite_preview_rows':
      return [
        { id: 1, name: 'Alice', email: 'alice@example.com', created_at: '2026-10-01 09:00:00' },
        { id: 2, name: 'Bob', email: 'bob@example.com', created_at: '2026-10-02 14:30:00' }
      ] as T
    case 'sqlite_table_schema':
      return [
        ['id', 'INTEGER', false, true],
        ['name', 'TEXT', true, false],
        ['email', 'TEXT', false, false],
        ['created_at', 'DATETIME', false, false]
      ] as T
    // .env 编辑器（mock 内存解析，注释/空行原样保留）
    case 'env_parse_text': {
      const content = String(args.content ?? '')
      return content.split('\n').filter((l) => l.trim() !== '').map((line) => {
        const t0 = line.trim()
        if (t0.startsWith('#')) return { kind: 'comment', key: '', value: t0, comment: null, secret: false }
        const eq = t0.indexOf('=')
        if (eq < 0) return { kind: 'comment', key: '', value: t0, comment: null, secret: false }
        const key = t0.slice(0, eq).trim()
        const hash = t0.indexOf(' #', eq)
        const value = hash > 0 ? t0.slice(eq + 1, hash).trim() : t0.slice(eq + 1).trim()
        const comment = hash > 0 ? t0.slice(hash).trim() : null
        const secret = /PASSWORD|SECRET|TOKEN|API_KEY|APP_KEY/i.test(key)
        return { kind: 'entry', key, value, comment, secret }
      }) as T
    }
    case 'env_file_save':
      return '[mock] 已保存（自动备份 .stackdeck-bak）' as T
    // 开发缓存清理（mock）
    case 'devcache_scan':
      return [
        { name: 'npm', path: '/Users/me/.npm', exists: true, size_mb: 812 },
        { name: 'pnpm', path: '/Users/me/Library/pnpm/store', exists: true, size_mb: 1536 },
        { name: 'yarn', path: '/Users/me/Library/Caches/Yarn', exists: false, size_mb: 0 },
        { name: 'pip', path: '/Users/me/Library/Caches/pip', exists: true, size_mb: 96 },
        { name: 'composer', path: '/Users/me/Library/Caches/composer', exists: true, size_mb: 43 }
      ] as T
    case 'devcache_clean':
      return `$ ${args.name} cache clean → ok\n[mock] 已释放缓存空间` as T
    // shell 配置文件（mock）
    case 'diagnostic_bundle':
      return '/Users/me/reports/bundle-20261106-120000.json' as T
    case 'checkup_trend_export_csv':
      return '/Users/me/reports/score-trend-20261104-1200.csv (mock)' as T
    case 'jwt_sign': {
      const now = Math.floor(Date.now() / 1000)
      const ttl = (args.ttlSecs as number) ?? 3600
      let obj: Record<string, unknown> = {}
      try { obj = JSON.parse(args.payloadJson as string) } catch { /* 回退空对象 */ }
      obj.iat = now
      obj.exp = now + ttl
      const enc = (v: unknown) =>
        btoa(JSON.stringify(v)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '')
      const h = enc({ alg: (args.alg as string) ?? 'HS256', typ: 'JWT' })
      const p = enc(obj)
      return { token: `${h}.${p}.${h.slice(0, 12)}f4k3sig`, iat: now, exp: now + ttl } as T
    }
    case 'projects_git_status':
      return ((args.paths as string[]) ?? []).map((path, i) => ({
        branch: path.includes('momo') ? 'main' : ['main', 'feat/tools', 'develop'][i % 3],
        dirty: [0, 2, 5, 0][i % 4],
        isRepo: true
      })) as T
    case 'service_stats':
      return (((args.names as string[]) ?? [])).map((name, i) => ({
        pid: 4200 + i,
        cpu: [2.5, 0.8, 11.2, 0.3][i % 4],
        memMb: [86.4, 24.1, 152.7, 9.9][i % 4]
      })) as T
    case 'brew_uninstall':
      return `Uninstalled ${args.name} (mock)` as T
    case 'desktop_notify':
      return undefined as T
    case 'reports_list':
      return [
        { name: 'checkup-issues-20261105.csv', path: '/Users/me/reports/checkup-issues-20261105.csv', size: 2048, mtimeMs: Date.now() - 1800000, auto: true },
        { name: 'score-trend-20261105-1200.csv', path: '/Users/me/reports/score-trend-20261105-1200.csv', size: 512, mtimeMs: Date.now() - 7200000, auto: true },
        { name: 'db-rows-20261105-120000.csv', path: '/Users/me/reports/db-rows-20261105-120000.csv', size: 4096, mtimeMs: Date.now() - 86400000, auto: false }
      ] as T
    case 'reports_delete':
      return ((args.paths as string[]) ?? []).length as T
    case 'db_table_rows_export':
      return `/Users/me/reports/db-rows-20261105-120000.${(args.ext as string) ?? 'csv'}` as T
    case 'db_backup_last_run':
      return '2026-11-03' as T
    case 'db_backup_prune_preview':
      return Math.max(0, 9 - ((args.keep as number) ?? 7)) as T
    case 'res_metrics_export_csv':
      return `${args.dest} (mock)` as T
    case 'shell_profiles':
      return [
        ['zshrc', '/Users/me/.zshrc'],
        ['zprofile', '/Users/me/.zprofile']
      ] as T
    // 网络实时采样（mock）：累计字节每次 +6MB/2MB
    case 'net_sample': {
      const t = Date.now()
      return [10_000_000_000 + Math.floor(t / 1000) * 6144, 5_000_000_000 + Math.floor(t / 1000) * 2048] as T
    }
    // 数据库定时备份（mock）
    case 'db_backup_run_now':
      return [
        { service: 'mysql', ok: true, message: '/Users/me/db/mysql/db-mysql-20261103-030001.sql (mock)' },
        { service: 'postgresql', ok: false, message: '备份失败: connection refused (mock)' }
      ] as T
    case 'db_backup_list':
      return [
        { name: 'db-mysql-20261103-030001.sql', path: '/mock/backups/db/db-mysql-20261103-030001.sql', size: 5242880, mtimeMs: Date.now() - 3600e3 },
        { name: 'db-mysql-20261102-030001.sql', path: '/mock/backups/db/db-mysql-20261102-030001.sql', size: 5142272, mtimeMs: Date.now() - 90000e3 },
        { name: 'db-mysql-20261101-030001.sql', path: '/mock/backups/db/db-mysql-20261101-030001.sql', size: 5042272, mtimeMs: Date.now() - 180000e3 },
        { name: 'db-mysql-20261031-030001.sql', path: '/mock/backups/db/db-mysql-20261031-030001.sql', size: 4942272, mtimeMs: Date.now() - 270000e3 },
        { name: 'db-mysql-20261030-030001.sql', path: '/mock/backups/db/db-mysql-20261030-030001.sql', size: 4842272, mtimeMs: Date.now() - 360000e3 },
        { name: 'db-mysql-20261029-030001.sql', path: '/mock/backups/db/db-mysql-20261029-030001.sql', size: 4742272, mtimeMs: Date.now() - 450000e3 },
        { name: 'db-mysql-20261028-030001.sql', path: '/mock/backups/db/db-mysql-20261028-030001.sql', size: 4642272, mtimeMs: Date.now() - 540000e3 },
        { name: 'db-mysql-20261027-030001.sql', path: '/mock/backups/db/db-mysql-20261027-030001.sql', size: 4542272, mtimeMs: Date.now() - 630000e3 },
        { name: 'db-mysql-20261026-030001.sql', path: '/mock/backups/db/db-mysql-20261026-030001.sql', size: 4442272, mtimeMs: Date.now() - 720000e3 }
      ] as T
    case 'project_quick_create':
      return `${args.parent}/${args.name} (mock)` as T
    case 'db_restore':
      return `已从 ${(args.path as string).split('/').pop()} 恢复 (mock)` as T
    case 'support_bundle_save_to':
      return `${args.path} (mock)` as T
    // 数据库连接健康（mock）
    case 'db_health':
      return { ok: true, detail: 'mysqld is alive', latencyMs: 3 } as T
    // PHP 运行参数调优（mock）
    case 'php_tuning_get':
      return [
        { key: 'memory_limit', value: '128M', managed: false, hint: '256M' },
        { key: 'upload_max_filesize', value: '2M', managed: false, hint: '64M' },
        { key: 'post_max_size', value: '8M', managed: true, hint: '64M' },
        { key: 'max_execution_time', value: '30', managed: false, hint: '120' }
      ] as T
    case 'php_tuning_set':
      return '/opt/homebrew/etc/php/8.3/conf.d/stackdeck-tuning.ini (mock)' as T
    // Homebrew 维护（mock）
    case 'brew_prefix':
      return `/opt/homebrew/opt/${args.name}` as T
    case 'brew_outdated':
      return [
        { name: 'redis', installed: '7.2.4', current: '7.4.1' },
        { name: 'sqlite', installed: '3.45.0', current: '3.46.0' }
      ] as T
    case 'brew_upgrade':
      return '[mock]==> Upgrading 2 formulae\n==> Upgrading redis 7.2.4 -> 7.4.1\n==> Upgrading sqlite 3.45.0 -> 3.46.0\n[mock] 升级完成' as T
    case 'brew_cleanup_dry':
      return [
        [
          '/opt/homebrew/Cellar/redis/7.2.4 (10.2 MB)',
          '/opt/homebrew/Cellar/sqlite/3.45.0 (8.4 MB)',
          '/opt/homebrew/Cellar/node/22.1.0 (24.0 MB)'
        ],
        42.6
      ] as T
    case 'brew_cleanup_run':
      return '[mock]==> Cleaning up expired formula\ndone. Freed 42.6 MB' as T
    // HTTP 请求测试器（mock 回显请求要素）
    case 'http_request':
      return {
        status: 200,
        latencyMs: 23,
        headers: [
          ['content-type', 'application/json; charset=utf-8'],
          ['x-powered-by', 'StackDeck-mock'],
          ['cache-control', 'no-store']
        ],
        body: '{"ok": true, "echo": {\n  "method": ' + JSON.stringify(args.method) + ',\n  "url": ' + JSON.stringify(args.url) + '\n}}',
        truncated: false
      } as T
    // JWT 解码（mock：固定示例 token 的解码结果）
    case 'jwt_decode':
      return {
        header: '{\n  "alg": "HS256",\n  "typ": "JWT"\n}',
        payload: '{\n  "sub": "user-42",\n  "name": "Demo",\n  "iat": 1769904000,\n  "exp": 1772496000\n}',
        signature: '5cTf9x2o0-demo-signature',
        claimsTime: [
          ['iat', '2026-02-01 00:00:00 UTC', false],
          ['exp', '2026-03-03 00:00:00 UTC', false]
        ],
        expired: false
      } as T
    // 文本 Diff（mock：固定示例，验证渲染与统计）
    case 'text_diff':
      return [
        [
          { tag: 'same', text: 'server {' },
          { tag: 'del', text: '  listen 80;' },
          { tag: 'add', text: '  listen 8080;' },
          { tag: 'same', text: '  server_name localhost;' },
          { tag: 'add', text: '  gzip on;' }
        ],
        { added: 2, removed: 1, same: 2 }
      ] as T
    // 目录分享（mock 状态机）
    case 'http_share_start':
      mockShareRunning = true
      return 'http://127.0.0.1:8765/' as T
    case 'http_share_stop':
      mockShareRunning = false
      return true as T
    case 'http_share_status':
      return (mockShareRunning
        ? { running: true, port: 8765, dir: '/Users/demo/demo-dist' }
        : { running: false }) as T
    case 'lan_urls':
      return ['http://127.0.0.1:8765/', 'http://192.168.1.8:8765/'] as T
    // Composer 全局包（mock）
    case 'composer_globals_cmd':
      return [
        { name: 'laravel/installer', version: 'v5.1.0' },
        { name: 'psy/psysh', version: 'v0.12.3' }
      ] as T
    // 体检报告落盘（mock 返回模拟路径）
    case 'save_checkup_report':
      return '/Users/demo/Library/Application Support/com.stackdeck.app/reports/checkup-20261031-120000.md' as T
    // 看护目标（mock）
    case 'watch_targets':
      return [
        '/etc/hosts',
        '/opt/homebrew/etc/nginx/nginx.conf',
        '/opt/homebrew/etc/nginx/servers/',
        '/opt/homebrew/etc/my.cnf',
        '/opt/homebrew/etc/redis.conf',
        '/opt/homebrew/etc/php/8.3/php.ini'
      ] as T
    // npm 全局包（mock）
    case 'npm_globals_cmd':
      return [
        { name: 'npm', version: '10.9.0' },
        { name: 'pnpm', version: '9.15.0' },
        { name: 'yarn', version: '1.22.22' },
        { name: 'typescript', version: '5.7.2' }
      ] as T
    // JSON ⇄ YAML/TOML（mock：简易 YAMLTOML 序列化仅演示）
    case 'convert_format':
      return '[mock] 转换结果（真实转换在 Tauri 应用内执行）' as T
    // cron 语义预览（mock：简易中文描述，后端有完整 describe_cron）
    case 'describe_cron': {
      const descs = (args.exprs as string[]).map((expr) => {
        const parts = expr.trim().split(/\s+/)
        if (parts.length !== 5) return '(mock) 无效表达式'
        const f = (v: string, unit: string) =>
          v === '*' ? `每${unit}` : v.includes('/') ? `每隔 ${v.split('/')[1]} ${unit}` : v.includes('-') ? `${v} ${unit}` : `第 ${v} ${unit}`
        return `[mock] ${f(parts[0], '分钟')} ${f(parts[1], '小时')} ${f(parts[2], '日')} ${f(parts[3], '月')} ${f(parts[4], '星期')}`
      })
      return descs as T
    }
    // 数据库表浏览（mock：固定示例库）
    case 'db_tables':
      return ['users', 'orders', 'migrations', 'products', 'categories', 'sessions', 'carts', 'wishlist', 'coupons', 'audit_log'] as T
    case 'db_table_count': {
      const qc = String((args as Record<string, unknown>).filter ?? '').toLowerCase()
      if (!qc) return 120 as T
      const rowsC = [
        ['1', 'Alice', 'alice@example.com', '2026-10-01 09:00:00'],
        ['2', 'Bob', 'bob@example.com', '2026-10-02 14:30:00'],
        ['3', 'NULL', 'nobody@example.com', '2026-10-03 18:12:45']
      ]
      return rowsC.filter((r) => r.some((c) => String(c).toLowerCase().includes(qc))).length as T
    }
    case 'db_table_rows': {
      const q = String((args as Record<string, unknown>).filter ?? '').toLowerCase()
      const cols = ['id', 'name', 'email', 'created_at']
      const all = [
        ['1', 'Alice', 'alice@example.com', '2026-10-01 09:00:00'],
        ['2', 'Bob', 'bob@example.com', '2026-10-02 14:30:00'],
        ['3', 'NULL', 'nobody@example.com', '2026-10-03 18:12:45']
      ]
      const rows = q ? all.filter((r) => r.some((c) => String(c).toLowerCase().includes(q))) : all
      return { columns: cols, rows } as T
    }
    case 'db_table_schema':
      return [
        ['id', 'int unsigned', false, true],
        ['name', 'varchar(64)', true, false],
        ['email', 'varchar(128)', false, false],
        ['created_at', 'datetime', false, false]
      ] as T
    case 'get_sysinfo':
      return {
        ...sysinfo,
        cpuUsage: Math.round((30 + Math.random() * 40) * 10) / 10,
        diskTotalMb: 494384,
        diskUsedMb: 79420,
        diskUsedPct: 16.1
      } as T
    case 'get_settings':
      return mockSettingsState as unknown as T
    case 'save_settings':
      mockSettingsState = args.settings as unknown as Record<string, unknown>
      return undefined as T
    case 'get_settings_orig':
      return {
        theme: 'dark',
        locale: 'zh',
        refreshSec: 5,
        envOverrides: { HTTP_PROXY: 'http://127.0.0.1:7890', NODE_OPTIONS: '--max-old-space-size=4096' },
        enabledServices: null,
        watchedPorts: [80, 3306, 5173],
        bookmarks: [
          { id: 'b1', label: 'Vite Dev', url: 'http://localhost:5173' },
          { id: 'b2', label: 'RabbitMQ 管理', url: 'http://127.0.0.1:15672' }
        ],
        defaultGroupId: 'g-dev',
        serviceGroups: [
          { id: 'g-dev', name: '日常开发', services: ['nginx', 'mysql', 'redis', 'php'] }
        ]
      } as unknown as T
    // ===== Phase 2 =====
    case 'probe_port': {
      const ok = Math.random() > 0.25
      return {
        ok,
        kind: args.http ? 'http' : 'tcp',
        latencyMs: ok ? Math.round(2 + Math.random() * 30) : null,
        status: args.http && ok ? 200 : null,
        error: ok ? null : 'Connection refused'
      } as unknown as T
    }
    case 'get_sites':
      return structuredClone(mockSites) as T
    case 'save_site': {
      const site = args.site as Site
      const i = mockSites.findIndex((s) => s.id === site.id)
      if (i >= 0) mockSites[i] = { ...site }
      else mockSites.push({ ...site, id: 'site-' + Date.now() })
      return site as T
    }
    case 'delete_site': {
      const i = mockSites.findIndex((s) => s.id === args.id)
      if (i >= 0) mockSites.splice(i, 1)
      return undefined as T
    }
    case 'toggle_site': {
      const s = mockSites.find((x) => x.id === args.id)
      if (s) s.enabled = !s.enabled
      return s as T
    }
    case 'get_site_conf':
      return `# Generated by StackDeck — (mock)\nserver {\n    listen 80;\n    server_name myapp.test;\n    root "/Users/thyme/Projects/myapp/public";\n    index index.html index.htm index.php;\n\n    location / {\n        try_files $uri $uri/ /index.php?$query_string;\n    }\n\n    location ~ \\.php$ {\n        fastcgi_pass 127.0.0.1:9000;\n        fastcgi_index index.php;\n        include fastcgi.conf;\n    }\n}\n` as T
    case 'reload_nginx':
      return 'Nginx 已重载配置 (mock)' as T
    case 'mkcert_info':
      return structuredClone(mkcert) as T
    case 'mkcert_install_ca':
      return '本地 CA 已安装 (mock)' as T
    case 'mkcert_generate':
      return `已生成 ${args.domain} 证书 (mock)` as T
    case 'open_site_url':
      return undefined as T
    case 'service_resources':
      return { pids: [4566], cpu: 1.2, memMb: 156.4, uptimeSec: 93784, uptimeText: '1天 02:03:04' } as T
    case 'open_url':
      return undefined as T
    case 'disk_io_sample':
      return (2921079.86 + (Math.floor(Date.now() / 1000) % 97) * 0.02) as T
    case 'docker_daemon_status':
      return [true, false] as T
    case 'registry_current_cmd':
      return { current: 'https://registry.npmmirror.com' } as T
    case 'registry_set_cmd':
      return 'ok' as T
    case 'open_in_terminal':
      return undefined as T
    case 'qr_decode_file':
      return ['https://stackdeck.local/demo'] as T
    case 'set_window_title':
      return undefined as T
    case 'settings_reset':
      return 'mock-reset-backup' as T
    case 'update_tray_menu':
      return undefined as T
    case 'sync_sites_hosts_cmd':
      return mockSites.filter((s) => s.enabled).length as T
    case 'export_data':
      return JSON.stringify({ app: 'stackdeck', exportedAt: 1793200000, sites: mockSites, projects: mockProjects, settings: {} }, null, 2) as T
    case 'import_data':
      return 'sites (3), settings (3) (mock)' as T
    case 'list_versions': {
      const id = args.id as string
      if (id === 'php') {
        return [
          { formula: 'php', installed: true, version: '8.3.14', running: true },
          { formula: 'php@8.4', installed: false, version: null, running: false },
          { formula: 'php@8.2', installed: true, version: '8.2.20', running: false }
        ] as T
      }
      if (id === 'mysql') {
        return [
          { formula: 'mysql', installed: false, version: null, running: false },
          { formula: 'mysql@9.2', installed: false, version: null, running: false },
          { formula: 'mysql@8.4', installed: true, version: '8.4.3', running: true },
          { formula: 'mysql@8.0', installed: false, version: null, running: false }
        ] as T
      }
      const found = groups.flatMap((g) => g.services).find((s) => s.id === id)
      return [
        {
          formula: found?.brewName ?? id,
          installed: found?.installed ?? false,
          version: found?.version ?? null,
          running: found?.running ?? false
        }
      ] as T
    }
    case 'switch_version':
      return {
        ok: true,
        output: `$ brew unlink php → ok\n$ brew link --overwrite --force ${args.formula} → ok (mock)`
      } as ActionResult as T
    case 'hash_text':
      return 'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad' as T
    case 'hmac_text':
      return 'f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8' as T
    case 'aes_gcm_encrypt':
      return 'bW9jay1jaXBoZXJ0ZXh0LWJhc2U2NA==' as T
    case 'aes_gcm_decrypt':
      return 'mock-plaintext' as T
    case 'fake_data': {
      const kind = args.kind as string
      const count = (args.count as number) || 1
      const samples: Record<string, string[]> = {
        idcard: ['110105199003074219', '310115198512120035'],
        phone: ['13812345678', '15900001111'],
        name: ['王伟', '李秀英'],
        email: ['abc12345@example.com', 'xyz99887@test.local'],
        bankcard: ['6222020200001234567', '6217000010000000002'],
        ipv4: ['203.0.113.42', '198.51.100.7'],
        mac: ['02:1A:2B:3C:4D:5E', '02:9F:88:77:66:55']
      }
      const pool = samples[kind] ?? ['mock']
      return Array.from({ length: count }, (_, i) => pool[i % pool.length]) as T
    }
    case 'password_gen':
      return 'M0ck#Passw0rd!x9A' as T
    case 'random_bytes':
      return (args.encoding === 'base64' ? 'bW9jay1rZXktYnl0ZXM=' : '6d6f636b2d6b65792d6279746573') as T
    case 'snowflake_gen':
      return [1793112345678901234, 1793112345678901235] as T
    case 'snowflake_parse':
      return {
        id: args.id,
        timestampMs: 1793112345678,
        datetime: '2026-10-29 10:00:00 UTC',
        datacenterId: 1,
        workerId: 1,
        sequence: 2
      } as unknown as T
    case 'file_hash':
      return {
        path: args.path,
        algo: args.algo,
        hash: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
        size: 1024
      } as unknown as T
    case 'file_base64':
      return { path: args.path, size: 1024, base64: 'aGVsbG8gbW9jaw==' } as unknown as T
    case 'save_png_base64':
      return '/tmp/mock-qrcode.png' as T
    case 'run_diagnostics':
      return {
        score: 75,
        issues: [
          {
            id: 'php-not-running',
            severity: 'error',
            title: 'PHP 服务未运行，PHP 站点会 502',
            detail: '站点 myapp.test 使用 PHP 但 php/php-fpm 未启动。',
            fixId: 'start-php',
            fixArg: null
          },
          {
            id: 'svc-outdated-nginx',
            severity: 'warn',
            title: 'nginx 有可用升级（brew 1.27.3 → 1.27.4）',
            detail: 'Homebrew 检测到新版本。可单条修复（brew upgrade），或在工具箱-Homebrew 中查看全部可升级项。',
            fixId: 'upgrade-service',
            fixArg: 'nginx'
          },
          {
            id: 'hosts-missing',
            severity: 'warn',
            title: '1 个站点域名未注册到 hosts',
            detail: '以下域名无法本地解析：myapp.test。可一键同步。',
            fixId: 'sync-hosts',
            fixArg: null
          },
          {
            id: 'devcache-bulk',
            severity: 'info',
            title: '开发缓存堆积 7 GB',
            detail: 'npm/pip/yarn 等包管理缓存总量已超过 5 GB。工具箱「缓存清理」可按项查看并安全清理，不影响已安装的项目依赖。',
            fixId: 'devcache-clean',
            fixArg: null
          },
          {
            id: 'docker-zombie',
            severity: 'info',
            title: 'Docker 退出容器堆积（12 个）',
            detail: 'exited 容器会占用磁盘并干扰 docker ps 视野。到「工具箱-容器-Docker」可按容器删除，或 `docker container prune` 一键清空（注意会移除所有已停止容器）。',
            fixId: 'docker-clean',
            fixArg: null
          }
        ]
      } as unknown as T
    case 'get_recent_events':
      return [
        { timestampMs: Date.now() - 60000, service: 'mysql', action: 'start', source: 'app', ok: true },
        { timestampMs: Date.now() - 3600000, service: 'nginx', action: 'auto restart', source: 'watchdog', ok: true },
        { timestampMs: Date.now() - 90000, service: 'sites', action: 'save apache-test.local', source: 'config', ok: true },
        { timestampMs: Date.now() - 120000, service: 'redis', action: 'stop', source: 'tray', ok: true },
        { timestampMs: Date.now() - 180000, service: 'hosts', action: 'save', source: 'config', ok: true }
      ] as T
    case 'files_hash_batch':
      return ((args.paths as string[]) || []).map(p => ({ path: p, hash: 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855', ok: true })) as T
    case 'redis_bigkeys':
      return [
        { keyType: 'string', key: 'sess:abc123', size: '1024 bytes' },
        { keyType: 'list', key: 'job:queue', size: '320 entries' }
      ] as T
    case 'redis_keyspace':
      return [
        { db: 'db0', keys: 4, expires: 1, usedMemory: '1.02M' },
        { db: 'db1', keys: 12, expires: 3, usedMemory: '1.02M' }
      ] as T
    case 'redis_scan':
      return [
        { key: 'user:1001', keyType: 'hash', ttl: -1 },
        { key: 'session:abc', keyType: 'string', ttl: 3600 },
        { key: 'queue:tasks', keyType: 'list', ttl: -1 },
        { key: 'config:app', keyType: 'string', ttl: -1 }
      ] as T
    case 'redis_get_value':
      return {
        key: args.key,
        keyType: 'string',
        ttl: 3600,
        value: 'mock-value-for-' + args.key
      } as T
    case 'redis_delete_key':
      return true as T
    case 'php_ext_list': {
      const managed = [...phpExtManaged]
      const sources: [string, string][] = [
        ['mbstring', '/opt/homebrew/etc/php/8.3/php.ini'],
        ['pdo_mysql', '/opt/homebrew/etc/php/8.3/php.ini'],
        ['opcache', '/opt/homebrew/etc/php/8.3/conf.d/ext-opcache.ini']
      ]
      for (const m of managed) sources.push([m + '.so', '/opt/homebrew/etc/php/8.3/conf.d/stackdeck-extensions.ini'])
      return {
        phpFound: true,
        bin: '/opt/homebrew/bin/php',
        version: '8.3.14',
        iniPath: '/opt/homebrew/etc/php/8.3/php.ini',
        scanDir: '/opt/homebrew/etc/php/8.3/conf.d',
        managedPath: '/opt/homebrew/etc/php/8.3/conf.d/stackdeck-extensions.ini',
        extDir: '/opt/homebrew/lib/php/8.3/pecl/20230831',
        loaded: ['Core', 'date', 'json', 'mbstring', 'PDO', 'pdo_mysql', 'curl', 'Zend OPcache', ...managed],
        iniEnabled: ['mbstring', 'pdo_mysql', 'opcache', ...managed],
        managedEnabled: managed,
        iniSources: sources,
        available: ['redis', 'imagick', 'xdebug', 'swoole', 'opcache', ...managed]
      } as unknown as T
    }
    case 'php_ext_toggle': {
      const name = String(args.name).replace(/\.so$/i, '')
      if (args.enable) {
        if (!phpExtManaged.includes(name)) phpExtManaged.push(name)
        return [true, `${name} 已写入 stackdeck-extensions.ini，CLI 立即生效；Web（php-fpm）需重启 PHP 后生效`] as unknown as T
      }
      phpExtManaged = phpExtManaged.filter((n) => n !== name)
      return [true, `${name} 已停用，CLI 立即生效；Web（php-fpm）需重启 PHP 后生效`] as unknown as T
    }
    case 'svc_port_edit_info':
      if (args.id === 'nginx') {
        return {
          supported: true,
          configFile: '/opt/homebrew/etc/nginx/nginx.conf',
          lineNo: 36,
          current: 8092,
          active: true,
          note: '保存时将替换所有监听该端口的 listen 行（含 [::] ipv6 形态）并自动备份',
          listens: [
            { lineNo: 36, port: 8092, active: true, raw: 'listen       8092;' },
            { lineNo: 37, port: 8092, active: true, raw: 'listen [::]:8092;' },
            { lineNo: 84, port: 8000, active: false, raw: '#    listen       8000;' },
            { lineNo: 98, port: 443, active: false, raw: '#    listen       443 ssl;' }
          ]
        } as T
      }
      return {
        supported: true,
        configFile: '/opt/homebrew/etc/redis.conf',
        lineNo: 8,
        current: 6379,
        active: true,
        note: '保存时将替换该行并自动备份原文件'
      } as T
    case 'svc_port_edit_save':
      if (args.id === 'nginx') {
        return { ok: true, configFile: '/opt/homebrew/etc/nginx/nginx.conf', backupFile: '/opt/homebrew/etc/nginx/nginx.conf.stackdeck-bak', note: `已替换 listen 行为 ${args.newPort}（ipv4/ipv6 成对），重启服务后生效` } as T
      }
      return { ok: true, configFile: '/opt/homebrew/etc/redis.conf', backupFile: '/opt/homebrew/etc/redis.conf.stackdeck-bak', note: `已替换端口行（${args.newPort}），重启服务后生效` } as T
    case 'aes_cbc_encrypt':
      return btoa('mockcbc-' + String(args.text).slice(0, 8) + '-iv0123456789abcdef') as T
    case 'aes_cbc_decrypt':
      return 'mock-plain-text' as T
    case 'aes_ecb_encrypt':
      return btoa('mockecb-' + String(args.text).slice(0, 8)) as T
    case 'aes_ecb_decrypt':
      return 'mock-plain-text' as T
    case 'random_key_hex':
      return Array.from({ length: Number(args.bytes) * 2 }, () => Math.floor(Math.random() * 16).toString(16)).join('') as T
    case 'sites_reorder': {
      const ids = (args.ids as string[]) || []
      mockSites.sort((a, b) => {
        const ia = ids.indexOf(a.id)
        const ib = ids.indexOf(b.id)
        return (ia < 0 ? 999 : ia) - (ib < 0 ? 999 : ib)
      })
      return structuredClone(mockSites) as T
    }
    case 'rsa_generate':
      return [
        '-----BEGIN PRIVATE KEY-----\nMOCK\n-----END PRIVATE KEY-----',
        '-----BEGIN PUBLIC KEY-----\nMOCK\n-----END PUBLIC KEY-----'
      ] as T
    case 'rsa_encrypt':
      return btoa('mockrsa-' + String(args.text).slice(0, 8)) as T
    case 'rsa_decrypt':
      return 'mock-rsa-plain' as T
    case 'rsa_sign':
      return btoa('mockrsa-sign-' + String(args.text).slice(0, 8)) as T
    case 'rsa_verify':
      return true as T
    case 'dnsmasq_status':
      return { installed: true, running: true, domains: ['test', 'localhost'] } as T
    case 'dns_wildcard_save':
      return (args.domains as string[]) as T
    case 'dnsmasq_install':
      return '安装完成' as T
    case 'dns_resolver_wire':
      return `/etc/resolver/${String(args.tld)} 已写入` as T
    case 'site_conf_test':
      return (args.server === 'apache' ? '✓ Apache 配置语法正确' : '✓ Nginx 配置语法正确') as T
    case 'nginx_log_dir':
      // WIN-SITELOG：Windows mock 无 nginx 日志布局 → null（右键菜单应隐藏日志项）
      return (localStorage.getItem('mockOs') === 'windows' ? null : '/opt/homebrew/var/log/nginx') as T
    case 'proxy_status':
      return { http: { enabled: false, host: '', port: 0 }, https: { enabled: false, host: '', port: 0 }, socks: { enabled: false, host: '', port: 0 }, bypass: ['127.0.0.1', '*.local'] } as T
    case 'proxy_services':
      return ['Ethernet', 'Wi-Fi'] as T
    case 'proxy_enable':
      return { http: { enabled: true, host: String(args.host), port: Number(args.port) }, https: { enabled: true, host: String(args.host), port: Number(args.port) }, socks: { enabled: false, host: '', port: 0 }, bypass: ['127.0.0.1'] } as T
    case 'proxy_disable':
      return { http: { enabled: false, host: '', port: 0 }, https: { enabled: false, host: '', port: 0 }, socks: { enabled: false, host: '', port: 0 }, bypass: ['127.0.0.1'] } as T
    case 'certs_list':
      return [
        { domain: 'shop.test', file: '/certs/shop.test.pem', endDate: 'Aug 24 12:00:00 2028 GMT', expired: false, expiringSoon: false },
        { domain: 'legacy.test', file: '/certs/legacy.test.pem', endDate: 'Nov 01 09:00:00 2026 GMT', expired: false, expiringSoon: true }
      ] as T
    case 'hosts_profiles':
      return structuredClone(mockProfiles) as T
    case 'hosts_profile_save': {
      const name = String(args.name)
      if (mockProfiles.some((p2) => p2.name === name)) {
        mockProfiles = mockProfiles.map((p2) => (p2.name === name ? { ...p2, savedAtMs: Date.now() } : p2))
      } else {
        mockProfiles.push({ name, savedAtMs: Date.now(), entryCount: 4 })
      }
      return (mockProfiles.find((p2) => p2.name === name)) as T
    }
    case 'hosts_profile_read':
      return '##\n# mock profile\n127.0.0.1 localhost\n' as T
    case 'hosts_profile_delete':
      mockProfiles = mockProfiles.filter((p2) => p2.name !== String(args.name))
      return true as T
    case 'list_backups':
      return [
        { name: 'myapp-20261101-090000.sql', path: '/mock/backups/myapp-20261101-090000.sql', size: 2048, mtimeMs: Date.now() - 3600e3 },
        { name: 'demo-20261101-093000.db', path: '/mock/backups/demo-20261101-093000.db', size: 4096, mtimeMs: Date.now() }
      ] as T
    case 'delete_backup':
      return 2048 as T
    case 'events_export':
      return `已导出到 ${args.dest}（mock 12 条）` as T
    case 'events_clear':
      return 12 as T
    case 'docker_container_stats':
      return [
        { name: 'web', cpu: '0.15%', mem: '12.3MiB / 1GiB' },
        { name: 'cache', cpu: '1.20%', mem: '8.1MiB / 1GiB' }
      ] as T
    case 'support_bundle':
      return '/Users/me/Library/Application Support/com.stackdeck.app/support-bundle-20261103-1200.md (mock)' as T
    case 'health_weekly_export':
      return '/Users/me/Library/Application Support/com.stackdeck.app/reports/weekly-20261103.md (mock)' as T
    case 'analyze_access_log':
      return {
        ips: [['127.0.0.1', 42], ['192.168.1.8', 17]],
        paths: [['/api/v1/users', 30], ['/', 12]],
        statuses: [['200', 48], ['404', 6], ['500', 2]],
        total: 58,
        unparsed: 0
      } as T
    case 'hosts_profile_import':
      return { name: (args as { name: string }).name, savedAtMs: Date.now(), entryCount: 3 } as T
    case 'crontab_validate':
      return [] as T
    case 'hosts_profile_content':
      return '127.0.0.1 localhost\n# stackdeck mock profile' as T
    case 'res_metrics_load':
      return Array.from({ length: 20 }, (_, i) => ({
        ts: Date.now() - (20 - i) * 60000,
        cpu: 1.5 + Math.sin(i / 3) * 1.2,
        mb: 12 + i * 0.3
      })) as T
    case 'storage_usage':
      return [
        { name: 'reports', bytes: 524288, isDir: true },
        { name: 'metrics.json', bytes: 38912, isDir: false },
        { name: 'health.json', bytes: 8192, isDir: false },
        { name: 'settings.json', bytes: 1024, isDir: false }
      ] as T
    case 'settings_export':
      return `已导出到 ${args.dest}（mock 站点 4 个）` as T
    case 'settings_import':
      return '已导入（mock 站点 4 个），重启托盘/界面即生效' as T
    case 'db_reset_root_password':
      return `${String(args.serviceId)} root 密码已重置，服务已恢复运行` as T
    case 'db_list':
      return structuredClone(mockDbs) as T
    case 'db_create': {
      const name = String(args.name)
      if (mockDbs.some((d) => d.name === name)) throw new Error(`数据库 ${name} 已存在`)
      mockDbs.push({ name, system: false })
      return { ok: true, message: `数据库 ${name} 已创建` } as T
    }
    case 'db_drop': {
      const name = String(args.name)
      const found = mockDbs.find((d) => d.name === name)
      if (!found) throw new Error(`数据库 ${name} 不存在`)
      if (found.system) throw new Error('系统数据库不允许删除')
      mockDbs = mockDbs.filter((d) => d.name !== name)
      return { ok: true, message: `数据库 ${name} 已删除` } as T
    }
    case 'db_backup':
      return `${args.dest}（mock 2048 字节）` as T
    case 'sqlite_backup':
      return `${args.dest}（mock 4096 字节）` as T
    case 'checkup_diff_report':
      return {
        score_a: 92,
        score_b: 100,
        resolved: [{ severity: 'error', title: 'nginx 端口 80 未监听' }],
        introduced: [{ severity: 'info', title: 'PATH 中有 4 个失效目录' }]
      } as T
    case 'checkup_scores':
      return [
        { date: '20261028', score: 100 },
        { date: '20261029', score: 100 },
        { date: '20261030', score: 87 },
        { date: '20261031', score: 92 }
      ] as T
    case 'sm2_keygen':
      return {
        secretHex: '0'.repeat(64),
        publicHex: '04' + '1'.repeat(128)
      } as T
    case 'sm2_sign':
      return 'a'.repeat(128) as T
    case 'sm2_verify':
      return true as T
    case 'sm3_text':
      return '66c7f0f462eeedd9d1f2d46bdc10e4e24167c4875cf2f7a2297da02b8f4ba8e0' as T
    case 'sm4_cbc_encrypt':
      return 'fedcba98765432100123456789abcdef MOCKSM4CIPHERTEXT==' as T
    case 'sm4_cbc_decrypt':
      return 'mock 解密结果' as T
    case 'jasypt_encrypt_text':
      return 'c2FsdGl2Y2lwaGVydGV4dGFtcGxl ZASYPTMOCK==' as T
    case 'jasypt_decrypt_text':
      return 'mock 解密结果' as T
    case 'list_env_snapshots':
      return ['Brewfile-20261031', 'Brewfile-20261030'] as T
    case 'brew_restore':
      return '恢复完成 ✓\nFormula installed (mock)' as T
    case 'webhook_test':
      return 'feishu' as T
    case 'notify_custom':
      return 'sent' as T
    case 'cron_snapshots_list':
      return ['cron-1762060800.txt'] as T
    case 'cron_snapshot_content':
      return '*/5 * * * * echo mock' as T
    case 'cron_snapshot_restore':
      return (args as { name: string }).name as T
    case 'metrics_load':
      return Array.from({ length: 40 }, (_, i) => ({
        tsMs: Date.now() - (40 - i) * 60000,
        cpu: 12 + Math.sin(i / 5) * 8,
        mem: 62 + Math.cos(i / 7) * 5,
        load1: 2.2 + Math.sin(i / 6) * 1.1,
        netRx: 120 + Math.sin(i / 4) * 90,
        netTx: 45 + Math.cos(i / 5) * 30
      })) as T
    case 'cron_snapshot_manual':
      return 'cron-1762416000.txt' as T
    case 'check_release_latest':
      return 'v0.37.0' as T
    case 'cleanup_old_reports':
      return { removed: 3, freedBytes: 1835008 } as T
    case 'list_checkup_reports':
      return [
        {
          name: 'auto-checkup-20261031.md',
          path: '/mock/reports/auto-checkup-20261031.md',
          size: 451,
          mtimeMs: 1767225600000,
          auto: true
        },
        {
          name: 'checkup-20261030-120000.md',
          path: '/mock/reports/checkup-20261030-120000.md',
          size: 1024,
          mtimeMs: 1767139200000,
          auto: false
        }
      ] as T
    case 'health_load':
      return {
        mysql: [true, true, true],
        redis: [true, false, true]
      } as T
    case 'health_save':
      return undefined as T
    case 'db_query':
    case 'sqlite_query':
      return {
        columns: ['id', 'name'],
        rows: [
          ['1', 'Alice'],
          ['2', 'Bob']
        ]
      } as T
    case 'clipboard_list':
      return [
        { text: 'npm run build --silent', ts: 1761980400 },
        { text: 'export RUST_LOG=debug\nexport RUST_BACKTRACE=1', ts: 1761980280 },
        { text: 'https://github.com/tauri-apps/tauri', ts: 1761980100 }
      ] as T
    case 'clipboard_clear':
      return undefined as T
    case 'cron_describe_expr':
      return '工作日 09:00–17:00 每 15 分钟（mock）' as T
    case 'cron_next_times':
      return [1761980400, 1761981300, 1761982200, 1761983100, 1761984000] as T
    case 'mock_server_start':
      return 'Mock 已启动: http://127.0.0.1:18080 (mock)' as T
    case 'mock_server_stop':
      return undefined as T
    case 'mock_server_list':
      return [{ port: 18080, status: 200, running: true, requestCount: 2 }] as T
    case 'mock_server_requests':
      return [
        { ts: 1761980400, method: 'POST', path: '/webhook', headers: [['Content-Type', 'application/json']], body: '{"event":"push","repo":"stackdeck"}' },
        { ts: 1761980280, method: 'GET', path: '/health', headers: [], body: '' }
      ] as T
    case 'mock_server_clear':
      return undefined as T
    case 'npm_globals_upgrade':
      return '[ok]\nadded 1 package in 2s (mock)' as T
    case 'service_process_detail':
      return [
        { pid: 1234, command: 'nginx: master process nginx -g daemon off;', openFiles: 42 },
        { pid: 1235, command: 'nginx: worker process', openFiles: 17 }
      ] as T
    case 'disk_trash':
      return [1073741824, []] as T
    case 'disk_overview':
      return {
        dirs: [
          { path: '/Users/me/Library/Caches', class: 'caches', size: 3221225472, truncated: false },
          { path: '/Users/me/Library/Developer/Xcode/DerivedData', class: 'xcode', size: 1610612736, truncated: false },
          { path: '/Users/me/.npm', class: 'npm', size: 536870912, truncated: false }
        ],
        topFiles: [
          { path: '/Users/me/Library/Caches/Homebrew/api/tmp/big.tar.gz', size: 966367641, class: 'caches' },
          { path: '/Users/me/Library/Developer/Xcode/DerivedData/App-xyz/Build/Products/app', size: 483183820, class: 'xcode' }
        ]
      } as T
    case 'launch_agents':
      if (localStorage.getItem('mockOs') === 'windows') {
        return [
          { label: 'OneDrive', path: 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run', scope: 'user', program: '"C:\\Users\\me\\AppData\\Local\\Microsoft\\OneDrive.exe" /background', run_at_load: true, keep_alive: false, running_pid: null, last_exit: null },
          { label: 'StackDeck', path: 'HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run', scope: 'system', program: 'C:\\Program Files\\StackDeck\\stackdeck.exe --minimized', run_at_load: true, keep_alive: false, running_pid: null, last_exit: null }
        ] as T
      }
      return [
        { label: 'com.apple.pluginkit', path: '/System/Library/LaunchAgents/x.plist', scope: 'system', program: '/usr/bin/pluginkit', run_at_load: true, keep_alive: true, running_pid: 431, last_exit: null },
        { label: 'com.example.worker', path: '/Users/me/Library/LaunchAgents/w.plist', scope: 'user', program: '/opt/homebrew/bin/node', run_at_load: true, keep_alive: false, running_pid: null, last_exit: 127 }
      ] as T
    case 'schtasks_list':
      return [
        { name: '\\Microsoft\\Windows\\UpdateOrchestrator\\Schedule Scan', nextRun: '2026/11/7 3:12:00', status: '就绪' },
        { name: '\\StackDeckNightlyBackup', nextRun: '2026/11/7 2:00:00', status: '就绪' },
        { name: '\\OneDriveStandaloneUpdater', nextRun: 'N/A', status: '已禁用' }
      ] as T
    case 'schtasks_task_action':
      // WIN-CRNE：mock 同后端语义——系统任务拒绝，用户任务返回成功提示
      if (String(args?.name ?? '').startsWith('\\Microsoft\\')) {
        throw new Error('系统任务受保护，不可操作（\\Microsoft\\ 前缀）')
      }
      return `操作成功: ${String(args?.action ?? '')} ${String(args?.name ?? '')}` as T
    case 'schtasks_task_create':
      // WIN-CRNE2：mock 同后端语义——系统名拒绝/空命令拒绝，成功返回提示（mock 清单不真实变化）
      if (String(args?.name ?? '').startsWith('\\Microsoft\\')) {
        throw new Error('系统任务受保护，不可操作（\\Microsoft\\ 前缀）')
      }
      if (!String(args?.command ?? '').trim()) {
        throw new Error('命令不能为空')
      }
      return `操作成功: 已创建 ${String(args?.name ?? '')}` as T
    case 'docker_containers':
      return [
        { id: 'a1b2c3d4e5', name: 'web', image: 'nginx:1.27', state: 'exited', status: 'Exited (0) 2 days ago', ports: '0.0.0.0:8080->80/tcp' },
        { id: 'f6e5d4c3b2', name: 'cache', image: 'redis:7', state: 'running', status: 'Up 26 hours', ports: '0.0.0.0:6379->6379/tcp' }
      ] as T
    case 'docker_container_detail':
      return {
        name: 'cache',
        image: 'redis:7',
        state: 'running',
        startedAt: '2026-11-03T02:12:00Z',
        restartPolicy: 'unless-stopped',
        ports: ['0.0.0.0:6379 -> 6379/tcp'],
        mounts: ['/srv/redis-data -> /data'],
        networks: ['bridge']
      } as T
    case 'docker_container_action':
      return 'restart web (mock)' as T
    case 'docker_compose_action':
      return `compose ${(args as { action: string }).action} myapp (mock)` as T
    case 'docker_compose_logs':
      return '2026-11-02T08:00:00Z myapp-web-1: ready (mock)\n2026-11-02T08:00:01Z myapp-db-1: database system is ready (mock)' as T
    case 'first_run_check':
      return false as T
    case 'finish_first_run':
      return undefined as T
    case 'service_config_check':
      return { ok: true, output: 'nginx: the configuration file /opt/homebrew/etc/nginx/nginx.conf syntax is ok (mock)' } as T
    case 'selfheal_report_export':
      return '/Users/me/Library/Application Support/com.stackdeck.app/reports/selfheal-202611.md (mock)' as T
    case 'cron_next_batch':
      return [1761980400, null, 1761984000] as T
    case 'backup_file':
      return ((args as { path: string }).path + '.stackdeck.bak') as T
    case 'write_file':
      return (args as { path: string }).path as T
    case 'mock_rule_list':
      return [{ prefix: '/api/v1', status: 201, body: '{"v1":true}' }] as T
    case 'mock_rule_add':
      return undefined as T
    case 'mock_rule_del':
      return undefined as T
    case 'compose_projects':
      return [{ name: 'myapp', status: 'running(2)', configFiles: '/srv/myapp/docker-compose.yml' }] as T
    case 'compose_project_containers':
      return [
        { id: 'cc1', name: 'myapp-web-1', image: 'nginx:1.27', state: 'running', status: 'Up 3 hours', ports: '0.0.0.0:8080->80/tcp' },
        { id: 'cc2', name: 'myapp-db-1', image: 'postgres:17', state: 'running', status: 'Up 3 hours', ports: '5432/tcp' }
      ] as T
    case 'docker_logs':
      return '2026-11-01T08:00:00Z cache: ready to accept connections\n2026-11-01T08:00:01Z cache: Background saving started (mock)' as T
    case 's3_buckets':
      return ['photos', 'docs', 'backup'] as T
    case 's3_objects':
      return {
        items: [
          { key: '2026/10/cat.jpg', size: 153200, last_modified: '2026-10-20T08:30:00.000Z' },
          { key: '2026/10/readme.txt', size: 1204, last_modified: '2026-10-21T09:00:00.000Z' }
        ],
        truncated: true,
        next_token: 'mock-token-1'
      } as T
    case 's3_presign':
      return 'http://127.0.0.1:9000/photos/2026/10/cat.jpg?X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Signature=mock' as T
    case 'mongo_dbs':
      return ['admin', 'config', 'local', 'shop'] as T
    case 'mongo_collections':
      return ['users', 'orders', 'products'] as T
    case 'mongo_count':
      return 42 as T
    case 'mongo_docs':
      return {
        columns: ['_id', 'name', 'email', 'score'],
        rows: [
          ['{"$oid":"665f1a2b3c4d5e6f7081920a"}', 'Alice', 'alice@example.com', '92'],
          ['{"$oid":"665f1a2b3c4d5e6f7081920b"}', 'Bob', 'bob@example.com', '85']
        ]
      } as T
    case 'json_field_encrypt':
      return {
        result: JSON.stringify(JSON.parse((args as { json: string }).json), null, 2).replace('s3cret', 'ENC(jasypt-mock-AAAA)'),
        processed: 2,
        warnings: []
      } as T
    case 'json_field_decrypt':
      return {
        result: JSON.stringify(JSON.parse((args as { json: string }).json), null, 2),
        processed: 1,
        warnings: []
      } as T
    case 'redis_expire':
      return true as T
    case 'ping_host':
      return {
        ok: true,
        summary: '4 packets transmitted, 4 packets received, 0.0% packet loss · 8.1/9.2/11.0/1.3 ms',
        output: '--- mock ping ---\n4 packets transmitted, 4 packets received'
      } as T
    case 'dns_lookup':
      return { ok: true, records: ['93.184.216.34', '2606:2800:220:1:248:1893:25c8:1946'], error: null } as T
    case 'get_crontab':
      return sampleCrontab as T
    case 'save_crontab':
      return { ok: true, output: 'crontab 已保存 (mock)' } as ActionResult as T
    case 'get_projects':
      return structuredClone(mockProjects) as T
    case 'scan_projects':
      return structuredClone(mockProjects) as T
    case 'save_project': {
      const proj = args.project as ProjectWithState
      const i = mockProjects.findIndex((x) => x.id === proj.id)
      if (i >= 0) mockProjects[i] = { ...proj }
      else mockProjects.push({ ...proj, id: 'proj-' + Date.now(), running: null })
      return proj as T
    }
    case 'delete_project': {
      const i = mockProjects.findIndex((x) => x.id === args.id)
      if (i >= 0) mockProjects.splice(i, 1)
      return undefined as T
    }
    case 'start_project': {
      const p = mockProjects.find((x) => x.id === args.id)
      if (p) p.running = { pid: 40000 + Math.floor(Math.random() * 9999), startedAt: Date.now() / 1000 }
      return p?.running as T
    }
    case 'stop_project': {
      const p = mockProjects.find((x) => x.id === args.id)
      if (p) p.running = null
      return '已停止 (mock)' as T
    }
    case 'env_var_set':
      // WIN-ENV1：mock 同后端语义——系统关键变量拒绝，正常变量成功
      if (['PATH', 'TEMP', 'TMP', 'APPDATA', 'LOCALAPPDATA'].some((p) => p.toLowerCase() === String(args?.name ?? '').toLowerCase())) {
        throw new Error(`${args?.name} 为系统关键变量，禁止编辑`)
      }
      return `成功: 指定的值已得到保存。` as T
    case 'env_var_delete':
      if (['PATH', 'TEMP', 'TMP', 'APPDATA', 'LOCALAPPDATA'].some((p) => p.toLowerCase() === String(args?.name ?? '').toLowerCase())) {
        throw new Error(`${args?.name} 为系统关键变量，禁止删除`)
      }
      return `操作成功完成。` as T
    case 'install_service': {
      // WIN-ScoopSetup：mock 同后端语义——windows 模拟 scoop 缺失（触发代装窗链路）；mac 保持未实现原行为
      if (localStorage.getItem('mockOs') === 'windows') {
        throw new Error(
          'SCOOP_SETUP_REQUIRED: 未找到 scoop。可在弹窗中一键安装（用户级免提权，目录可自定义），或自行从 https://scoop.sh 安装。'
        )
      }
      throw new Error(`mock 未实现的命令: ${cmd}`)
    }
    case 'scoop_setup':
      // WIN-ScoopSetup：mock 直接成功（真实网络安装不进 mock）
      return 'scoop 安装成功（mock）' as T
    case 'custom_path_set':
      return '程序路径已登记（mock）' as T
    case 'custom_paths_list':
      return {} as T
    case 'service_diagnose':
      return {
        service: String(args?.id ?? 'nginx'),
        installed: true,
        running: false,
        scmState: null,
        ports: [
          { port: 80, listening: true, owner: 'httpd', pid: 4321 },
          { port: 443, listening: false, owner: '', pid: 0 }
        ],
        logPath: '/mock/logs/nginx-error.log',
        logTail: 'bind() to 0.0.0.0:80 failed\nAddress already in use',
        managedPid: null,
        orphanManaged: false,
        events: [{ timeMs: Date.now(), action: 'start', source: 'app', ok: false }],
        suggestions: [
          '端口 80 正被 httpd 占用——可在端口页结束该进程，或调整服务端口',
          '日志显示端口被占用——结束占用进程或改端口后重启'
        ],
        ok: true
      } as T
    case 'cfg_snapshots_list':
      return [
        { ts: Date.now() - 86400000, size: 2411 },
        { ts: Date.now() - 172800000, size: 2380 }
      ] as T
    case 'cfg_snapshot_read':
      return '# mock 快照内容\nserver {\n  listen 80;\n}' as T
    case 'cfg_snapshot_restore':
      return 'mock：已回滚（当前状态已先快照）' as T
    case 'cfg_snapshot_take':
      return 'mock：快照已生成' as T
    case 'dotenv_list':
      return [
        { name: '.env', exists: true, varCount: 3 },
        { name: '.env.local', exists: true, varCount: 2 },
        { name: '.env.staging', exists: true, varCount: 4 },
        { name: '.env.example', exists: false, varCount: 0 }
      ] as T
    case 'dotenv_read':
      return { vars: [
        { key: 'APP_NAME', value: 'stackdeck-demo', secret: false },
        { key: 'DB_HOST', value: 'localhost', secret: false },
        { key: 'DB_PASSWORD', value: 'abc••••', secret: true },
        { key: 'API_TOKEN', value: 'tok••••', secret: true }
      ] } as T
    case 'dotenv_set':
      return 'mock：变量已保存' as T
    case 'dotenv_delete':
      return 'mock：变量已删除' as T
    case 'dotenv_apply':
      return 'mock：配置集已应用（原 .env 已备份）' as T
    case 'env_templates_list': {
      // ROADMAP B1：模板清单（mock：与 mock catalog 安装态对齐——minio/redis/nginx 已装）
      const inst = (id: string) => ['nginx', 'redis', 'minio'].includes(id)
      return [
        { id: 'web', icon: '🌐', services: [{ id: 'nginx', installed: inst('nginx') }] },
        { id: 'cache', icon: '⚡', services: [{ id: 'redis', installed: inst('redis') }, { id: 'memcached', installed: inst('memcached') }] },
        { id: 'storage', icon: '📦', services: [{ id: 'minio', installed: inst('minio') }] },
        { id: 'api', icon: '🛠', services: [{ id: 'nginx', installed: inst('nginx') }, { id: 'redis', installed: inst('redis') }, { id: 'minio', installed: inst('minio') }] }
      ] as T
    }
    case 'env_template_apply': {
      // ROADMAP B1：模板应用（mock：全部步骤成功）
      const id = String(args?.id ?? 'tpl')
      return { template: id, ok: true, steps: [
        { service: 'nginx', action: 'install', ok: true, output: '已安装，跳过（mock）' },
        { service: 'nginx', action: 'start', ok: true, output: '已在运行（mock）' }
      ] } as T
    }
    case 'scoop_launch_suggestion': {
      // r17-42/r17-45：scoop 登记建议（mock 演示启动表命中的四个服务，其余 null；env 为默认注入）
      const id = String(args?.id ?? '')
      const base = 'D:\\development\\scoop\\apps'
      if (id === 'nginx') return { path: `${base}\\nginx\\current\\nginx.exe`, args: `-p "${base}\\nginx\\current"`, env: '' } as T
      if (id === 'caddy') return { path: `${base}\\caddy\\current\\caddy.exe`, args: `run --config "${base}\\caddy\\current\\Caddyfile"`, env: '' } as T
      if (id === 'redis') return { path: `${base}\\redis\\current\\redis-server.exe`, args: '', env: '' } as T
      if (id === 'minio') return { path: `${base}\\minio\\current\\minio.exe`, args: `server "${base}\\minio\\current\\data" --console-address ":9001"`, env: 'MINIO_ROOT_USER=minioadmin\nMINIO_ROOT_PASSWORD=minioadmin' } as T
      return null as T
    }
    case 'win_group_script': {
      // WIN-MANAGED：mock 生成样例 .cmd 内容（真实版走 SCM/托管数据）
      const name = String(args?.groupName ?? '启动组')
      const ids = (args?.ids as string[] | undefined) ?? []
      const lines = ['@echo off', `rem StackDeck 启动组「${name}」`, ...ids.map((id) => `echo ==>> 启动 ${id}`), 'echo ==>> 启动组全部处理完成']
      return lines.join('\n') as T
    }
    case 'service_qc_detail':
      // WIN-SVCQC：mock 同后端语义——windows 返回样例配置，其他平台报专有错误
      if (localStorage.getItem('mockOs') !== 'windows') {
        throw new Error('Windows 专有功能')
      }
      return {
        serviceName: 'StackDeckMock',
        startType: '自动',
        binaryPath: 'C:\\mock\\stackdeck-svc.exe',
        displayName: 'StackDeck Mock Service',
        dependencies: ['RPCSS'],
        startAccount: 'LocalSystem'
      } as T
    case 'service_config_start': {
      // WIN-SVCCFG：mock 同后端语义——disabled 切换需 UAC 语义（直接成功，真实 UAC 需弹窗）
      const mode = String(args?.mode ?? '')
      if (!['auto', 'demand', 'disabled', 'delayed'].includes(mode)) {
        throw new Error(`未知启动类型: ${mode}`)
      }
      return `SCM 配置已更新（mock, start=${mode}）` as T
    }
    case 'env_path_get':
      // WIN-ENVPATH：mock 返回样例用户级 PATH（含宏）
      return '%SystemRoot%;C:\\mock\\bin;D:\\mock\\services' as T
    case 'env_path_set':
      if (String(args?.value ?? '').includes('\n')) {
        throw new Error('PATH 值不能包含换行符')
      }
      return 'PATH 已更新（REG_EXPAND_SZ；备份 logs\\path-backup-0.txt）(mock)' as T
    case 'get_env_info_cmd':
      return {
        shell: '/bin/zsh',
        vars: [
          { key: 'HOME', value: '/Users/thyme' },
          { key: 'PATH', value: '/opt/homebrew/bin:/usr/bin:/bin' },
          { key: 'HTTP_PROXY', value: 'http://127.0.0.1:7890' },
          { key: 'LANG', value: 'zh_CN.UTF-8' }
        ],
        pathDirs: [
          { dir: '/opt/homebrew/bin', exists: true },
          { dir: '/usr/local/bin', exists: true },
          { dir: '/usr/bin', exists: true },
          { dir: '/opt/old-tool/bin', exists: false }
        ]
      } as unknown as T
    case 'project_log':
      return `[mock] VITE v7.3.7  ready in 97 ms\n\n[mock]   ➜  Local:   http://localhost:5173/\n[mock]   ➜  press h + enter to show help\n[mock] (编译耗时 412ms，无错误)` as T
    default:
      throw new Error(`mock 未实现的命令: ${cmd}`)
  }
}

export type { AppSettings }
