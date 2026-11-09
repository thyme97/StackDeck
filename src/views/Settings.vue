<script setup lang="ts">
import { confirmDialog } from '../composables/confirm'
import { computed, onMounted, ref, watch } from 'vue'
import { useServicesStore, useToastStore } from '../stores/services'
import { useSettingsStore } from '../stores/settings'
import { useSitesStore } from '../stores/sites'
import { invoke, isTauri } from '../api/client'
import { pickFile, saveFileDialog } from '../api/dialog'
import { errText } from '../utils'
import { t } from '../i18n'
import { withTask } from '../composables/tasks'
import Toggle from '../components/Toggle.vue'
import ServiceIcon from '../components/ServiceIcon.vue'
import Modal from '../components/Modal.vue'
import FileViewer from '../components/FileViewer.vue'

const settings = useSettingsStore()

// ⬆ 自动更新（updater 插件；未配置 endpoints/签名时 check 会 reject → 提示）
// AUTOSTART-APP：登录自启开关（插件 JS API 仅 Tauri 环境可用；mock 下保持关闭态）
const autoStart = ref(false)
const autoStartBusy = ref(false)
async function loadAutoStart() {
  if (!isTauri) return
  try {
    const { isEnabled } = await import('@tauri-apps/plugin-autostart')
    autoStart.value = await isEnabled()
  } catch {
    autoStart.value = false
  }
}
async function toggleAutoStart() {
  if (autoStartBusy.value) return
  autoStartBusy.value = true
  try {
    const mod = await import('@tauri-apps/plugin-autostart')
    if (autoStart.value) {
      await mod.disable()
      autoStart.value = false
    } else {
      await mod.enable()
      autoStart.value = true
    }
    toasts.success(t(autoStart.value ? 'settings.autoStartOn' : 'settings.autoStartOff'))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    autoStartBusy.value = false
  }
}
const updBusy = ref(false)
const updMsg = ref('')
const updNotReady = ref(false)
// UPD-1：未就绪时提供 Releases 页直达（open_url 已跨平台）
function openReleases() {
  invoke('open_url', { url: 'https://github.com/thyme97/StackDeck/releases' }).catch((e) => toasts.error(String(e)))
}
async function checkUpdate() {
  if (updBusy.value) return
  updBusy.value = true
  updMsg.value = ''
  updNotReady.value = false
  // UPD-2：GitHub API 版本检查优先（无签名依赖）；失败回退 updater 插件
  try {
    const tag = await invoke<string>('check_release_latest')
    const cur = `v${settings.appInfo?.version ?? '0.0.0'}`
    if (tag && tag !== cur) {
      updMsg.value = t('settings.newVersion', { v: tag, cur })
      updNotReady.value = true // 复用 Releases 直达按钮
    } else {
      updMsg.value = t('settings.upToDate')
    }
    return
  } catch {
    /* API 不可达 → 走 updater 插件 */
  }
  try {
    const { check } = await import('@tauri-apps/plugin-updater')
    const { relaunch } = await import('@tauri-apps/plugin-process')
    const upd = await check()
    if (!upd) {
      updMsg.value = t('settings.upToDate')
      return
    }
    updMsg.value = t('settings.updFound', { v: upd.version ?? '' })
    await upd.downloadAndInstall()
    updMsg.value = t('settings.updInstalled')
    await new Promise((r) => setTimeout(r, 1200))
    await relaunch()
  } catch (e) {
    updMsg.value = t('settings.updUnavailable')
    updNotReady.value = true
  } finally {
    updBusy.value = false
  }
}
const services = useServicesStore()
const sites = useSitesStore()
const toasts = useToastStore()

type Tab = 'general' | 'services' | 'data' | 'about'
// M80：设置页搜索——关键词匹配卡片名，命中 chip 点击直达 tab
const settingsSearch = ref('')
// M105：恢复默认设置（备份 settings.json → 重置 → 前端重载）
const resetting = ref(false)
async function resetSettings() {
  if (resetting.value) return
  if (!await confirmDialog(t('settings.resetConfirm'))) return
  resetting.value = true
  try {
    const bak = await invoke<string>('settings_reset')
    await settings.init()
    toasts.success(bak === 'already-default' ? t('settings.resetAlready') : `${t('settings.resetDone')}: ${bak.split('/').pop()}`)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    resetting.value = false
  }
}

const SETTINGS_CARDS: { tab: Tab; key: string }[] = [
  { tab: 'general', key: 'settings.theme' },
  { tab: 'general', key: 'settings.csTitle' },
  { tab: 'general', key: 'settings.webhook' },
  { tab: 'general', key: 'settings.dbBackup' },
  { tab: 'services', key: 'settings.visibility' },
  { tab: 'services', key: 'settings.autoRestart' },
  { tab: 'data', key: 'settings.snapshots' },
  { tab: 'data', key: 'settings.dataMigrate' },
  { tab: 'data', key: 'settings.backups' },
  { tab: 'data', key: 'settings.storage' },
  { tab: 'data', key: 'data.title' },
  { tab: 'data', key: 'settings.mcp' },
  { tab: 'about', key: 'settings.about' }
]
const settingsHits = computed(() => {
  const q = settingsSearch.value.trim().toLowerCase()
  if (!q) return []
  return SETTINGS_CARDS.filter((c) => t(c.key).toLowerCase().includes(q) || c.tab.includes(q)).slice(0, 8)
})
function jumpTo(tabId: Tab) {
  tab.value = tabId
}

// M115：记住上次浏览的 tab（损坏值回落 general）
const VALID_TABS: Tab[] = ['general', 'services', 'data', 'about']
const tab = ref<Tab>(VALID_TABS.includes(localStorage.getItem('settingsTab') as Tab) ? (localStorage.getItem('settingsTab') as Tab) : 'general')
watch(tab, (v: Tab) => localStorage.setItem('settingsTab', v))

const mcpCommand = computed(
  () => settings.appInfo?.mcpCommand ?? '/Applications/StackDeck.app/Contents/MacOS/stackdeck'
)
const mcpConfig = computed(() =>
  JSON.stringify(
    { mcpServers: { stackdeck: { command: mcpCommand.value, args: ['--mcp'] } } },
    null,
    2
  )
)

// ===== 自定义服务（B4：只读纳管）=====
interface CustomServiceDef {
  id: string
  name: string
  binary: string
  process: string
  ports: number[]
  dataDir: string
  logFile: string
}
const csOpen = ref(false)
const csForm = ref<CustomServiceDef>({ id: '', name: '', binary: '', process: '', ports: [], dataDir: '', logFile: '' })
const csPortText = ref('')
const csSaving = ref(false)
async function saveCustomService() {
  const f = csForm.value
  const id = f.id.trim()
  if (!/^[a-z][a-z0-9-]{1,31}$/.test(id)) {
    toasts.error(t('settings.csIdRule'))
    return
  }
  if (!f.binary.trim()) {
    toasts.error(t('settings.csBinaryRequired'))
    return
  }
  const ports = csPortText.value
    .split(',')
    .map((x) => Number(x.trim()))
    .filter((n) => Number.isInteger(n) && n > 0 && n < 65536)
  csSaving.value = true
  try {
    const list = (settings.settings.customServices ?? []).filter((x) => x.id !== id)
    list.push({
      id,
      name: f.name.trim() || id,
      binary: f.binary.trim(),
      process: f.process.trim() || f.binary.trim().split('/').pop() || id,
      ports,
      dataDir: f.dataDir.trim(),
      logFile: f.logFile.trim()
    })
    await settings.save({ customServices: list })
    toasts.success(t('settings.csSaved', { id }))
    csOpen.value = false
    csForm.value = { id: '', name: '', binary: '', process: '', ports: [], dataDir: '', logFile: '' }
    csPortText.value = ''
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    csSaving.value = false
  }
}
async function removeCustomService(id: string) {
  if (!(await confirmDialog(t('settings.csRemoveConfirm', { id })))) return
  await settings.save({
    customServices: (settings.settings.customServices ?? []).filter((x) => x.id !== id)
  })
  toasts.success(t('settings.csRemoved', { id }))
}

// ===== 导出文件管理（M84）=====
interface ReportEntry {
  name: string
  path: string
  size: number
  mtimeMs: number
  auto: boolean
}
const reportFiles = ref<ReportEntry[]>([])
const viewingReport = ref('')
const fmtReportSize = (n: number) => (n > 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`)
async function loadReports() {
  try {
    reportFiles.value = await invoke<ReportEntry[]>('reports_list')
  } catch {
    reportFiles.value = []
  }
}
async function delReport(path: string) {
  try {
    const n = await invoke<number>('reports_delete', { paths: [path] })
    if (n > 0) toasts.success(t('settings.reportDeleted'))
    await loadReports()
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function clearReports() {
  if (!reportFiles.value.length) return
  if (!await confirmDialog(t('settings.reportsClearConfirm', { n: reportFiles.value.length }))) return
  try {
    const n = await invoke<number>('reports_delete', { paths: reportFiles.value.map((f) => f.path) })
    toasts.success(t('settings.reportsCleared', { n }))
    await loadReports()
  } catch (e) {
    toasts.error(errText(e))
  }
}

// ===== 通知外送（webhook）+ 桌面系统通知（M82）=====
const desktopNotify = ref(true)
async function sendTestNotify() {
  try {
    await invoke('desktop_notify', {
      title: 'StackDeck',
      text: t('settings.notifyTestBody'),
      force: true
    })
    toasts.success(t('settings.notifyTestSent'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

const notifyOnlyFailures = ref(false)
async function toggleOnlyFailures() {
  try {
    await settings.save({ notifyOnlyFailures: notifyOnlyFailures.value })
    toasts.success(t('settings.saved'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function toggleDesktopNotify() {
  try {
    await settings.save({ desktopNotify: desktopNotify.value })
    toasts.success(t('settings.saved'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

// QUIET-1：勿扰时段（23:00–08:00 桌面通知静音）
const quietHours = ref(false)
async function toggleQuietHours() {
  try {
    await settings.save({ quietHours: quietHours.value })
    toasts.success(t('settings.saved'))
  } catch (e) {
    toasts.error(errText(e))
  }
}
const webhookUrl = ref('')
const webhookKind = ref('feishu')
const webhookSaving = ref(false)
async function saveWebhook() {
  webhookSaving.value = true
  try {
    await settings.save({ notifyWebhook: webhookUrl.value.trim(), notifyWebhookKind: webhookKind.value })
    toasts.success(t('settings.webhookSaved'))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    webhookSaving.value = false
  }
}

// M45：重新运行首次启动向导
async function rerunWizard() {
  await settings.save({ onboarded: false })
}

// ===== 数据库定时备份（M12）=====
const dbBackupEnabled = ref(false)
const dbBackupHour = ref(3)
const dbBackupKeep = ref(7)
const dbBackupSaving = ref(false)
const dbBackupRunning = ref(false)
const dbBackupMsg = ref('')
interface DbBackupEntry {
  name: string
  path: string
  size: number
  mtimeMs: number
}
const dbBackupFiles = ref<DbBackupEntry[]>([])
const dbBackupLast = ref('')
const dbBackupExtra = ref(0)
// M52：下次执行预览（今天未到点=今天 hh:00；已过=明天 hh:00）
const dbBackupNext = computed(() => {
  const now = new Date()
  const h = settings.settings.dbBackupHour ?? 3
  if (!settings.settings.dbBackupEnabled) return ''
  const next = new Date(now)
  next.setHours(h, 0, 0, 0)
  if (next <= now) next.setDate(next.getDate() + 1)
  const today = new Date(now)
  today.setHours(0, 0, 0, 0)
  const day = next.getTime() - today.getTime() === 0 ? t('settings.nextToday') : t('settings.nextTomorrow')
  return t('settings.dbBackupNext', { day, time: `${String(h).padStart(2, '0')}:00` })
})

async function loadDbBackup() {
  dbBackupEnabled.value = settings.settings.dbBackupEnabled ?? false
  dbBackupHour.value = settings.settings.dbBackupHour ?? 3
  dbBackupKeep.value = settings.settings.dbBackupKeep ?? 7
  try {
    dbBackupFiles.value = (await invoke<DbBackupEntry[]>('db_backup_list')).slice(0, 5)
  } catch {
    dbBackupFiles.value = []
  }
  try {
    dbBackupLast.value = (await invoke<string | null>('db_backup_last_run')) ?? ''
  } catch {
    dbBackupLast.value = ''
  }
  try {
    dbBackupExtra.value = await invoke<number>('db_backup_prune_preview', { keep: settings.settings.dbBackupKeep ?? 7 })
  } catch {
    dbBackupExtra.value = 0
  }
}

async function saveDbBackup() {
  dbBackupSaving.value = true
  try {
    const hour = Math.min(23, Math.max(0, Math.round(dbBackupHour.value || 0)))
    const keep = Math.min(90, Math.max(1, Math.round(dbBackupKeep.value || 7)))
    await settings.save({ dbBackupEnabled: dbBackupEnabled.value, dbBackupHour: hour, dbBackupKeep: keep })
    dbBackupHour.value = hour
    dbBackupKeep.value = keep
    toasts.success(t('settings.dbBackupSaved'))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    dbBackupSaving.value = false
  }
}

// M24：备份校验和一键复制
async function copyChecksum(f: DbBackupEntry) {
  try {
    const r = await invoke<{ hash: string }>('file_hash', { path: f.path, algo: 'sha256' })
    try {
      await navigator.clipboard.writeText(r.hash)
    } catch {
      await invoke('copy_text', { text: r.hash })
    }
    toasts.success(t('settings.checksumCopied'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

const restoreBusy = ref('')
// 一键恢复（M14）：从文件名推断 family（db-mysql-* / db-postgres-*），双确认后回灌
async function restoreBackup(f: DbBackupEntry) {
  const family = f.name.startsWith('db-postgres-') ? 'postgres' : f.name.startsWith('db-mysql-') ? 'mysql' : null
  if (!family) {
    toasts.error(t('settings.dbRestoreUnknown'))
    return
  }
  if (!(await confirmDialog(t('settings.dbRestoreConfirm1', { name: f.name })))) return
  if (!(await confirmDialog(t('settings.dbRestoreConfirm2')))) return
  restoreBusy.value = f.path
  try {
    const msg = await invoke<string>('db_restore', {
      family,
      port: family === 'mysql' ? 3306 : 5432,
      path: f.path
    })
    toasts.success(msg)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    restoreBusy.value = ''
  }
}

async function runDbBackupNow() {
  dbBackupRunning.value = true
  dbBackupMsg.value = ''
  try {
    const rows = await invoke<{ service: string; ok: boolean; message: string }[]>('db_backup_run_now')
    dbBackupMsg.value = rows.length
      ? rows.map((r) => `${r.ok ? '✓' : '✕'} ${r.service}: ${r.message}`).join('\n')
      : t('settings.dbBackupNoTarget')
    if (rows.some((r) => r.ok)) toasts.success(t('settings.dbBackupDone'))
    await loadDbBackup()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    dbBackupRunning.value = false
  }
}

async function toggleLogAlert(e: Event) {
  const on = (e.target as HTMLInputElement).checked
  try {
    await settings.save({ logAlertEnabled: on })
    toasts.success(t(on ? 'settings.logAlertOn' : 'settings.logAlertOff'))
  } catch (err) {
    toasts.error(errText(err))
  }
}

const webhookTesting = ref(false)
async function testWebhook() {
  webhookTesting.value = true
  try {
    const kind = await invoke<string>('webhook_test')
    toasts.success(t('settings.webhookTestOk', { kind }))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    webhookTesting.value = false
  }
}

// ===== 存储占用（H24）=====
interface DirUsage {
  name: string
  bytes: number
  isDir: boolean
}
const usage = ref<DirUsage[]>([])
const usageTotal = computed(() => usage.value.reduce((acc, u) => acc + u.bytes, 0))
async function loadUsage() {
  try {
    usage.value = await invoke<DirUsage[]>('storage_usage')
  } catch {
    usage.value = []
  }
}

// ===== 环境快照（Brewfile-* 恢复）=====
const snapshots = ref<string[]>([])
const restoring = ref(false)
const restoreMsg = ref('')
async function loadSnapshots() {
  try {
    snapshots.value = await invoke<string[]>('list_env_snapshots')
  } catch {
    snapshots.value = []
  }
}
async function restoreSnapshot(file: string) {
  if (!(await confirmDialog(t('settings.restoreConfirm', { file })))) return
  restoring.value = true
  restoreMsg.value = ''
  try {
    restoreMsg.value = await invoke<string>('brew_restore', { file })
    toasts.success(t('settings.restoreDone'))
  } catch (e) {
    restoreMsg.value = errText(e)
    toasts.error(errText(e))
  } finally {
    restoring.value = false
  }
}

// ===== 数据迁移：设置+站点 导出/导入 =====
const migrating = ref(false)

// ---- 备份文件（backups/，MCP 自动命名 + 手动导出落盘）----
interface BackupEntry {
  name: string
  path: string
  size: number
  mtimeMs: number
}
const backups = ref<BackupEntry[]>([])
const fmtSize = (n: number) => (n >= 1024 * 1024 ? (n / 1024 / 1024).toFixed(1) + ' MB' : (n / 1024).toFixed(1) + ' KB')
async function loadBackups() {
  try {
    backups.value = await invoke<BackupEntry[]>('list_backups')
  } catch {
    backups.value = []
  }
}
async function removeBackup(b: BackupEntry) {
  if (!(await confirmDialog(t('settings.backupDeleteConfirm', { name: b.name })))) return
  try {
    await invoke('delete_backup', { path: b.path })
    await loadBackups()
    toasts.success(t('settings.backupDeleted'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function exportData() {
  const ts = new Date().toISOString().slice(0, 10).replace(/-/g, '')
  const dest = await saveFileDialog(`stackdeck-backup-${ts}.json`, [
    { name: 'JSON', extensions: ['json'] }
  ])
  if (!dest) return
  migrating.value = true
  try {
    const msg = await invoke<string>('settings_export', { dest })
    toasts.success(msg)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    migrating.value = false
  }
}

async function importData() {
  const src = await pickFile()
  if (!src) return
  if (!(await confirmDialog(t('settings.importConfirm')))) return
  migrating.value = true
  try {
    const msg = await invoke<string>('settings_import', { src })
    toasts.success(msg)
    // 重新拉取设置与站点（主题/语言/列表即时生效）
    await settings.reload()
    await sites.load().catch(() => {})
    await services.load().catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    migrating.value = false
  }
}

// ===== 服务显示（可见性）=====
// 语义：勾选 = 显示。null = 全部显示。
// 首次操作从「全量」出发，避免「只弹出一个 id、其他全消失」的联动感；
// 全量时归还 null，子集时保存显式列表。
// 设置页列表展示全量服务（含运行时），全量集合必须与展示一致，否则首次操作会把未列出的服务"联动"取消
const allServiceIds = () => services.flat.map((s) => s.id)

function isServiceVisible(id: string) {
  const list = settings.settings.enabledServices
  return list == null || list.includes(id)
}

function toggleServiceVisible(id: string) {
  const all = allServiceIds()
  const cur = new Set(settings.settings.enabledServices ?? all)
  if (cur.has(id)) cur.delete(id)
  else cur.add(id)
  const arr = [...cur]
  if (arr.length === 0 || arr.length === all.length) {
    save({ enabledServices: null })
  } else {
    save({ enabledServices: arr })
  }
}

// ===== 配置监听目标展示 =====
const watchList = ref<string[]>([])
  onMounted(async () => {
    loadAutoStart()
  loadReports()
  loadUsage()
  try {
    watchList.value = await invoke<string[]>('watch_targets')
  } catch { /* 非关键信息 */ }
  loadBackups()

  desktopNotify.value = settings.settings.desktopNotify ?? true
  quietHours.value = settings.settings.quietHours ?? false
  notifyOnlyFailures.value = settings.settings.notifyOnlyFailures ?? false
  webhookUrl.value = settings.settings.notifyWebhook ?? ''
  webhookKind.value = settings.settings.notifyWebhookKind || 'feishu'
  loadDbBackup()
  loadSnapshots()})

// ===== 服务自动恢复看护（watchdog）=====
// 仅常驻服务可看护（运行时没有启停语义）；空名单 = 关闭
function isAutoRestart(id: string) {
  return settings.settings.autoRestart?.includes(id) ?? false
}

function toggleAutoRestart(id: string) {
  const cur = new Set(settings.settings.autoRestart ?? [])
  if (cur.has(id)) cur.delete(id)
  else cur.add(id)
  save({ autoRestart: [...cur] })
}



// ===== 数据导出 / 导入 =====
const exportJson = ref('')
const importText = ref('')
const exporting = ref(false)
const importing = ref(false)

async function doExport() {
  exporting.value = true
  try {
    exportJson.value = await withTask(t('data.export'), () => invoke<string>('export_data'))
    try {
      await navigator.clipboard.writeText(exportJson.value)
      toasts.success(t('data.exported'))
    } catch {
      await invoke('copy_text', { text: exportJson.value })
      toasts.success(t('data.exported'))
    }
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    exporting.value = false
  }
}

async function doImport() {
  const payload = importText.value.trim()
  if (!payload) return
  if (!(await confirmDialog(t('data.importConfirm')))) return
  importing.value = true
  try {
    const r = await withTask(t('data.import'), () => invoke<string>('import_data', { payload }))
    toasts.success(`${t('data.imported')}: ${r}`)
    importText.value = ''
    await settings.init() // 重新加载设置到内存
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    importing.value = false
  }
}

async function copyMcp() {
  try {
    await navigator.clipboard.writeText(mcpConfig.value)
    toasts.success(t('settings.mcpCopied'))
  } catch {
    await invoke('copy_text', { text: mcpConfig.value })
    toasts.success(t('settings.mcpCopied'))
  }
}

// MCP prompt 模板库：标准工作流（独创，AI 生态）
const mcpPromptList = computed(() => [
  {
    title: t('mcpPrompt.diag502.title'),
    desc: t('mcpPrompt.diag502.desc'),
    prompt: t('mcpPrompt.diag502.body')
  },
  {
    title: t('mcpPrompt.siteSsl.title'),
    desc: t('mcpPrompt.siteSsl.desc'),
    prompt: t('mcpPrompt.siteSsl.body')
  },
  {
    title: t('mcpPrompt.killPort.title'),
    desc: t('mcpPrompt.killPort.desc'),
    prompt: t('mcpPrompt.killPort.body')
  },
  {
    title: t('mcpPrompt.healthCheck.title'),
    desc: t('mcpPrompt.healthCheck.desc'),
    prompt: t('mcpPrompt.healthCheck.body')
  }
])

async function copyPrompt(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    toasts.success(t('common.copied'))
  } catch {
    await invoke('copy_text', { text })
    toasts.success(t('common.copied'))
  }
}

async function save(patch: Parameters<typeof settings.save>[0]) {
  try {
    await settings.save(patch)
    toasts.success(t('settings.saved'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 低配机一键优化（r17-69）：刷新间隔 10s + 关剪贴板历史采样（Windows 上 PS 冷启动最重的后台项）
async function applyLowSpecPreset() {
  await save({ refreshSec: 10, clipboardWatch: false })
}

function openDataDir() {
  invoke('open_data_dir').catch((e) => toasts.error(String(e)))
}

const tabs: { id: Tab; label: () => string }[] = [
  { id: 'general', label: () => t('settings.tabGeneral') },
  { id: 'services', label: () => t('settings.tabServices') },
  { id: 'data', label: () => t('settings.tabData') },
  { id: 'about', label: () => t('settings.tabAbout') }
]
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.settings') }}</h1>
  </div>

  <!-- 顶部胶囊 Tab（对齐 FlyEnv 布局） -->
  <div class="seg-tabs">
    <button
      v-for="item in tabs"
      :key="item.id"
      class="seg-tab"
      :class="{ active: tab === item.id }"
      @click="tab = item.id"
    >
      {{ item.label() }}
    </button>
  </div>

  <!-- 通用 -->
  <div style="margin-bottom: 12px">
    <input class="input" v-model="settingsSearch" :placeholder="t('settings.searchPh')" style="max-width: 320px" />
    <div v-if="settingsHits.length" style="display: flex; gap: 6px; flex-wrap: wrap; margin-top: 8px">
      <button
        v-for="h in settingsHits"
        :key="h.key + h.tab"
        class="btn sm"
        style="font-size: 10.5px"
        @click="jumpTo(h.tab)"
      >{{ t(h.key) }} <span class="muted" style="font-size: 10px">→ {{ t('settings.tab' + h.tab[0].toUpperCase() + h.tab.slice(1)) }}</span></button>
    </div>
    <div v-else-if="settingsSearch.trim()" class="muted" style="font-size: 11.5px; margin-top: 8px">{{ t('settings.searchNone') }}</div>
  </div>

  <div v-if="tab === 'general'" class="grid-2">
    <div class="card">
      <h3>{{ t('settings.theme') }}</h3>
      <div class="btn-group">
        <button class="btn" :class="settings.settings.theme === 'dark' ? 'primary' : ''" @click="save({ theme: 'dark' })">
          {{ t('settings.themeDark') }}
        </button>
        <button class="btn" :class="settings.settings.theme === 'light' ? 'primary' : ''" @click="save({ theme: 'light' })">
          {{ t('settings.themeLight') }}
        </button>
        <button class="btn" :class="settings.settings.theme === 'system' ? 'primary' : ''" @click="save({ theme: 'system' })">
          {{ t('settings.themeSystem') }}
        </button>
        <input
          type="color"
          class="input"
          style="width: 46px; padding: 2px"
          :value="settings.settings.accentColor || '#6ee7b7'"
          :title="t('settings.accentColor')"
          @input="save({ accentColor: ($event.target as HTMLInputElement).value })"
        />
        <button
          v-if="settings.settings.accentColor"
          class="btn"
          @click="save({ accentColor: '' })"
        >{{ t('settings.accentReset') }}</button>
      </div>

      <h3 style="margin-top: 20px">{{ t('settings.language') }}</h3>
      <div class="btn-group">
        <button class="btn" :class="settings.settings.locale === 'zh' ? 'primary' : ''" @click="save({ locale: 'zh' })">
          中文
        </button>
        <button class="btn" :class="settings.settings.locale === 'en' ? 'primary' : ''" @click="save({ locale: 'en' })">
          English
        </button>
      </div>

      <h3 style="margin-top: 20px">{{ t('settings.uiScale') }}</h3>
      <div class="btn-group">
        <button class="btn" :class="settings.settings.uiScale === 'small' ? 'primary' : ''" @click="save({ uiScale: 'small' })">
          {{ t('settings.scaleSmall') }}
        </button>
        <button class="btn" :class="settings.settings.uiScale === 'standard' ? 'primary' : ''" @click="save({ uiScale: 'standard' })">
          {{ t('settings.scaleStandard') }}
        </button>
        <button class="btn" :class="settings.settings.uiScale === 'large' ? 'primary' : ''" @click="save({ uiScale: 'large' })">
          {{ t('settings.scaleLarge') }}
        </button>
      </div>

      <h3 style="margin-top: 20px">{{ t('settings.refreshInterval') }}</h3>
      <div class="btn-group">
        <button
          v-for="sec in [3, 5, 10, 30]"
          :key="sec"
          class="btn"
          :class="settings.settings.refreshSec === sec ? 'primary' : ''"
          @click="save({ refreshSec: sec })"
        >
          {{ sec }} {{ t('settings.seconds') }}
        </button>
      </div>

      <!-- 低配机一键优化（r17-69）：低配/高内存占用机器一键应用省资源预设 -->
      <div style="margin-top: 16px; display: flex; align-items: center; gap: 10px; flex-wrap: wrap">
        <button class="btn" @click="applyLowSpecPreset">{{ t('settings.lowSpecBtn') }}</button>
        <span class="muted" style="font-size: 11.5px">{{ t('settings.lowSpecHint') }}</span>
      </div>

      <h3 style="margin-top: 20px">{{ t('settings.autoStartGroup') }}</h3>
      <div style="display: flex; align-items: center; gap: 10px">
        <Toggle
          :model-value="settings.settings.autoStartGroup"
          @update:model-value="(v: boolean) => save({ autoStartGroup: v })"
        />
        <span class="muted" style="font-size: 12px">{{ t('settings.autoStartGroupHint') }}</span>
      </div>

      <h3 style="margin-top: 20px">{{ t('settings.watchConfigs') }}</h3>
      <div style="display: flex; align-items: center; gap: 10px">
        <Toggle
          :model-value="settings.settings.watchConfigChanges !== false"
          @update:model-value="(v: boolean) => save({ watchConfigChanges: v })"
        />
        <span class="muted" style="font-size: 12px">{{ settings.appInfo?.os === 'windows' ? t('settings.watchConfigsHintWin') : t('settings.watchConfigsHint') }}</span>
      </div>
      <div v-if="watchList.length" class="muted" style="font-size: 11.5px; margin: 6px 0 0 44px; line-height: 1.7">
        {{ t('settings.watching').replace('{n}', String(watchList.length)) }}：
        <span class="mono">{{ watchList.slice(0, 6).map((p) => p.split('/').pop()).join('、') }}{{ watchList.length > 6 ? ' …' : '' }}</span>
      </div>    </div>

    <!-- 自定义服务（只读纳管） -->
    <div class="card">
      <h3>
        🧩 {{ t('settings.csTitle') }}
        <template v-if="settings.settings.customServices?.length">({{ settings.settings.customServices.length }})</template>
        <span style="margin-left: auto"></span>
        <button class="btn sm primary" @click="csOpen = !csOpen">{{ csOpen ? '—' : '＋ ' + t('settings.csAdd') }}</button>
      </h3>
      <p class="muted" style="font-size: 12px; margin: 4px 0 10px">{{ t('settings.csHint') }}</p>
      <template v-if="csOpen">
        <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
          <input class="input mono" v-model="csForm.id" :placeholder="t('settings.csId')" style="width: 140px" />
          <input class="input" v-model="csForm.name" :placeholder="t('settings.csName')" style="width: 140px" />
          <input class="input mono" v-model="csForm.binary" :placeholder="t('settings.csBinary')" style="flex: 1; min-width: 200px" />
        </div>
        <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
          <input class="input mono" v-model="csPortText" :placeholder="t('settings.csPorts')" style="width: 160px" />
          <input class="input mono" v-model="csForm.process" :placeholder="t('settings.csProcess')" style="width: 160px" />
          <input class="input mono" v-model="csForm.dataDir" :placeholder="t('settings.csDataDir')" style="flex: 1; min-width: 180px" />
          <input class="input mono" v-model="csForm.logFile" :placeholder="t('settings.csLogFile')" style="flex: 1; min-width: 180px" />
        </div>
        <div style="margin-bottom: 10px">
          <button class="btn sm primary" :disabled="csSaving" @click="saveCustomService">{{ t('common.save') }}</button>
        </div>
      </template>
      <div v-for="c in settings.settings.customServices ?? []" :key="c.id" style="display: flex; align-items: center; gap: 10px; padding: 5px 0; font-size: 12.5px">
        <span class="mono" style="font-weight: 600">{{ c.id }}</span>
        <span class="muted" style="font-size: 11px">{{ c.name }} · {{ c.binary }}<template v-if="c.ports.length"> · :{{ c.ports.join(', :') }}</template></span>
        <span style="flex: 1"></span>
        <button class="btn sm danger" @click="removeCustomService(c.id)">✕</button>
      </div>
      <div v-if="!settings.settings.customServices?.length" class="muted" style="font-size: 11.5px">{{ t('settings.csEmpty') }}</div>
    </div>

    <!-- 通知外送 -->
    <div class="card">
      <h3>🔔 {{ t('settings.webhook') }}</h3>
      <div style="display: flex; align-items: center; gap: 10px; margin-bottom: 8px">
        <label class="flex" style="display: flex; align-items: center; gap: 6px; cursor: pointer; font-size: 12.5px">
          <input type="checkbox" v-model="desktopNotify" @change="toggleDesktopNotify" />
          {{ t('settings.desktopNotify') }}
        </label>
        <span class="muted" style="font-size: 11px">{{ t('settings.desktopNotifyHint') }}</span>
        <button class="btn sm" style="margin-left: auto; font-size: 10.5px" @click="sendTestNotify">{{ t('settings.notifyTest') }}</button>
      </div>
      <div style="display: flex; align-items: center; gap: 10px; margin-bottom: 8px">
        <label class="flex" style="display: flex; align-items: center; gap: 6px; cursor: pointer; font-size: 12.5px">
          <input type="checkbox" v-model="quietHours" @change="toggleQuietHours" />
          {{ t('settings.quietHours') }}
        </label>
        <span class="muted" style="font-size: 11px">{{ t('settings.quietHoursHint') }}</span>
      </div>
      <div style="display: flex; align-items: center; gap: 10px; margin-bottom: 8px">
        <label style="display: flex; align-items: center; gap: 6px; cursor: pointer; font-size: 12.5px">
          <input type="checkbox" v-model="notifyOnlyFailures" @change="toggleOnlyFailures" />
          {{ t('settings.notifyOnlyFailures') }}
        </label>
        <span class="muted" style="font-size: 11px">{{ t('settings.notifyOnlyFailuresHint') }}</span>
      </div>
      <p class="muted" style="font-size: 12px; margin: 4px 0 10px">{{ t('settings.webhookHint') }}</p>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center">
        <select class="input" v-model="webhookKind" style="width: 110px">
          <option value="feishu">飞书</option>
          <option value="dingtalk">钉钉</option>
          <option value="slack">Slack</option>
        </select>
        <input class="input mono" v-model="webhookUrl" :placeholder="t('settings.webhookPh')" style="flex: 1; min-width: 240px" />
        <button class="btn sm primary" :disabled="webhookSaving" @click="saveWebhook">{{ t('common.save') }}</button>
        <button class="btn sm" :disabled="webhookTesting" :title="t('settings.webhookTestTip')" @click="testWebhook">
          <span v-if="webhookTesting" class="spin"></span>
          {{ t('settings.webhookTest') }}
        </button>
      </div>
      <label style="display: flex; gap: 8px; align-items: center; margin-top: 12px; font-size: 12.5px; cursor: pointer">
        <input type="checkbox" :checked="settings.settings.logAlertEnabled ?? true" @change="toggleLogAlert" />
        {{ t('settings.logAlert') }}
        <span class="muted" style="font-size: 11px">{{ t('settings.logAlertHint') }}</span>
      </label>
    </div>

    <!-- 数据库定时备份（M12） -->
    <div class="card">
      <h3>🗄️ {{ t('settings.dbBackup') }}</h3>
      <p class="muted" style="font-size: 12px; margin: 4px 0 10px">
        {{ t('settings.dbBackupHint') }}
        <span v-if="dbBackupLast" style="margin-left: 8px">{{ t('settings.dbBackupLast', { d: dbBackupLast }) }}</span>
        <span v-if="dbBackupNext" style="margin-left: 8px">{{ dbBackupNext }}</span>
        <span v-if="dbBackupExtra > 0" class="tag warn" style="font-size: 10.5px; margin-left: 8px">
          {{ t('settings.dbBackupExtra', { n: dbBackupExtra }) }}
        </span>
      </p>
      <div style="display: flex; gap: 10px; flex-wrap: wrap; align-items: center">
        <label style="display: flex; gap: 6px; align-items: center; font-size: 12.5px">
          <input type="checkbox" v-model="dbBackupEnabled" />
          {{ t('settings.dbBackupEnabled') }}
        </label>
        <label style="display: flex; gap: 6px; align-items: center; font-size: 12.5px">
          {{ t('settings.dbBackupHour') }}
          <input class="input mono" type="number" min="0" max="23" v-model.number="dbBackupHour" style="width: 64px" />
        </label>
        <label style="display: flex; gap: 6px; align-items: center; font-size: 12.5px">
          {{ t('settings.dbBackupKeep') }}
          <input class="input mono" type="number" min="1" max="90" v-model.number="dbBackupKeep" style="width: 64px" />
        </label>
        <button class="btn sm primary" :disabled="dbBackupSaving" @click="saveDbBackup">
          <span v-if="dbBackupSaving" class="spin"></span>{{ t('common.save') }}
        </button>
        <button class="btn sm" :disabled="dbBackupRunning" @click="runDbBackupNow">
          <span v-if="dbBackupRunning" class="spin"></span>{{ t('settings.dbBackupNow') }}
        </button>
      </div>
      <div v-if="dbBackupMsg" class="log-box mono" style="padding: 10px; max-height: 140px; margin-top: 10px; white-space: pre-wrap">{{ dbBackupMsg }}</div>
      <div v-if="dbBackupFiles.length" style="margin-top: 10px">
        <div class="muted" style="font-size: 11.5px; margin-bottom: 4px">{{ t('settings.dbBackupRecent') }}</div>
        <div v-for="f in dbBackupFiles" :key="f.path" style="display: flex; align-items: center; gap: 10px; padding: 4px 0; font-size: 12px">
          <span class="mono">{{ f.name }}</span>
          <span style="flex: 1"></span>
          <span class="muted" style="font-size: 11px">{{ fmtSize(f.size) }} · {{ new Date(f.mtimeMs).toLocaleString() }}</span>
          <button class="btn sm" :title="t('svc.reveal')" @click="invoke('reveal_path', { path: f.path }).catch((e) => toasts.error(String(e)))">📂</button>
          <button
            class="btn sm"
            title="SHA-256"
            @click="copyChecksum(f)"
          >⧉</button>
          <button v-if="f.name.startsWith('db-')" class="btn sm danger" :disabled="restoreBusy !== ''" @click="restoreBackup(f)">
            <span v-if="restoreBusy === f.path" class="spin"></span>{{ t('settings.dbRestore') }}
          </button>
        </div>
      </div>
    </div>

  </div>

  <!-- 服务 -->
  <div v-if="tab === 'services'" class="grid-2">
    <div class="card" style="grid-column: 1 / -1">
      <h3>
        {{ t('settings.visibility') }}
        <span style="margin-left: auto"></span>
        <button class="btn sm" style="font-weight: 400" @click="save({ enabledServices: [] })">
          {{ t('settings.showAll') }}
        </button>
      </h3>
      <p class="muted" style="font-size: 12px; margin-bottom: 4px">{{ t('settings.visibilityHint') }}</p>
      <template v-for="g in services.groups" :key="g.key">
        <div class="section-label">
          {{ t('svc.group' + g.key[0].toUpperCase() + g.key.slice(1)) }}
        </div>
        <div class="svc-grid">
          <div
            v-for="s in g.services"
            :key="s.id"
            class="svc-card"
            :class="{ on: isServiceVisible(s.id) }"
            @click="toggleServiceVisible(s.id)"
          >
            <ServiceIcon :id="s.id" :size="26" />
            <div style="flex: 1; min-width: 0">
              <div class="svc-card-name">{{ s.id }}</div>
              <div class="svc-card-ver mono">{{ s.version ?? '—' }}</div>
            </div>
            <Toggle
              size="sm"
              :model-value="isServiceVisible(s.id)"
              @update:model-value="toggleServiceVisible(s.id)"
            />
          </div>
        </div>
      </template>
    </div>

    <div class="card" style="grid-column: 1 / -1">
      <h3>🛟 {{ t('settings.autoRestart') }}</h3>
      <p class="muted" style="font-size: 12px; margin-bottom: 4px">{{ t('settings.autoRestartHint') }}</p>
      <template v-for="g in services.groups" :key="g.key">
        <div v-if="g.services.some((s) => s.kind === 'service')" class="section-label">
          {{ t('svc.group' + g.key[0].toUpperCase() + g.key.slice(1)) }}
        </div>
        <div class="svc-grid">
          <div
            v-for="s in g.services.filter((x) => x.kind === 'service')"
            :key="s.id"
            class="svc-card"
            :class="{ on: isAutoRestart(s.id) }"
          >
            <ServiceIcon :id="s.id" :size="26" />
            <div style="flex: 1; min-width: 0">
              <div class="svc-card-name">{{ s.id }}</div>
              <div class="svc-card-ver mono">{{ s.version ?? '—' }}</div>
            </div>
            <Toggle
              size="sm"
              :model-value="isAutoRestart(s.id)"
              @update:model-value="toggleAutoRestart(s.id)"
            />
          </div>
        </div>
      </template>
    </div>

  </div>

  <!-- 数据与集成 -->
  <div v-if="tab === 'data'" class="grid-2">
    <!-- 数据类设置（F5：自通用区迁入） -->
    <!-- 环境快照恢复 -->
    <div class="card" v-if="snapshots.length">
      <h3>
        📦 {{ t('settings.snapshots') }} ({{ snapshots.length }})
        <span style="margin-left: auto"></span>
        <button class="btn sm danger" style="font-size: 10.5px" :disabled="resetting" :title="t('settings.resetHint')" @click="resetSettings">
          ↺ {{ t('settings.resetAll') }}
        </button>
      </h3>
      <div v-for="f in snapshots" :key="f" style="display: flex; align-items: center; gap: 10px; padding: 5px 0; font-size: 12.5px">
        <span class="mono" style="font-weight: 600">{{ f }}</span>
        <span class="muted" style="font-size: 11px">brew bundle install</span>
        <span style="flex: 1"></span>
        <button class="btn sm" :disabled="restoring" @click="restoreSnapshot(f)">{{ t('settings.restore') }}</button>
      </div>
      <pre v-if="restoreMsg" class="log-box mono" style="padding: 10px; max-height: 200px; margin-top: 8px">{{ restoreMsg }}</pre>
    </div>

    <!-- 数据迁移：设置+站点 导出/导入 -->
    <div class="card">
      <h3>{{ t('settings.dataMigrate') }}</h3>
      <p class="muted" style="font-size: 12px; margin: 4px 0 10px">{{ t('settings.dataMigrateHint') }}</p>
      <div style="display: flex; gap: 8px; flex-wrap: wrap">
        <button class="btn sm" :disabled="migrating" @click="exportData">{{ t('settings.exportData') }}</button>
        <button class="btn sm" :disabled="migrating" @click="importData">{{ t('settings.importData') }}</button>
      </div>
    </div>

    <!-- 备份文件（数据库/SQLite 备份落盘） -->
    <div class="card" v-if="backups.length">
      <h3>
        🗄 {{ t('settings.backups') }} ({{ backups.length }})
        <span class="muted" style="margin-left: auto; font-weight: 400; font-size: 11px">backups/</span>
      </h3>
      <div v-for="b in backups" :key="b.path" style="display: flex; align-items: center; gap: 10px; padding: 5px 0; font-size: 12.5px">
        <span class="mono" style="font-weight: 600">{{ b.name }}</span>
        <span class="muted" style="font-size: 11px">{{ fmtSize(b.size) }} · {{ new Date(b.mtimeMs).toLocaleString() }}</span>
        <span style="flex: 1"></span>
        <button class="btn sm" :title="t('svc.reveal')" @click="invoke('reveal_path', { path: b.path }).catch((e) => toasts.error(String(e)))">📂</button>
        <button class="btn sm danger" @click="removeBackup(b)">✕</button>
      </div>
    </div>


    <div class="card" style="grid-column: 1 / -1">
      <h3>📦 {{ t('settings.storage') }}<span class="muted" style="font-size: 12px; font-weight: 400"> · {{ fmtSize(usageTotal) }}</span></h3>
      <div v-if="usage.length" class="log-box mono" style="max-height: 220px; font-size: 11.5px">
        <div v-for="u in usage" :key="u.name" style="display: flex; padding: 2px 0">
          <span style="flex: 1">{{ u.isDir ? '📁' : '📄' }} {{ u.name }}</span>
          <span class="muted">{{ fmtSize(u.bytes) }}</span>
        </div>
      </div>
      <div v-else class="muted" style="font-size: 12px">—</div>
      <div class="btn-group" style="margin-top: 10px">
        <button class="btn sm" @click="loadUsage">{{ t('common.refresh') }}</button>
      </div>
    </div>

    <div class="card" style="grid-column: 1 / -1">
      <h3>💾 {{ t('data.title') }}</h3>
      <p class="muted" style="font-size: 12px; margin-bottom: 10px">{{ t('data.hint') }}</p>
      <div class="btn-group" style="margin-bottom: 10px">
        <button class="btn sm primary" :disabled="exporting" @click="doExport">{{ t('data.export') }}</button>
      </div>
      <textarea
        class="input"
        rows="4"
        v-model="importText"
        :placeholder="t('data.importPlaceholder')"
        style="margin-bottom: 10px"
      ></textarea>
      <button class="btn sm" :disabled="importing || !importText.trim()" @click="doImport">
        <span v-if="importing" class="spin"></span>
        {{ t('data.import') }}
      </button>
    </div>

    <div class="card" style="grid-column: 1 / -1">
      <h3>🤖 {{ t('settings.mcp') }}</h3>
      <p class="muted" style="font-size: 12.5px; margin-bottom: 10px">{{ t('settings.mcpHint') }}</p>
      <div class="log-box" style="max-height: 200px">{{ mcpConfig }}</div>
      <div class="btn-group" style="margin-top: 10px">
        <button class="btn sm primary" @click="copyMcp">{{ t('settings.mcpCopy') }}</button>
      </div>

      <!-- Prompt 模板库：标准工作流，复制给 AI 即可执行 -->
      <div style="margin-top: 16px; font-size: 12.5px; font-weight: 600; color: var(--text-2)">
        {{ t('settings.mcpPrompts') }}
      </div>
      <div class="mcp-prompts">
        <div v-for="tpl in mcpPromptList" :key="tpl.title" class="mcp-prompt">
          <div>
            <div style="font-weight: 600; font-size: 12.5px">{{ tpl.title }}</div>
            <div class="muted" style="font-size: 11.5px; margin-top: 2px">{{ tpl.desc }}</div>
          </div>
          <button class="btn sm" @click="copyPrompt(tpl.prompt)">{{ t('common.copy') }}</button>
        </div>
      </div>
    </div>

    <!-- 导出文件管理（M84） -->
    <div class="card">
      <h3>📤 {{ t('settings.reports') }}<span class="muted" style="margin-left: auto; font-weight: 400; font-size: 11px">reports/</span></h3>
      <div v-if="!reportFiles.length" class="muted" style="font-size: 12px; padding: 8px 0">{{ t('settings.reportsEmpty') }}</div>
      <div v-for="f in reportFiles" :key="f.path" style="display: flex; align-items: center; gap: 10px; padding: 5px 0; font-size: 12.5px">
        <span class="tag" style="font-size: 9px; padding: 1px 6px; flex-shrink: 0">{{ f.auto ? 'auto' : 'manual' }}</span>
        <span class="mono" style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1">{{ f.name }}</span>
        <span class="muted" style="flex-shrink: 0">{{ fmtReportSize(f.size) }}</span>
        <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :title="t('settings.reportPreview')" @click="viewingReport = f.path">👁</button>
        <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :title="t('common.copyPath')" @click="invoke('reveal_path', { path: f.path }).catch(() => {})">⧉</button>
        <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :title="t('settings.reportDel')" @click="delReport(f.path)">✕</button>
      </div>
      <div v-if="reportFiles.length" class="btn-group" style="margin-top: 8px">
        <button class="btn sm" @click="invoke('reveal_path', { path: reportFiles[0]?.path }).catch(() => {})">{{ t('settings.reportsOpen') }}</button>
        <button class="btn sm" @click="clearReports">{{ t('settings.reportsClear') }}</button>
      </div>
    </div>

    <!-- 导出文件内容预览（M120，复用 FileViewer 尾 300 行） -->
    <Modal
      v-if="viewingReport"
      :title="t('settings.reportPreview')"
      :subtitle="viewingReport.split('/').pop()"
      @close="viewingReport = ''"
    >
      <FileViewer :path="viewingReport" />
      <template #footer>
        <button class="btn" @click="viewingReport = ''">{{ t('common.close') }}</button>
      </template>
    </Modal>
  </div>

  <!-- 关于 -->
  <div v-if="tab === 'about'" class="grid-2">
    <div class="card" style="grid-column: 1 / -1">
      <h3>{{ t('settings.about') }}</h3>
      <div style="margin-top: 6px">
        <button class="btn sm" :disabled="updBusy" :title="t('settings.checkUpdateHint')" @click="checkUpdate">
          <span v-if="updBusy" class="spin"></span>⬆ {{ t('settings.checkUpdate') }}
        </button>
        <button
          v-if="isTauri"
          class="btn sm"
          :disabled="autoStartBusy"
          :title="t('settings.autoStartHint')"
          @click="toggleAutoStart"
        >
          {{ autoStart ? '⏹' : '▶' }} {{ t('settings.autoStart') }}
        </button>
        <div v-if="updMsg" class="muted" style="font-size: 11.5px; margin-top: 6px">
          {{ updMsg }}
          <button v-if="updNotReady" class="btn sm" style="margin-left: 6px" @click="openReleases">
            ↗ {{ t('settings.openReleases') }}
          </button>
        </div>
      </div>
      <p v-if="settings.appInfo?.os === 'windows'" class="muted" style="font-size: 11.5px; margin: 4px 0 0">{{ t('settings.winLimited') }}</p>
      <div class="info-grid">
        <div class="kv">
          <span class="k">StackDeck</span>
          <span class="v mono">v{{ settings.appInfo?.version ?? '0.1.0' }}</span>
        </div>
        <div class="kv">
          <span class="k">{{ t('settings.brewVersion') }}</span>
          <span class="v mono">{{ settings.appInfo?.brewVersion ?? t('status.noBrew') }}</span>
        </div>
        <div class="kv">
          <span class="k">{{ t('settings.brewPath') }}</span>
          <span class="v mono">{{ settings.appInfo?.brewPath ?? '—' }}</span>
        </div>
        <div class="kv">
          <span class="k">{{ t('settings.dataDir') }}</span>
          <span class="v"><button class="btn sm" @click="openDataDir">{{ t('common.open') }}</button></span>
        </div>
      </div>
      <p class="muted" style="margin-top: 16px; font-size: 12px">
        StackDeck — 本地开发环境管理台。服务管理基于 Homebrew，
        支持 Nginx / Apache / Caddy / MySQL / MariaDB / PostgreSQL / MongoDB / Redis /
        Memcached / RabbitMQ / PHP 与 Node / Python / Go / Java 等运行时。
      </p>
      <p class="muted" style="margin-top: 8px; font-size: 12px">
        Run <code class="mono">npm run app:dev</code> to develop, <code class="mono">npm run app:build</code> to bundle the macOS app.
      </p>
      <button class="btn sm" style="margin-top: 10px" @click="rerunWizard">🧭 {{ t('ob.rerun') }}</button>
    </div>
  </div>
</template>

<style scoped>
.mcp-prompts {
  display: flex;
  flex-direction: column;
  gap: 6px;
  margin-top: 8px;
}
.mcp-prompt {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 8px 12px;
  border: 1px solid var(--border-soft);
  border-radius: 10px;
  background: var(--panel-2);
  transition: border-color var(--dur-fast) var(--ease-out);
}
.mcp-prompt:hover {
  border-color: var(--border);
}
.mcp-prompt > div {
  flex: 1;
  min-width: 0;
}
</style>
