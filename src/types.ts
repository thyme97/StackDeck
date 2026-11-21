// 与 Rust 端 serde 结构一一对应

export interface PathInfo {
  path: string
  isDir: boolean
  /** false = 已定义但尚未生成（如 minio 首次启动前的数据目录），后端缺省为 true */
  exists?: boolean
}

export interface PortProcess {
  port: number
  process: string
}

export interface ServiceInfo {
  id: string
  group: string
  kind: 'service' | 'runtime'
  brewName: string | null
  installed: boolean
  version: string | null
  brewState: 'started' | 'stopped' | 'error' | 'not_installed' | 'no_brew' | 'unknown'
  running: boolean
  ports: number[]
  listeningPorts: number[]
  portProcesses: PortProcess[]
  configs: PathInfo[]
  logs: PathInfo[]
  binaries: string[]
  webUrl: string | null
  /** StackDeck 托管数据目录（Windows 托管/便携启动的数据落点；自定义页回填用，mac 恒空） */
  managedDataDir?: string
  /** 配置文件真实端口（nginx listen / redis 等四服务 port 指令解析；展示优先于静态候选） */
  configPorts?: number[]
  error: string | null
}

export interface ResourceUsage {
  pids: number[]
  cpu: number
  memMb: number
  /** 服务已运行秒数（取最老进程） */
  uptimeSec?: number | null
  /** 人性化文本（后端格式化，如 "2天 03:04:05"） */
  uptimeText?: string | null
}

export interface VersionInfo {
  formula: string
  installed: boolean
  version: string | null
  running: boolean
}

export interface CatalogGroup {
  key: string
  services: ServiceInfo[]
}

export interface ActionResult {
  ok: boolean
  output: string
}

export interface PortEntry {
  port: number
  pid: number
  command: string
  user: string
  addr: string
}

export interface HostEntry {
  lineIndex: number
  ip: string
  hostname: string
  aliases: string[]
  enabled: boolean
  comment: string | null
}

export interface HostsFile {
  entries: HostEntry[]
  raw: string
  writableHint: string
}

export interface ReadResult {
  path: string
  isDir: boolean
  content: string | null
  entries: PathInfo[] | null
  truncated: boolean
}

export interface SysInfo {
  cpuUsage: number | null
  memTotal: number | null
  memUsed: number | null
  load1: number | null
  load5: number | null
  load15: number | null
  /** 根卷磁盘（MB） */
  diskTotalMb: number | null
  diskUsedMb: number | null
  diskUsedPct: number | null
  /** 系统开机 epoch 秒（M35） */
  bootSecs: number | null
}

export interface DiagnosticIssue {
  id: string
  severity: 'error' | 'warn' | 'info'
  title: string
  detail: string
  fixId: string | null
  fixArg: string | null
}

export interface DiagnosticReport {
  score: number
  issues: DiagnosticIssue[]
}

export interface RedisKeyInfo {
  key: string
  keyType: string
  ttl: number
}

export interface RedisValue {
  key: string
  keyType: string
  ttl: number
  value: string
}

export interface PortEditInfo {
  supported: boolean
  configFile: string
  lineNo: number | null
  current: number | null
  active: boolean
  note: string
  /** nginx：全部 listen 行（含注释形态）；其余服务空 */
  listens?: ListenInfo[]
}

export interface ListenInfo {
  lineNo: number
  port: number
  active: boolean
  raw: string
}

export interface CertEntry {
  domain: string
  file: string
  endDate: string
  expired: boolean
  expiringSoon: boolean
}

export interface HostsProfile {
  name: string
  savedAtMs: number
  entryCount: number
}

export interface CertEntry {
  domain: string
  file: string
  endDate: string
  expired: boolean
  expiringSoon: boolean
}

export interface HostsProfile {
  name: string
  savedAtMs: number
  entryCount: number
}

export interface DbEntry {
  name: string
  system: boolean
}

export interface PhpExtReport {
  phpFound: boolean
  bin: string
  version: string
  iniPath: string
  scanDir: string
  managedPath: string
  extDir: string
  loaded: string[]
  iniEnabled: string[]
  managedEnabled: string[]
  iniSources: [string, string][]
  available: string[]
}

export interface ServiceEvent {
  timestampMs: number
  service: string
  action: string
  source: string
  ok: boolean
}

export interface ServiceGroup {
  id: string
  name: string
  services: string[]
}

export interface AppSettings {
  checkupMutedIds?: string[]
  desktopNotify?: boolean
  clipboardWatch?: boolean
  /** QUIET-1：勿扰时段 23:00–08:00 桌面通知静音 */
  quietHours?: boolean
  notifyOnlyFailures?: boolean
  theme: 'dark' | 'light' | 'system'
  locale: 'zh' | 'en'
  refreshSec: number
  envOverrides: Record<string, string>
  /** 服务可见性：null = 全部显示；数组 = 只显示列出的服务（勾选=显示） */
  enabledServices: string[] | null
  /** 端口关注列表（星标端口） */
  watchedPorts: number[]
  /** 常用入口书签 */
  bookmarks: { id: string; label: string; url: string }[]
  serviceGroups: ServiceGroup[]
  /** 默认启动组 id */
  defaultGroupId: string | null
  /** 应用启动时自动启动默认启动组 */
  autoStartGroup: boolean
  /** 界面缩放：small | standard | large */
  uiScale: 'small' | 'standard' | 'large'
  /** 服务自动恢复看护名单（brew 标记 started 但进程死亡时自动重启；空 = 关闭） */
  autoRestart: string[]
  /** 配置文件变更监听（外部改动入事件时间线；默认开） */
  watchConfigChanges: boolean
  /** 服务卡片自定义排序（id 顺序表，未列出的排末尾） */
  serviceOrder?: string[]
  /** 目录分享：上次分享的目录 */
  shareDir?: string
  /** 服务自定义覆盖（id → 字段名 → 值，schema 见 serviceOverrideSchema） */
  serviceOverrides?: Record<string, Record<string, string>>
  /** 服务备注（id → 文本，详情信息 tab 编辑） */
  serviceNotes?: Record<string, string>
  /** 自定义服务（B4：用户注册，只读纳管） */
  customServices?: {
    id: string
    name: string
    binary: string
    process: string
    ports: number[]
    dataDir: string
    logFile: string
  }[]
  /** 项目收藏置顶（J1） */
  pinnedProjects?: string[]
  /** 主题色（L2：空 = 默认） */
  accentColor?: string
  /** 通知 webhook URL（空 = 关闭） */
  notifyWebhook?: string
  /** webhook 格式：feishu | dingtalk | slack */
  notifyWebhookKind?: string
  /** 日志错误关键字告警开关（M7，默认开） */
  logAlertEnabled?: boolean
  /** 首次启动向导：新装 Default=false 触发；老配置文件缺字段 → serde 默认 true 不打扰 */
  onboarded?: boolean
  /** 数据库定时备份（M12）：开关 / 每日小时(0-23) / 每 family 保留份数 */
  dbBackupEnabled?: boolean
  dbBackupHour?: number
  dbBackupKeep?: number
}

export interface EnvVar {
  key: string
  value: string
}

export interface PathDir {
  dir: string
  exists: boolean
}

export interface PingResult {
  ok: boolean
  summary: string
  output: string
}

export interface DnsResult {
  ok: boolean
  records: string[]
  error: string | null
}

export interface EnvInfo {
  shell: string
  vars: EnvVar[]
  pathDirs: PathDir[]
}

export interface AppInfo {
  os: string
  name: string
  version: string
  brewPath: string | null
  brewVersion: string | null
  mcpCommand: string | null
}

export interface InstallProgress {
  id: string
  line: string
  done: boolean
  ok: boolean
}

// ===== Phase 2：站点 / 探活 / 证书 =====

export interface Site {
  id: string
  domain: string
  server: string
  root: string
  port: number
  php: boolean
  ssl: boolean
  enabled: boolean
  createdAt: number
  /** 重写模板：none(通用) | wordpress | laravel | spa | thinkphp */
  template: string
  /** 站点模式：static（静态/PHP）| proxy（反向代理本机应用端口） */
  mode: string
  /** 反代目标端口（mode=proxy 时使用） */
  proxyPort: number
}

export interface CheckupScore {
  /** 日期 yyyymmdd（来自报告文件名） */
  date: string
  score: number
}

export interface ProbeResult {
  ok: boolean
  kind: 'tcp' | 'http'
  latencyMs: number | null
  status: number | null
  error: string | null
}

export interface CertFile {
  domain: string
  path: string
}

export interface MkcertInfo {
  installed: boolean
  path: string | null
  caroot: string | null
  certs: CertFile[]
}

// ===== 项目一键启动 =====

export interface Project {
  id: string
  name: string
  path: string
  type: string
  command: string
  autoDetected: boolean
  framework?: string | null
}

export interface RunningInfo {
  pid: number
  startedAt: number
}

export interface ProjectWithState extends Project {
  running: RunningInfo | null
}
