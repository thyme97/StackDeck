<script setup lang="ts">
import { buildDiagLines, errText } from '../utils'
import { useCopy } from '../composables/useCopy'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { invoke, listen } from '../api/client'
import { useServicesStore, useToastStore } from '../stores/services'
import { useSettingsStore } from '../stores/settings'
import { overrideFields } from '../serviceOverrideSchema'
import { showContextMenu, type ContextMenuItem } from '../composables/contextMenu'
import { confirmDialog, promptDialog } from '../composables/confirm'
import { withTask } from '../composables/tasks'
import { saveFileDialog } from '../api/dialog'
import { t } from '../i18n'
import type { InstallProgress, PortEditInfo, ProbeResult, ResourceUsage, ServiceInfo, VersionInfo } from '../types'
import Modal from '../components/Modal.vue'
import EditFile from '../components/EditFile.vue'
import FileViewer from '../components/FileViewer.vue'
import ServiceIcon from '../components/ServiceIcon.vue'
import RedisBrowser from './RedisBrowser.vue'
import PhpExtensions from './PhpExtensions.vue'
import Databases from './Databases.vue'
import MongoBrowser from './MongoBrowser.vue'
import ObjectBrowser from './ObjectBrowser.vue'
import Sparkline from '../components/Sparkline.vue'

const services = useServicesStore()
// WIN-W4：Windows 首版隐藏 Quick Look / PHP 扩展（settings 实例复用本文件既有 const settings）
const isWin = computed(() => settings.appInfo?.os === 'windows')
const settings = useSettingsStore()
const toasts = useToastStore()
const { copy } = useCopy()
const route = useRoute()
onBeforeUnmount(() => stopResTimer())

// 服务可见性过滤（null = 全部；数组 = 仅列出的可见）
const isVisible = (id: string) => {
  const list = settings.settings.enabledServices
  return list == null || list.includes(id)
}
const router = useRouter()

const selectedId = ref<string>('')
const selected = computed<ServiceInfo | undefined>(() => services.byId(selectedId.value))
// F25：配置内容送入 Diff（sessionStorage 中转）
// 配置校验（F35）
const cfgCheckOut = ref('')
const cfgCheckBusy = ref(false)
const cfgCheckOk = ref<boolean | null>(null)

async function cfgCheck() {
  if (!selected.value) return
  cfgCheckBusy.value = true
  cfgCheckOut.value = ''
  try {
    const r = await invoke<{ ok: boolean; output: string }>('service_config_check', { id: selected.value.id })
    cfgCheckOut.value = r.output
    cfgCheckOk.value = r.ok
    toasts[r.ok ? 'success' : 'error'](r.ok ? t('svc.cfgOk') : t('svc.cfgBad'))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    cfgCheckBusy.value = false
  }
}

async function sendToDiff(path: string, side: 'L' | 'R') {
  try {
    const r = await invoke<{ content: string }>('read_path', { path })
    sessionStorage.setItem('diffPreset' + side, r.content ?? '')
    sessionStorage.setItem('diffPresetName' + side, path.split('/').pop() ?? path)
    toasts.success(t('svc.diffSent', { side: side === 'L' ? '左' : '右' }))
  } catch (e) {
    toasts.error(errText(e))
  }
}

const tab = ref<'info' | 'versions' | 'configs' | 'logs' | 'redis' | 'ext' | 'db' | 'mongo' | 's3' | 'custom'>('info')
const logPath = ref('')
const logContent = ref('')
const logLoading = ref(false)
const logAuto = ref(false)
let logTimer: number | undefined

function setLogAuto(on: boolean) {
  if (logTimer) {
    window.clearInterval(logTimer)
    logTimer = undefined
  }
  if (on) {
    logTimer = window.setInterval(() => {
      if (logPath.value) refreshLog()
    }, 2000)
  }
}

onBeforeUnmount(() => setLogAuto(false))

// 批量操作模式
const selectMode = ref(false)
const selectedIds = ref<Set<string>>(new Set())
function toggleSelectMode() {
  selectMode.value = !selectMode.value
  selectedIds.value = new Set()
}
function togglePick(id: string) {
  const next = new Set(selectedIds.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  selectedIds.value = next
  lastPickedId = id
}

// Shift 范围选择：从上次点击项到当前项（按当前过滤后的展示顺序）
let lastPickedId = ''
const flatVisibleIds = computed(() => filteredGroups.value.flatMap((g) => g.services.map((s) => s.id)))
function pickClick(s: ServiceInfo, e: MouseEvent) {
  if (e.shiftKey && lastPickedId && lastPickedId !== s.id) {
    const ids = flatVisibleIds.value
    const a = ids.indexOf(lastPickedId)
    const b = ids.indexOf(s.id)
    if (a >= 0 && b >= 0) {
      const next = new Set(selectedIds.value)
      const [lo, hi] = a < b ? [a, b] : [b, a]
      for (let i = lo; i <= hi; i++) next.add(ids[i])
      selectedIds.value = next
      lastPickedId = s.id
      return
    }
  }
  togglePick(s.id)
}
function pickAll() {
  selectedIds.value = new Set(flatVisibleIds.value)
}
function pickInvert() {
  const next = new Set(flatVisibleIds.value.filter((id) => !selectedIds.value.has(id)))
  selectedIds.value = next
}
const batchBusy = ref(false)
async function batchAction(action: 'start' | 'stop') {
  batchBusy.value = true
  const n = selectedIds.value.size
  try {
    let cancelled = false
    await withTask(
      t('task.batch', { n, action: action === 'start' ? t('svc.start') : t('svc.stop') }),
      async (isCancelled) => {
        for (const id of selectedIds.value) {
          if (isCancelled()) {
            cancelled = true
            break
          }
          try {
            await services.act(id, action)
          } catch {
            /* 单个失败不阻塞 */
          }
        }
      }
    )
    if (cancelled) toasts.push(t('task.cancelled'), 'warn')
    toasts.success(`✓ ${n}`)
    selectedIds.value = new Set()
    selectMode.value = false
  } finally {
    batchBusy.value = false
  }
}

// 左列搜索过滤（数字查询同时匹配端口号）+ 自定义排序
const searchQuery = ref('')
// M48：状态筛选 all | running | stopped
const statusFilter = ref<'all' | 'running' | 'stopped'>('all')
// M61：watchdog 守护徽标
const isWatchdog = (id: string) => settings.settings.autoRestart?.includes(id) ?? false
const serviceOrder = computed(() => settings.settings.serviceOrder ?? [])
function orderIndexOf(id: string): number {
  const idx = serviceOrder.value.indexOf(id)
  return idx === -1 ? Number.MAX_SAFE_INTEGER : idx
}
const filteredGroups = computed(() => {
  const q = searchQuery.value.trim().toLowerCase()
  const qPort = /^\d{1,5}$/.test(q) ? Number(q) : null
  return services.groups
    .map((g) => ({
      ...g,
      services: g.services
        .filter((s) => {
          if (!isVisible(s.id)) return false
          if (statusFilter.value === 'running' && !s.running) return false
          if (statusFilter.value === 'stopped' && s.running) return false
          if (!q) return true
          return (
            s.id.toLowerCase().includes(q) ||
            (s.brewName ?? '').toLowerCase().includes(q) ||
            (s.version ?? '').toLowerCase().includes(q) ||
            (qPort != null && s.ports.includes(qPort))
          )
        })
        // 自定义排序：serviceOrder 索引序，未排序的排末尾
        .sort((a, b) => orderIndexOf(a.id) - orderIndexOf(b.id))
    }))
    .filter((g) => g.services.length)
})

// 右键菜单：组内上移/下移（写 settings.serviceOrder）
function moveService(s: { id: string }, dir: -1 | 1) {
  const cur = services.groups.find((g) => g.services.some((x) => x.id === s.id))
  if (!cur) return
  const ids = cur.services.map((x) => x.id)
  const display = [...ids].sort((a, b) => orderIndexOf(a) - orderIndexOf(b))
  const i = display.indexOf(s.id)
  const j = i + dir
  if (j < 0 || j >= display.length) return
  ;[display[i], display[j]] = [display[j], display[i]]
  // 合并进全局 order：其他组保持原相对顺序（未出现的服务追加）
  const merged = [...display, ...serviceOrder.value.filter((id) => !display.includes(id)), ...ids.filter((id) => !display.includes(id) && !serviceOrder.value.includes(id))]
  settings.save({ serviceOrder: merged })
  toasts.success(t('svc.reordered'))
}

// 列表拖拽排序（同组内移动，合并逻辑与右键上移/下移一致）
const dragSvcId = ref('')
const dragOverSvcId = ref('')
function onSvcDragStart(s: { id: string }, e: DragEvent) {
  dragSvcId.value = s.id
  e.dataTransfer?.setData('text/plain', s.id)
}
function onSvcDragOver(s: { id: string }) {
  dragOverSvcId.value = s.id
}
function onSvcDrop(s: { id: string }) {
  const from = dragSvcId.value
  dragOverSvcId.value = ''
  dragSvcId.value = ''
  if (!from || from === s.id) return
  const cur = services.groups.find((g) => g.services.some((x) => x.id === from))
  if (!cur || !cur.services.some((x) => x.id === s.id)) return
  const ids = cur.services.map((x) => x.id)
  const display = [...ids].sort((a, b) => orderIndexOf(a) - orderIndexOf(b))
  const fi = display.indexOf(from)
  const ti = display.indexOf(s.id)
  if (fi < 0 || ti < 0) return
  const [moved] = display.splice(fi, 1)
  display.splice(ti, 0, moved)
  const merged = [...display, ...serviceOrder.value.filter((id) => !display.includes(id)), ...ids.filter((id) => !display.includes(id) && !serviceOrder.value.includes(id))]
  settings.save({ serviceOrder: merged })
  toasts.success(t('svc.reordered'))
}

// 版本列表
const versions = ref<VersionInfo[]>([])
const versionsLoading = ref(false)

// 探活结果：port → result
const probeMap = ref<Record<number, ProbeResult>>({})
const probing = ref(false)

// M30：资源历史导出 CSV（res_metrics 全量落盘数据）
const resExporting = ref(false)
async function exportResCsv() {
  const id = selected.value?.id
  if (!id) return
  const dest = await saveFileDialog(`res-metrics-${id}.csv`, [{ name: 'CSV', extensions: ['csv'] }])
  if (!dest) return
  resExporting.value = true
  try {
    const p = await invoke<string>('res_metrics_export_csv', { id, dest })
    toasts.success(t('svc.resExported') + ': ' + p)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    resExporting.value = false
  }
}

// 资源占用（运行中服务）+ 历史曲线（40 点，详情页停留时 5s 采样）
const resources = ref<ResourceUsage | null>(null)

// DIAG-1：一键复制单服务诊断信息（报障/AI 排障输入；纯前端编排既有命令）
async function copyDiag() {
  const svc = selected.value
  if (!svc) return
  let logTail: string | null = null
  let logPath: string | null = null
  try {
    const log = svc.logs.find((l) => l.exists !== false) ?? svc.logs[0]
    if (log) {
      logTail = await invoke<string>('tail_file', { path: log.path, lines: 5 })
      logPath = log.path
    }
  } catch {
    /* 日志不可读则跳过 */
  }
  const text = buildDiagLines(svc, resources.value, logTail, logPath).join('\n')
  try {
    await navigator.clipboard.writeText(text)
  } catch {
    await invoke('copy_text', { text })
  }
  toasts.success(t('common.copied'))
}
const resLoading = ref(false)
const resHistory = ref<number[]>([])
let resTimer: number | undefined

// 进程详情（F14）
interface ProcDetail {
  pid: number
  command: string
  openFiles: number
}
const procDetail = ref<ProcDetail[]>([])
const procLoading = ref(false)

async function loadProcDetail(id: string) {
  procLoading.value = true
  try {
    procDetail.value = await invoke<ProcDetail[]>('service_process_detail', { id })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    procLoading.value = false
  }
}

// 配置保存后（L13）：nginx conf 提示 reload（toast action）
function onConfSaved() {
  loadResources(selected.value?.id ?? '')
  if (/nginx.*\.conf$/.test(editingFile.value)) {
    toasts.push(t('svc.reloadHint'), 'warn', {
      label: t('sites.reload'),
      run: async () => {
        try {
          const out = await invoke<string>('reload_nginx')
          toasts.success(out)
        } catch (e) {
          toasts.error(errText(e))
        }
      }
    })
  }
}

async function loadResources(id: string) {
  const s = services.byId(id)
  if (!s || !s.running) {
    resources.value = null
    resHistory.value = []
    return
  }
  resLoading.value = true
  try {
    resources.value = await invoke<ResourceUsage>('service_resources', { id })
    resHistory.value.push(resources.value.cpu)
    if (resHistory.value.length > 40) resHistory.value.shift()
    // 首次采样后用落盘历史补齐曲线（I2：跨重启可看）
    if (resHistory.value.length === 1) {
      invoke<{ ts: number; cpu: number }[]>('res_metrics_load', { id })
        .then((list) => {
          if (selectedId.value === id && resHistory.value.length <= 1 && list.length) {
            resHistory.value = list.slice(-40).map((e) => e.cpu)
          }
        })
        .catch(() => {})
    }
  } catch {
    resources.value = null
  } finally {
    resLoading.value = false
  }
}

function startResTimer(id: string) {
  stopResTimer()
  resTimer = window.setInterval(() => {
    if (selectedId.value === id) loadResources(id)
  }, 5000)
}
function stopResTimer() {
  if (resTimer) {
    window.clearInterval(resTimer)
    resTimer = undefined
  }
}

function openWeb(s: ServiceInfo) {
  if (s.webUrl) invoke('open_url', { url: s.webUrl }).catch((e) => toasts.error(errText(e)))
}

const viewingFile = ref('')
const editingFile = ref('')
const installTarget = ref<ServiceInfo | null>(null)
const installFormula = ref<string | null>(null)
const installLogs = ref<string[]>([])
const installDone = ref<null | boolean>(null)

// ---- 端口可视化修改（redis/mysql/mariadb/postgresql/nginx；写配置文件并备份）----
const PORT_EDIT_IDS = ['redis', 'mysql', 'mariadb', 'postgresql', 'nginx']
const portEditSupported = computed(() => !!selected.value && PORT_EDIT_IDS.includes(selected.value.id))
const portEdit = ref<PortEditInfo | null>(null)
const portEditOpen = ref(false)
const newPort = ref<number | null>(null)
const portSaving = ref(false)
// FB：nginx 多端口（listen 指令）——oldPort → 新端口 的编辑表
const nginxEdits = ref<Record<number, number | null>>({})
// nginx 生效 listen 按端口去重（ipv4/ipv6 同端口成对，保存时一次替换）
const nginxActiveListens = computed(() => {
  const seen = new Set<number>()
  return (portEdit.value?.listens ?? []).filter((l) => l.active && (seen.has(l.port) ? false : (seen.add(l.port), true)))
})

async function openPortEdit() {
  if (!selected.value) return
  try {
    portEdit.value = await invoke<PortEditInfo>('svc_port_edit_info', { id: selected.value.id })
    newPort.value = portEdit.value.current ?? selected.value.ports[0] ?? null
    // nginx：每个生效端口预填原值
    nginxEdits.value = {}
    for (const l of nginxActiveListens.value) nginxEdits.value[l.port] = l.port
    portEditOpen.value = true
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function savePortEdit() {
  if (!selected.value) return
  const isNginx = !!portEdit.value?.listens?.length
  portSaving.value = true
  try {
    if (isNginx) {
      // nginx：逐个改动端口调用（后端按旧端口成对替换 listen 行）
      const changes = Object.entries(nginxEdits.value)
        .map(([o, n]) => ({ old: Number(o), nw: n }))
        .filter((c) => c.nw != null && c.nw >= 1 && c.nw <= 65535 && c.nw !== c.old)
      if (!changes.length) {
        toasts.error(t('svc.portRange'))
        return
      }
      const notes: string[] = []
      for (const c of changes) {
        const r = await invoke<{ ok: boolean; note: string }>('svc_port_edit_save', {
          id: selected.value.id,
          oldPort: c.old,
          newPort: c.nw
        })
        notes.push(`${c.old} → ${c.nw}（${r.note}）`)
      }
      portEditOpen.value = false
      toasts.success(notes.join('\n'))
      if (await confirmDialog(t('svc.portRestartConfirm'))) {
        await services.act(selected.value.id, 'restart')
      }
      return
    }
    if (!newPort.value || newPort.value < 1 || newPort.value > 65535) {
      toasts.error(t('svc.portRange'))
      return
    }
    const r = await invoke<{ ok: boolean; note: string }>('svc_port_edit_save', {
      id: selected.value.id,
      oldPort: null,
      newPort: newPort.value
    })
    portEditOpen.value = false
    toasts.success(r.note)
    // 重启生效
    if (await confirmDialog(t('svc.portRestartConfirm'))) {
      await services.act(selected.value.id, 'restart')
    }
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    portSaving.value = false
  }
}

const groupKey = (k: string) => t('svc.group' + k[0].toUpperCase() + k.slice(1))

// 服务右键菜单
function svcMenu(e: MouseEvent, s: ServiceInfo) {
  const items: ContextMenuItem[] = []
  // 排序（组内上移/下移 + 恢复默认）
  items.push({ label: '↑ ' + t('svc.moveUp'), action: () => moveService(s, -1) })
  items.push({ label: '↓ ' + t('svc.moveDown'), action: () => moveService(s, 1) })
  if (settings.settings.serviceOrder?.length) {
    items.push({
      label: t('svc.resetOrder'),
      action: async () => {
        await settings.save({ serviceOrder: [] })
        toasts.success(t('svc.orderReset'))
      }
    })
  }
  if (s.webUrl) {
    const webUrl = s.webUrl
    items.push({ label: t('svc.copyWebUrl'), action: () => {
      void copy(webUrl)
      toasts.success(t('common.copied'))
    } })
  }
  if (s.kind === 'service' && s.installed) {
    items.push({
      label: t('svc.copyStartCmd'),
      action: async () => {
        const cmd = `brew services start ${s.brewName || s.id}`
        try {
          await navigator.clipboard.writeText(cmd)
        } catch {
          await invoke('copy_text', { text: cmd })
        }
        toasts.success(t('common.copied'))
      }
    })
    items.push({ label: t('svc.start'), action: () => act(s, 'start') })
    items.push({ label: t('svc.stop'), action: () => act(s, 'stop') })
    items.push({ label: t('svc.restart'), action: () => act(s, 'restart') })
  }
  if (s.configs.length) {
    // 优先取已存在的配置（未创建的路径打不开编辑器/Finder）
    const first = s.configs.find((c) => c.exists !== false) ?? null
    if (first) {
      items.push({
        label: t('svc.openEditor'),
        action: () => {
          invoke('open_text', { path: first.path }).catch((err) => toasts.error(String(err)))
        }
      })
      items.push({
        label: t('svc.reveal'),
        action: () => {
          invoke('reveal_path', { path: first.path }).catch((err) => toasts.error(String(err)))
        }
      })
    }
  }
  if (s.logs.length) {
    items.push({
      label: t('svc.logs'),
      action: () => {
        selectedId.value = s.id
        logPath.value = s.logs[0].path
        tab.value = 'logs'
        refreshLog()
      }
    })
  }
  if (items.length) showContextMenu(e, items)
}

function statusOf(s: ServiceInfo) {
  if (s.kind === 'runtime') return { cls: 'info', key: 'status.runtime' }
  if (s.brewState === 'no_brew') return { cls: 'warn', key: 'status.noBrew' }
  if (!s.installed) return { cls: '', key: 'status.notInstalled' }
  if (s.brewState === 'error') return { cls: 'err', key: 'status.error' }
  return s.running ? { cls: 'ok', key: 'status.running' } : { cls: '', key: 'status.stopped' }
}

async function loadVersions(id: string) {
  versionsLoading.value = true
  try {
    versions.value = await invoke<VersionInfo[]>('list_versions', { id })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    versionsLoading.value = false
  }
}

// M125：当前服务最近动态（events.json 按服务过滤前 5 条，信息 tab 展示）
interface SvcEvent { timestampMs: number; service: string; action: string; ok: boolean }
const svcEvents = ref<SvcEvent[]>([])
async function loadSvcEvents(id: string) {
  try {
    const all = await invoke<SvcEvent[]>('get_recent_events', { count: 200 })
    svcEvents.value = all.filter((e) => e.service === id).slice(0, 5)
  } catch {
    svcEvents.value = []
  }
}
function fmtEvtTime(ms: number) {
  const d = new Date(ms)
  const p = (n: number) => String(n).padStart(2, '0')
  return `${p(d.getMonth() + 1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`
}

// M123：单服务升级（brew_upgrade 阻塞命令，完成后刷新版本表）
const upgrading = ref(false)
async function upgradeSelected() {
  const s = selected.value
  if (!s?.brewName || !s.installed) return
  if (!await confirmDialog(t('svc.upgradeConfirm', { id: s.id }))) return
  upgrading.value = true
  try {
    await invoke<string>('brew_upgrade', { names: [s.brewName] })
    toasts.success(t('svc.upgradeDone', { id: s.id }))
    await loadVersions(s.id)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    upgrading.value = false
  }
}

async function probeAll() {
  const s = selected.value
  if (!s || !s.ports.length) return
  probing.value = true
  const httpGroup = s.group === 'web'
  await Promise.all(
    s.ports.map(async (port) => {
      try {
        probeMap.value[port] = await invoke<ProbeResult>('probe_port', {
          port,
          http: httpGroup && [80, 443, 8080].includes(port),
          path: '/',
          ssl: port === 443
        })
      } catch (e) {
        probeMap.value[port] = {
          ok: false,
          kind: 'tcp',
          latencyMs: null,
          status: null,
          error: String(e)
        }
      }
    })
  )
  probing.value = false
}

async function setDefault(formula: string) {
  const s = selected.value
  if (!s) return
  try {
    const r = await invoke<{ ok: boolean; output: string }>('switch_version', {
      id: s.id,
      formula
    })
    if (r.ok) {
      toasts.success(t('svc.switched'))
    } else {
      toasts.error(r.output)
    }
    await loadVersions(s.id)
    await services.load()
  } catch (e) {
    toasts.error(errText(e))
  }
}

// URL 是选中状态的源头：同路由下 ?svc= 变化（如 php→mysql 的深链跳转）也要跟随
watch(() => route.query.svc, (v) => {
  if (typeof v === 'string' && v && v !== selectedId.value && services.byId(v)) {
    selectedId.value = v
  }
})

// M112：日志行级高亮（ERROR 红 / WARN 黄，追日志快速定位）
const logContentLines = computed(() => logContent.value.split('\n'))
const logLineClass = (line: string) => {
  if (/\b(ERROR|FATAL|Error:|panic)\b/i.test(line)) return 'color: var(--err)'
  if (/\b(WARN|WARNING)\b/i.test(line)) return 'color: var(--warn)'
  return ''
}

// M98：日志自动滚动到底部（logContent 更新时跟随最新）
const logBoxEl = ref<HTMLElement | null>(null)
const logAutoScroll = ref(true)
function scrollLogToBottom() {
  if (logAutoScroll.value && logBoxEl.value) {
    logBoxEl.value.scrollTop = logBoxEl.value.scrollHeight
  }
}
function onLogAutoScroll() {
  if (logAutoScroll.value) scrollLogToBottom()
}
watch(logContent, () => scrollLogToBottom())

// M117：brew 安装目录（brew --prefix，缓存 + reveal/copy）
const brewPrefixes = ref<Record<string, string>>({})
async function loadBrewPrefix(svc: ServiceInfo) {
  if (!svc.brewName || !svc.installed || brewPrefixes.value[svc.id]) return
  try {
    const p = await invoke<string>('brew_prefix', { name: svc.brewName })
    brewPrefixes.value = { ...brewPrefixes.value, [svc.id]: p }
  } catch {
    /* 静默：brew 不可用时不显示 */
  }
}
function brewPrefixReveal(svc: ServiceInfo) {
  const p = brewPrefixes.value[svc.id]
  if (p) invoke('reveal_path', { path: p }).catch((e) => toasts.error(String(e)))
  else loadBrewPrefix(svc).then(() => brewPrefixReveal(svc))
}
function copyBrewPrefix(svc: ServiceInfo) {
  const p = brewPrefixes.value[svc.id]
  if (!p) return
  invoke('copy_text', { text: p }).then(() => toasts.success(t('common.copied'))).catch((e) => toasts.error(String(e)))
}

// M111/r17-40/r17-41：卸载服务（win=scoop_uninstall 停服前置+残留清理 / mac=brew uninstall）
// r17-41：确认交互由「输入服务 id」降级为标准确认弹窗——卸载可随时重装，输入式确认易误读为路径
const uninstalling = ref(false)
async function uninstallService() {
  const svc = selected.value
  if (!svc || uninstalling.value) return
  if (!(await confirmDialog(t('svc.uninstallPrompt', { id: svc.id })))) return
  uninstalling.value = true
  try {
    if (isWin.value) {
      await invoke<string>('scoop_uninstall', { id: svc.id })
    } else {
      await invoke<string>('brew_uninstall', { name: svc.brewName ?? svc.id })
    }
    toasts.success(t('svc.uninstalled', { id: svc.id }))
    await services.load()
    selectedId.value = ''
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    uninstalling.value = false
  }
}

// M133：清空日志文件（write_file 截断，确认后执行）
async function clearLog() {
  if (!logPath.value) return
  const fname = logPath.value.split('/').pop() ?? ''
  if (!await confirmDialog(t('svc.clearLogConfirm', { file: fname }))) return
  try {
    await invoke('write_file', { path: logPath.value, content: '' })
    toasts.success(t('svc.clearLogDone'))
    await refreshLog()
  } catch (e) {
    toasts.error(errText(e))
  }
}

// M86：日志尾部导出（复用 M71 落盘通道，prefix=log-<svc>）
async function exportLog() {
  try {
    const text = logContent.value || (await invoke<string>('tail_file', { path: logPath.value, lines: 300 }))
    const p = await invoke<string>('db_table_rows_export', {
      content: text,
      ext: 'txt',
      prefix: `log-${selected.value?.id ?? 'svc'}`
    })
    toasts.success(`${t('db.exported')}: ${p.split('/').pop()}`)
    await invoke('reveal_path', { path: p }).catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  }
}

// M116：左栏服务组折叠（localStorage 记忆）
const collapsedSvcGroups = ref(new Set<string>((localStorage.getItem('svcCollapsedGroups') ?? '').split(',').filter(Boolean)))
function toggleSvcGroup(key: string) {
  const s = new Set(collapsedSvcGroups.value)
  if (s.has(key)) s.delete(key)
  else s.add(key)
  collapsedSvcGroups.value = s
  localStorage.setItem('svcCollapsedGroups', [...s].join(','))
}

// M74：选中服务进程资源占用（CPU%/内存 MB）
interface ProcStatsOpt {
  pid: number
  cpu: number
  memMb: number
}
const procStats = ref(new Map<string, ProcStatsOpt>())
async function refreshProcStats(ids: string[]) {
  if (!ids.length) return
  try {
    const list = await invoke<(ProcStatsOpt | null)[]>('service_stats', { names: ids })
    const m = new Map(procStats.value)
    ids.forEach((id2, i) => {
      if (list[i]) m.set(id2, list[i]!)
      else m.delete(id2)
    })
    procStats.value = m
  } catch {
    /* 静默：徽标缺失不影响主流程 */
  }
}

// M75：运行状态变化时批量刷新列表行内徽标（immediate：列表首次加载后即拉取）
watch(
  () => [services.runningCount, services.flat.length] as const,
  () => refreshProcStats(services.flat.map((s) => s.id)),
  { immediate: true }
)

watch(selectedId, async (id) => {
  if (id) {
    refreshProcStats([id])
    const svc = services.byId(id)
    if (svc) loadBrewPrefix(svc)
    loadSvcEvents(id)
    // WIN-SVCQC：Windows 懒加载服务配置详情（sc qc）
    qcDetail.value = null
    if (isWin.value && services.byId(id)?.kind === 'service' && services.byId(id)?.installed) {
      qcLoading.value = true
      try {
        qcDetail.value = await invoke('service_qc_detail', { id })
      } catch {
        qcDetail.value = null
      } finally {
        qcLoading.value = false
      }
    }
  }
  // 选中状态同步到 URL（刷新/分享链接保持同一服务详情）
  if (id && route.query.svc !== id) {
    router.replace({ query: { ...route.query, svc: id } })
  }
  if (id && selected.value) loadCustom(selected.value)
  if (id && selected.value) loadNote(selected.value)
  tab.value = 'info'
  // Redis 运行中时直接打开键值浏览器
  if (id === 'redis' && services.byId(id)?.running) {
    tab.value = 'redis'
  }
  probeMap.value = {}
  versions.value = []
  const s = services.byId(id)
  if (s?.logs.length) {
    logPath.value = s.logs[0].path
    await refreshLog()
  } else {
    logPath.value = ''
    logContent.value = ''
  }
  // 运行中的服务自动探活 + 拉取资源占用
  if (s && s.running && s.ports.length) {
    probeAll()
  }
  if (s && s.running) {
    loadResources(s.id)
    startResTimer(s.id)
  } else {
    stopResTimer()
  }
})

watch(tab, async (tb) => {
  if (tb === 'versions' && selected.value && !versions.value.length) {
    await loadVersions(selected.value.id)
  }
})

watch(logPath, refreshLog)

async function refreshLog() {
  if (!logPath.value) return
  // 尚未生成的日志（服务未首次启动）不请求后端，直接提示
  const cur = selected.value?.logs.find((l) => l.path === logPath.value)
  if (cur?.exists === false) {
    logContent.value = `— ${t('svc.notCreated')} —`
    return
  }
  logLoading.value = true
  try {
    logContent.value = await invoke<string>('tail_file', { path: logPath.value, lines: 300 })
  } catch (e) {
    logContent.value = errText(e)
  } finally {
    logLoading.value = false
  }
}

// 端口是否来自用户自定义覆盖
function isCustomPort(p: number): boolean {
  const fields = settings.settings.serviceOverrides?.[selected.value?.id ?? '']
  if (!fields) return false
  return Object.entries(fields).some(([key, v]) =>
    key.toLowerCase().includes('port') &&
    v.split(',').map((x) => Number(x.trim())).includes(p)
  )
}

// FB：配置文件真实端口优先展示（nginx listen / redis 等四服务 port 指令解析）——
// 与 catalog 静态候选（用户改过 conf 时不一致）区分；自定义覆盖端口附加在后
const displayPorts = computed(() => {
  const s = selected.value
  if (!s) return []
  const base = s.configPorts?.length ? s.configPorts : s.ports
  const custom = s.ports.filter((p) => !base.includes(p) && isCustomPort(p))
  return [...base, ...custom]
})

// 健康历史采样（后端每 30s 一轮；cell title 给出估算采样时间）
const HEALTH_INTERVAL = 30
function healthSamples(id: string): boolean[] {
  return services.health[id] ?? []
}
function healthCellTitle(id: string, i: number, ok: boolean): string {
  const arr = healthSamples(id)
  const ageSec = (arr.length - 1 - i) * HEALTH_INTERVAL
  const t = new Date(Date.now() - ageSec * 1000).toLocaleTimeString()
  return `${t} ${ok ? '✓' : '✕'}`
}

// 健康历史导出 CSV（复制：时间戳/服务/状态）
async function exportHealthCsv(id: string) {
  const arr = healthSamples(id)
  if (!arr.length) return
  const rows = ['timestamp,service,up']
  for (let i = 0; i < arr.length; i++) {
    const ageSec = (arr.length - 1 - i) * HEALTH_INTERVAL
    const t = new Date(Date.now() - ageSec * 1000).toISOString().replace('T', ' ').slice(0, 19)
    rows.push(`"${t}",${id},${arr[i] ? '1' : '0'}`)
  }
  const csv = rows.join('\n')
  try {
    await navigator.clipboard.writeText(csv)
  } catch {
    await invoke('copy_text', { text: csv })
  }
  toasts.success(t('svc.healthExported', { n: String(arr.length) }))
}

// 自定义端口联动：探活命中的端口优先（脚本实例接管无缝）
const preferredPort = computed(() => {
  const svc = selected.value
  if (!svc) return 0
  return svc.listeningPorts[0] ?? (svc.configPorts?.length ? svc.configPorts[0] : (svc.ports[0] ?? 0))
})

// ---- 服务备注（settings.serviceNotes，详情信息 tab 编辑）----
const svcNote = ref('')
function loadNote(svc: ServiceInfo) {
  svcNote.value = settings.settings.serviceNotes?.[svc.id] ?? ''
}
function noteOf(id: string): string {
  return settings.settings.serviceNotes?.[id] ?? ''
}

// 所属启动组（卡片徽标，多组 +N）
function groupsOf(id: string): string[] {
  return (settings.settings.serviceGroups ?? []).filter((g) => g.services.includes(id)).map((g) => g.name)
}

// 组管理：可加入的组 / 移出 / 加入
const allGroups = () => settings.settings.serviceGroups ?? []
function joinableGroups(id: string) {
  return allGroups().filter((g) => !g.services.includes(id))
}
async function leaveGroup(id: string, gname: string) {
  const groups = allGroups().map((g) =>
    g.name === gname ? { ...g, services: g.services.filter((x) => x !== id) } : g
  )
  await settings.save({ serviceGroups: groups.filter((g) => g.services.length) })
  toasts.success(t('svc.groupLeft', { name: gname }))
}
async function joinGroup(id: string, gid: string) {
  if (!gid) return
  const groups = allGroups().map((g) =>
    g.id === gid && !g.services.includes(id) ? { ...g, services: [...g.services, id] } : g
  )
  await settings.save({ serviceGroups: groups })
  toasts.success(t('svc.groupJoined'))
}
async function saveNote(svc: ServiceInfo) {
  const map = { ...(settings.settings.serviceNotes ?? {}) }
  const v = svcNote.value.trim()
  if (v) map[svc.id] = v
  else delete map[svc.id]
  await settings.save({ serviceNotes: map })
  toasts.success(t('svc.noteSaved'))
}

// ---- 自定义覆盖：按服务 schema 渲染字段（脚本启动实例纳管）----
// FB：从服务实测数据回填（端口/配置/日志/数据目录），不再只有占位提示；
// 只提交相对基线有变化的字段，防止把回填默认值静默固化成覆盖
const customFields = ref<Record<string, string>>({})
let customOriginal: Record<string, string> = {}
let customSeeded: Record<string, string> = {}
function loadCustom(svc: ServiceInfo) {
  const ov = settings.settings.serviceOverrides?.[svc.id] ?? {}
  customOriginal = { ...ov }
  const seeded: Record<string, string> = { ...ov }
  const keys = new Set(overrideFields(svc.id).map((f) => f.key))
  const setIfEmpty = (key: string, val?: string) => {
    if (val && !seeded[key]) seeded[key] = val
  }
  const liveCfgs = svc.configs.filter((c) => c.exists !== false)
  const liveLogs = svc.logs.filter((l) => l.exists !== false)
  if (keys.has('port')) setIfEmpty('port', svc.ports.length ? String(svc.ports[0]) : '')
  if (keys.has('consolePort')) setIfEmpty('consolePort', svc.ports.length > 1 ? String(svc.ports[1]) : '')
  if (keys.has('confFile')) setIfEmpty('confFile', liveCfgs.find((c) => !c.isDir)?.path)
  if (keys.has('dataDir')) {
    // scoop 形态 minio 数据目录 = current\data（与 win_scoop_launch 启动参数同源）
    let scoopData = ''
    const sp = scoopSuggestion.value?.path
    if (svc.id === 'minio' && sp) {
      const dir = sp.slice(0, Math.max(sp.lastIndexOf('\\'), sp.lastIndexOf('/')))
      if (dir) scoopData = `${dir}\\data`
    }
    setIfEmpty('dataDir', liveCfgs.find((c) => c.isDir)?.path || scoopData || svc.managedDataDir)
  }
  if (keys.has('certsDir')) setIfEmpty('certsDir', liveCfgs.find((c) => c.isDir && /cert/i.test(c.path))?.path)
  if (keys.has('logFile')) setIfEmpty('logFile', liveLogs.find((l) => !l.isDir)?.path)
  if (keys.has('logDir')) setIfEmpty('logDir', liveLogs.find((l) => l.isDir)?.path)
  customSeeded = { ...seeded }
  customFields.value = seeded
}
const customDirty = computed(() => {
  const s = selected.value
  if (!s) return false
  for (const f of overrideFields(s.id)) {
    const v = (customFields.value[f.key] ?? '').trim()
    const saved = customOriginal[f.key]
    if (saved !== undefined) {
      if (v !== saved) return true
    } else if (v && v !== (customSeeded[f.key] ?? '')) {
      return true
    }
  }
  return false
})
async function saveCustom(svc: ServiceInfo) {
  const map = { ...(settings.settings.serviceOverrides ?? {}) }
  const fields: Record<string, string> = {}
  for (const f of overrideFields(svc.id)) {
    const v = (customFields.value[f.key] ?? '').trim()
    if (!v) continue
    // 已保存字段原值原样保留；未保存字段仅在与回填基线不同时提交
    if (customOriginal[f.key] !== undefined || v !== (customSeeded[f.key] ?? '')) {
      fields[f.key] = v
    }
  }
  if (Object.keys(fields).length) map[svc.id] = fields
  else delete map[svc.id]
  await settings.save({ serviceOverrides: map })
  toasts.success(t('svc.customSaved'))
  tab.value = 'info'
  await services.load()
}

async function act(s: ServiceInfo, action: 'start' | 'stop' | 'restart') {
  try {
    await services.act(s.id, action)
    const verb = { start: t('svc.start'), stop: t('svc.stop'), restart: t('svc.restart') }[action]
    toasts.success(`${s.id}: ${verb} ✓`)
  } catch (e) {
    toasts.error(`${t('svc.actionFailed')}: ${errText(e)}`)
  }
}

async function startInstall(s: ServiceInfo, formula?: string) {
  installTarget.value = s
  installFormula.value = formula ?? null
  installLogs.value = []
  installDone.value = null
  try {
    const r = await invoke<{ ok: boolean; output: string }>('install_service', {
      id: s.id,
      formula: formula ?? null
    })
    installDone.value = r.ok
    if (r.ok) {
      toasts.success(`${s.id}: ${t('svc.installDone')}`)
      await services.load()
      // 安装成功自动启动（对齐 FlyEnv 体验）；失败不影响安装结果
      if (s.kind === 'service') {
        try {
          await services.act(s.id, 'start')
          toasts.success(`${s.id}: ${t('svc.autoStarted')}`)
        } catch (e) {
          toasts.error(String(e).replace(/^Error:\s*/, ''))
        }
      }
    } else {
      toasts.error(`${s.id}: ${t('svc.installFailed')}`)
    }
  } catch (e) {
    installDone.value = false
    // WIN-ScoopSetup：scoop 缺失（后端 SCOOP_SETUP_REQUIRED 标记）→ 弹「一键安装 scoop」代装窗，装完自动重试
    // r17-35 修复：installTarget 置空关闭底下的安装弹窗——否则遮罩关掉代装窗后安装弹窗仍挂在后面
    const msg = errText(e)
    if (isWin.value && msg.includes('SCOOP_SETUP_REQUIRED')) {
      pendingInstall.value = { id: s.id, formula: formula ?? null }
      installTarget.value = null
      showScoopSetup.value = true
      installLogs.value = []
      return
    }
    toasts.error(msg)
  }
}

// WIN-ScoopSetup：scoop 代装（用户级免提权；目录可自定义，默认官方 %USERPROFILE%\scoop）
const showScoopSetup = ref(false)
const scoopDir = ref('')
const scoopGitee = ref(false)
const scoopInstalling = ref(false)
const pendingInstall = ref<{ id: string; formula: string | null } | null>(null)
async function runScoopSetup() {
  scoopInstalling.value = true
  try {
    await invoke<string>('scoop_setup', { dir: scoopDir.value.trim() || null, gitee: scoopGitee.value })
    toasts.success(t('svc.scoopSetupDone'))
    showScoopSetup.value = false
    const p = pendingInstall.value
    pendingInstall.value = null
    await services.load()
    if (p) {
      const svc = services.byId(p.id)
      if (svc) await startInstall(svc, p.formula ?? undefined)
    }
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    scoopInstalling.value = false
  }
}

// WIN-MANAGED：绿色版程序路径登记（登记后 installed=true，启停走托管 spawn/taskkill）
const managedPaths = ref<Record<string, { path: string; args: string; env?: string }>>({})
// WIN-SVCQC：Windows 服务配置详情（sc qc，懒加载）
const qcDetail = ref<{ startType: string; binaryPath: string; displayName?: string; dependencies: string[]; startAccount: string } | null>(null)
const qcLoading = ref(false)
// WIN-SVCCFG：启动类型切换（写操作走 UAC 提权——非提权会话自动重试）
const qcBusy = ref(false)
const CFG_START_LABELS: Record<string, string> = {
  auto: '自动',
  delayed: '自动（延迟启动）',
  demand: '手动',
  disabled: '已禁用'
}
async function cfgStart(mode: string) {
  if (!mode || !selected.value) return
  const cur = qcDetail.value?.startType ?? ''
  if (cur === CFG_START_LABELS[mode]) return
  if (!(await confirmDialog(t('svc.cfgStartConfirm', { mode: CFG_START_LABELS[mode] ?? mode, name: selected.value.id })))) return
  qcBusy.value = true
  try {
    await invoke<string>('service_config_start', { id: selected.value.id, mode })
    toasts.success(t('svc.cfgStartDone'))
    // 重新拉取配置详情（启动类型已变）
    qcDetail.value = null
    qcLoading.value = true
    try {
      qcDetail.value = await invoke('service_qc_detail', { id: selected.value.id })
    } catch {
      qcDetail.value = null
    } finally {
      qcLoading.value = false
    }
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    qcBusy.value = false
  }
}
// ROADMAP B3（r17-61）：配置文件版本化（快照历史 + 查看 + 回滚）
interface CfgSnap { ts: number; size: number }
const cfgHistOpen = ref(false)
const cfgHistPath = ref('')
const cfgHistBusy = ref(false)
const cfgHistList = ref<CfgSnap[]>([])
const cfgViewTs = ref<number | null>(null)
const cfgViewContent = ref('')
async function openCfgHist(path: string) {
  cfgHistPath.value = path
  cfgViewTs.value = null
  cfgViewContent.value = ''
  cfgHistOpen.value = true
  await loadCfgHist()
}
async function loadCfgHist() {
  cfgHistBusy.value = true
  try {
    cfgHistList.value = await invoke<CfgSnap[]>('cfg_snapshots_list', { path: cfgHistPath.value })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    cfgHistBusy.value = false
  }
}
async function viewSnap(ts: number) {
  try {
    cfgViewContent.value = await invoke<string>('cfg_snapshot_read', { path: cfgHistPath.value, ts })
    cfgViewTs.value = ts
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function restoreSnap(ts: number) {
  if (!(await confirmDialog(t('cfg.restoreConfirm', { path: cfgHistPath.value })))) return
  try {
    const out = await invoke<string>('cfg_snapshot_restore', { path: cfgHistPath.value, ts })
    toasts.success(out)
    await loadCfgHist()
    cfgViewTs.value = null
    cfgViewContent.value = ''
  } catch (e) {
    toasts.error(errText(e))
  }
}
// ROADMAP A1（r17-60）：服务诊断面板
interface DiagPort { port: number; listening: boolean; owner: string; pid: number }
interface DiagEvent { timeMs: number; action: string; source: string; ok: boolean }
interface DiagReport {
  service: string
  installed: boolean
  running: boolean
  scmState: string | null
  ports: DiagPort[]
  logPath: string
  logTail: string
  managedPid: { pid: number; image: string; startedAt: number; alive: boolean } | null
  orphanManaged: boolean
  events: DiagEvent[]
  suggestions: string[]
}
const diagOpen = ref(false)
const diagBusy = ref(false)
const diagReport = ref<DiagReport | null>(null)
const diagService = ref('')
async function openDiagnose(s: ServiceInfo) {
  diagService.value = s.id
  diagOpen.value = true
  diagBusy.value = true
  diagReport.value = null
  try {
    diagReport.value = await invoke<DiagReport>('service_diagnose', { id: s.id })
  } catch (e) {
    toasts.error(errText(e))
    diagOpen.value = false
  } finally {
    diagBusy.value = false
  }
}
const managedDraft = ref({ path: '', args: '', env: '' })
const managedSaving = ref(false)
// r17-42：scoop 登记建议（完整安装 + 启动表命中 → 真实 exe 路径与参数预填）
const scoopSuggestion = ref<{ path: string; args: string; env: string } | null>(null)
// r17-43：自定义覆盖字段占位按当前服务生成（端口提示现有值；目录提示 scoop 真实路径）
const overrideCtx = computed(() => {
  const s = selected.value
  if (!s) return undefined
  let scoopDir: string | undefined
  const p = scoopSuggestion.value?.path
  if (p) scoopDir = p.slice(0, Math.max(p.lastIndexOf('\\'), p.lastIndexOf('/')))
  return {
    ports: s.ports,
    configs: s.configs.map((c) => c.path),
    logs: s.logs.map((l) => l.path),
    scoopDir
  }
})
// r17-43：服务 Web 控制台默认凭据（minio 官方默认；与托管启动注入的环境变量一致）
const defaultCreds = computed(() => {
  const map: Record<string, [string, string]> = { minio: ['minioadmin', 'minioadmin'] }
  return selected.value ? map[selected.value.id] ?? null : null
})
function applyManagedDraft(id: string) {
  const reg = managedPaths.value[id]
  if (reg) {
    managedDraft.value = { path: reg.path, args: reg.args, env: reg.env ?? '' }
  } else if (scoopSuggestion.value) {
    managedDraft.value = {
      path: scoopSuggestion.value.path,
      args: scoopSuggestion.value.args,
      env: scoopSuggestion.value.env ?? ''
    }
  } else {
    managedDraft.value = { path: '', args: '', env: '' }
  }
}
async function loadManagedPaths() {
  if (!isWin.value) return
  try {
    managedPaths.value = await invoke<Record<string, { path: string; args: string; env?: string }>>('custom_paths_list')
  } catch {
    managedPaths.value = {}
  }
  applyManagedDraft(selected.value?.id ?? '')
}
// r17-42：切换服务时登记卡按服务重置（原草稿跨选择保留——用户看到 redis 配置串台）
watch(
  () => selected.value?.id,
  async (id) => {
    scoopSuggestion.value = null
    if (isWin.value && id) {
      try {
        scoopSuggestion.value = await invoke<{ path: string; args: string; env: string } | null>('scoop_launch_suggestion', { id })
      } catch {
        /* 探测失败静默 */
      }
    }
    applyManagedDraft(id ?? '')
  },
  { immediate: true }
)
async function saveManagedPath(s: ServiceInfo) {
  managedSaving.value = true
  try {
    await invoke<string>('custom_path_set', { id: s.id, path: managedDraft.value.path, args: managedDraft.value.args, env: managedDraft.value.env })
    toasts.success(t('svc.managedSaved'))
    managedDraft.value = { path: '', args: '', env: '' }
    await loadManagedPaths()
    await services.load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    managedSaving.value = false
  }
}
let initialApplied = false
watch(
  () => services.groups,
  () => {
    if (initialApplied || !services.groups.length) return
    initialApplied = true
    const qsvc = route.query.svc
    if (typeof qsvc === 'string' && services.byId(qsvc)) {
      selectedId.value = qsvc
    } else if (!selectedId.value && services.flat.length) {
      selectedId.value = services.flat[0].id
    }
  },
  { immediate: true }
)

onMounted(() => {
  loadManagedPaths()
  // 安装进度事件
  listen('install://progress', (payload) => {
    const p = payload as InstallProgress
    if (installTarget.value && p.id === installTarget.value.id) {
      if (p.line) installLogs.value.push(p.line)
      installDone.value = p.done ? p.ok : installDone.value
    }
  })
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.services') }}</h1>
    <span class="spacer"></span>
    <span class="sub">{{ services.flat.length }} · {{ t('dash.runningServices') }} {{ services.runningCount }}</span>
    <button class="btn sm" :disabled="services.loading" @click="services.load()">
      <span v-if="services.loading" class="spin"></span>
      {{ t('common.refresh') }}
    </button>
    <button class="btn sm" @click="services.refreshVersions()">{{ t('svc.version') }} ↻</button>
  </div>

  <div style="display: grid; grid-template-columns: 272px 1fr; gap: 22px; align-items: start">
    <div class="svc-list">
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input class="input" :placeholder="t('common.search')" v-model="searchQuery" style="flex: 1; min-width: 0" />
        <select class="input" v-model="statusFilter" style="width: 110px">
          <option value="all">{{ t('svc.filterAll') }}</option>
          <option value="running">{{ t('svc.filterRunning') }}</option>
          <option value="stopped">{{ t('svc.filterStopped') }}</option>
        </select>
        <button
          class="btn sm"
          style="flex: none"
          :class="selectMode ? 'primary' : ''"
          @click="toggleSelectMode"
        >
          {{ selectMode ? t('common.cancel') : t('svc.batchMode') }}
        </button>
      </div>
      <div
        v-if="selectMode && selectedIds.size"
        style="
          position: fixed;
          bottom: 18px;
          left: 268px;
          z-index: 30;
          display: flex;
          gap: 8px;
          align-items: center;
          padding: 9px 12px;
          background: var(--panel);
          border: 1px solid var(--border);
          border-radius: 12px;
          box-shadow: var(--shadow-md);
        "
      >
        <span class="muted" style="font-size: 12px">{{ selectedIds.size }}</span>
        <button class="btn sm" :disabled="batchBusy" @click="pickAll">{{ t('svc.selectAll') }}</button>
        <button class="btn sm" :disabled="batchBusy" @click="pickInvert">{{ t('svc.selectInvert') }}</button>
        <button class="btn sm primary" :disabled="batchBusy" @click="batchAction('start')">
          {{ t('dash.groupStartAll') }}
        </button>
        <button class="btn sm" :disabled="batchBusy" @click="batchAction('stop')">
          {{ t('dash.groupStopAll') }}
        </button>
        <button class="btn sm" @click="toggleSelectMode">{{ t('common.cancel') }}</button>
      </div>
      <div
        v-if="services.loading && !services.groups.length"
        style="display: flex; flex-direction: column; gap: 10px"
      >
        <div v-for="i in 8" :key="i" class="skeleton" style="height: 44px"></div>
      </div>
      <div v-if="!filteredGroups.length" class="empty" style="font-size: 12px; padding: 18px 8px">
        {{ searchQuery ? t('svc.noMatch') : t('svc.noneVisible') }}
        <div v-if="!searchQuery" style="margin-top: 6px">
          <router-link to="/settings">{{ t('settings.visibility') }} →</router-link>
        </div>
      </div>
      <div v-for="g in filteredGroups" :key="g.key" class="svc-group">
        <div class="group-title" style="cursor: pointer" @click="toggleSvcGroup(g.key)">
          <span style="font-size: 10px; color: var(--text-3); margin-right: 3px">{{ collapsedSvcGroups.has(g.key) ? '▸' : '▾' }}</span>
          {{ groupKey(g.key) }}
          <span class="muted" style="font-size: 10px; margin-left: auto">{{ g.services.filter((s) => isVisible(s.id)).length }}</span>
        </div>
        <template v-if="!collapsedSvcGroups.has(g.key)">
        <button
          v-for="s in g.services"
          :key="s.id"
          class="svc-item"
          :class="{ active: !selectMode && s.id === selectedId, dragging: dragSvcId === s.id, over: dragOverSvcId === s.id && dragSvcId !== s.id }"
          draggable="true"
          @click="selectMode ? pickClick(s, $event) : (selectedId = s.id)"
          @contextmenu="svcMenu($event, s)"
          @dragstart="onSvcDragStart(s, $event)"
          @dragover.prevent="onSvcDragOver(s)"
          @drop.prevent="onSvcDrop(s)"
          @dragend="dragSvcId = ''; dragOverSvcId = ''"
        >
          <input
            v-if="selectMode"
            type="checkbox"
            :checked="selectedIds.has(s.id)"
            @click.stop
            @change="togglePick(s.id)"
          />
          <ServiceIcon :id="s.id" :size="24" />
          <span class="name">{{ s.id }}</span>
          <span
            v-if="noteOf(s.id)"
            class="svc-note-mark"
            :title="noteOf(s.id)"
          >📝</span>
          <span
            v-if="groupsOf(s.id).length"
            class="tag svc-group-mark"
            :title="t('svc.inGroups') + ': ' + groupsOf(s.id).join('、')"
          >{{ groupsOf(s.id)[0] }}<template v-if="groupsOf(s.id).length > 1">+{{ groupsOf(s.id).length - 1 }}</template></span>
          <span
            v-if="procStats.get(s.id)"
            class="tag mono"
            :title="t('svc.procTag')"
            style="font-size: 9.5px; padding: 0 5px"
          >⚙{{ procStats.get(s.id)!.cpu }}%</span>
          <span class="dot" :class="statusOf(s).cls"></span>
          <span class="meta">{{ s.version ?? '' }}</span>
        </button>
      </template>
      </div>
    </div>

    <div
      style="position: sticky; top: 0; align-self: start; max-height: calc(100vh - 120px); overflow-y: auto"
    >
    <div class="card" v-if="!selected">
      <div class="empty">{{ t('common.loading') }}</div>
    </div>
    <div class="card" v-if="selected">
      <div class="detail-head">
        <h2>
          <span class="dot" :class="statusOf(selected).cls"></span>
          {{ selected.id }}
        </h2>
        <span class="tag" :class="statusOf(selected).cls">{{ t(statusOf(selected).key) }}</span>
        <span v-if="selected.version" class="tag info">v{{ selected.version }}</span>
        <span v-if="selected.brewName" class="tag mono">{{ selected.brewName }}</span>
        <span v-if="isWatchdog(selected.id)" class="tag" :title="t('svc.watchdogOn')">🛡</span>
        <button class="btn sm" style="margin-left: auto" :title="t('svc.copyDiagHint')" @click="copyDiag">⧉ {{ t('svc.copyDiag') }}</button>
        <span
          v-if="procStats.get(selected.id)"
          class="tag mono"
          :title="t('svc.procTag')"
          style="font-size: 10.5px"
        >⚙ {{ procStats.get(selected.id)!.cpu }}% · {{ procStats.get(selected.id)!.memMb }} MB</span>
        <span style="flex: 1"></span>

        <button v-if="selected.webUrl && selected.running" class="btn sm" @click="openWeb(selected)">
          🌐 {{ t('svc.openWeb') }}
        </button>
        <button v-if="isWin || services.brewAvailable" class="btn sm" :disabled="diagBusy" @click="openDiagnose(selected)">
          🩺 {{ t('diag.title') }}
        </button>
        <div class="btn-group" v-if="selected.kind === 'service' && (services.brewAvailable || isWin)">
          <template v-if="selected.installed">
            <button class="btn primary sm" :disabled="services.busy[selected.id] || selected.running" @click="act(selected, 'start')">
              {{ t('svc.start') }}
            </button>
            <button class="btn sm" :disabled="services.busy[selected.id] || !selected.running" @click="act(selected, 'stop')">
              {{ t('svc.stop') }}
            </button>
            <button class="btn sm" :disabled="services.busy[selected.id] || !selected.running" @click="act(selected, 'restart')">
              {{ t('svc.restart') }}
            </button>
          </template>
          <template v-else>
            <button class="btn primary sm" @click="startInstall(selected)">
              {{ t('svc.install') }} {{ selected.brewName }}
            </button>
          </template>
        </div>
      </div>

      <div v-if="!selected.installed && selected.kind === 'service'" class="muted" style="margin-bottom: 12px">
        {{ isWin ? t('svc.notInstalledHintWin') : t('svc.notInstalledHint') }}
      </div>
      <div v-if="selected.kind === 'runtime'" class="muted" style="margin-bottom: 12px">
        {{ t('svc.runtimeHint') }}
      </div>

      <div class="tabs">
        <button class="tab" :class="{ active: tab === 'info' }" @click="tab = 'info'">{{ t('svc.info') }}</button>
        <button v-if="selected.id === 'redis'" class="tab" :class="{ active: tab === 'redis' }" @click="tab = 'redis'">
          {{ t('svc.redisBrowser') }}
        </button>
        <button v-if="['minio', 'rustfs'].includes(selected.id)" class="tab" :class="{ active: tab === 's3' }" @click="tab = 's3'">
          {{ t('svc.objectBrowser') }}
        </button>
        <button v-if="selected.id === 'mongodb'" class="tab" :class="{ active: tab === 'mongo' }" @click="tab = 'mongo'">
          {{ t('svc.mongoBrowser') }}
        </button>
        <button v-if="selected.id === 'php' && !isWin" class="tab" :class="{ active: tab === 'ext' }" @click="tab = 'ext'">
          {{ t('svc.extensions') }}
        </button>
        <button v-if="['mysql', 'mariadb', 'postgresql'].includes(selected.id)" class="tab" :class="{ active: tab === 'db' }" @click="tab = 'db'">
          {{ t('svc.databases') }}
        </button>
        <button v-if="selected.kind === 'service' || selected.binaries.length" class="tab" :class="{ active: tab === 'versions' }" @click="tab = 'versions'">
          {{ t('svc.versions') }}
        </button>
        <button class="tab" :class="{ active: tab === 'custom' }" @click="tab = 'custom'; loadCustom(selected)">
          {{ t('svc.customTab') }}
        </button>
        <!-- FB：无配置/日志（python、java 等 runtime）不再渲染空 tab -->
        <button v-if="selected.configs.length" class="tab" :class="{ active: tab === 'configs' }" @click="tab = 'configs'">
          {{ t('svc.configs') }} ({{ selected.configs.length }})
        </button>
        <button v-if="selected.logs.length" class="tab" :class="{ active: tab === 'logs' }" @click="tab = 'logs'">
          {{ t('svc.logs') }} ({{ selected.logs.length }})
        </button>
      </div>

      <!-- 信息 -->
      <div v-if="tab === 'info'" class="info-grid">
        <div class="kv"><span class="k">{{ t('svc.version') }}</span><span class="v mono">{{ selected.version ?? t('common.none') }}</span></div>
        <div class="kv"><span class="k">{{ t('svc.brewName') }}</span><span class="v mono">{{ selected.brewName ?? '—' }}</span></div>
        <div class="kv"><span class="k">{{ t('svc.ports') }}</span><span class="v mono">
          <template v-if="displayPorts.length">
            <span v-for="p in displayPorts" :key="p" class="tag mono" style="margin-right: 6px; font-size: 10.5px; cursor: pointer"
              :class="selected.listeningPorts.includes(p) ? 'ok' : ''"
              :title="t('svc.portCopy')"
              @click="copy(String(p))">
              {{ p }}{{ selected.listeningPorts.includes(p) ? ' ●' : '' }}
              <span v-if="isCustomPort(p)" style="color: var(--accent)"> ★</span>
            </span>
            <!-- FB：配置文件解析端口与 catalog 静态候选不一致时给出来源标注 -->
            <span v-if="selected.configPorts?.length" class="muted" style="font-size: 10px; margin-left: 4px">
              {{ t('svc.portsFromConfig') }}
            </span>
          </template>
          <template v-else>—</template>
          <button
            v-if="portEditSupported"
            class="btn sm"
            style="margin-left: 6px"
            :title="t('svc.portEditTitle')"
            @click="openPortEdit"
          >✎</button>
        </span></div>
        <div class="kv"><span class="k">{{ t('svc.binaries') }}</span><span class="v mono">
          <template v-if="selected.binaries.length">
            <div v-for="b in selected.binaries" :key="b">{{ b }}</div>
          </template>
          <template v-else>—</template>
        </span></div>
        <!-- r17-43：控制台默认凭据（minio 等；与托管启动注入的环境变量一致，点复制） -->
        <div class="kv" v-if="defaultCreds"><span class="k">{{ t('svc.consoleCreds') }}</span><span class="v mono">
          <span
            class="tag mono"
            style="margin-right: 6px; font-size: 10.5px; cursor: pointer"
            :title="t('svc.portCopy')"
            @click="copy(String(defaultCreds![0]))"
          >{{ t('svc.credsUser') }}: {{ defaultCreds![0] }} ⧉</span>
          <span
            class="tag mono"
            style="font-size: 10.5px; cursor: pointer"
            :title="t('svc.portCopy')"
            @click="copy(String(defaultCreds![1]))"
          >{{ t('svc.credsPass') }}: {{ defaultCreds![1] }} ⧉</span>
          <span class="muted" style="font-size: 10.5px; margin-left: 4px">{{ t('svc.credsHint') }}</span>
        </span></div>
        <!-- WIN-SVCQC：Windows 服务配置详情（sc qc，懒加载；SCM/托管已装才有） -->
        <template v-if="isWin && selected.kind === 'service'">
          <div class="kv"><span class="k">{{ t('svc.qcStartType') }}</span><span class="v mono" style="display: inline-flex; gap: 6px; align-items: center">
            <span>{{ qcDetail?.startType ?? (qcLoading ? t('common.loading') : '—') }}</span>
            <select
              v-if="qcDetail && !qcBusy"
              class="input"
              style="width: auto; font-size: 11px; padding: 1px 4px"
              :title="t('svc.cfgStartHint')"
              @change="cfgStart(($event.target as HTMLSelectElement).value)"
            >
              <option value="" selected>{{ t('svc.cfgStartChange') }}</option>
              <option value="auto">{{ t('svc.cfgAuto') }}</option>
              <option value="delayed">{{ t('svc.cfgDelayed') }}</option>
              <option value="demand">{{ t('svc.cfgDemand') }}</option>
              <option value="disabled">{{ t('svc.cfgDisabled') }}</option>
            </select>
            <span v-if="qcBusy" class="spin"></span>
          </span></div>
          <div class="kv"><span class="k">{{ t('svc.qcBinPath') }}</span><span class="v mono" style="user-select: text; word-break: break-all">{{ qcDetail?.binaryPath ?? '—' }}</span></div>
          <div class="kv"><span class="k">{{ t('svc.qcAccount') }}</span><span class="v mono">{{ qcDetail?.startAccount ?? '—' }}</span></div>
          <div class="kv"><span class="k">{{ t('svc.qcDeps') }}</span><span class="v mono">
            <template v-if="qcDetail?.dependencies?.length">
              <span v-for="dep in qcDetail.dependencies" :key="dep" class="tag mono" style="margin-right: 6px; font-size: 10.5px">{{ dep }}</span>
            </template>
            <template v-else>—</template>
          </span></div>
        </template>

        <!-- 探活 -->
        <div class="kv" v-if="selected.ports.length" style="grid-column: 1 / -1">
          <span class="k">{{ t('svc.probe') }}</span>
          <span class="v">
            <span v-for="p in selected.ports" :key="p" class="tag mono"
              :class="probeMap[p] ? (probeMap[p].ok ? 'ok' : 'err') : ''"
              style="margin-right: 6px; font-size: 10.5px">
              <template v-if="probeMap[p]">
                :{{ p }} {{ probeMap[p].ok ? '✓' : '✕' }}
                <template v-if="probeMap[p].ok">{{ probeMap[p].latencyMs }}ms<template v-if="probeMap[p].status"> · HTTP {{ probeMap[p].status }}</template><template v-if="selected.portProcesses.find((pp) => pp.port === p)"> · {{ selected.portProcesses.find((pp) => pp.port === p)?.process }}</template></template>
                <template v-else-if="selected.portProcesses.find((pp) => pp.port === p)"> · {{ selected.portProcesses.find((pp) => pp.port === p)?.process }}</template>
                <template v-else>{{ t('svc.probeFail') }}</template>
              </template>
              <template v-else>:{{ p }} —</template>
            </span>
            <button class="btn sm" style="margin-left: 4px" :disabled="probing" @click="probeAll()">
              <span v-if="probing" class="spin"></span>
              {{ t('svc.probe') }}
            </button>
          </span>
        </div>

        <!-- 健康历史：每轮轮询的 running 采样（最新在右） -->
        <div class="kv" v-if="healthSamples(selected.id).length >= 2" style="grid-column: 1 / -1">
          <span class="k">{{ t('svc.healthHistory') }}</span>
          <span class="v" style="display: flex; align-items: center; gap: 8px">
            <span class="health-strip">
              <span
                v-for="(ok, i) in healthSamples(selected.id)"
                :key="i"
                class="health-cell"
                :class="ok ? 'up' : 'down'"
                :title="healthCellTitle(selected.id, i, ok)"
              ></span>
            </span>
            <span class="muted" style="font-size: 10.5px">
              {{ healthSamples(selected.id).length }} × 30s（≈{{ Math.round((healthSamples(selected.id).length * 30) / 60) }} 分钟）
            </span>
            <button class="btn sm" style="font-size: 10px; padding: 1px 6px" :title="t('svc.healthExport')" @click="exportHealthCsv(selected.id)">⤓</button>
          </span>
        </div>

        <!-- 所属启动组管理 -->
        <div class="kv" style="grid-column: 1 / -1">
          <span class="k">{{ t('svc.inGroups') }}</span>
          <span class="v" style="display: flex; align-items: center; gap: 6px; flex-wrap: wrap">
            <template v-if="groupsOf(selected.id).length">
              <span
                v-for="gname in groupsOf(selected.id)"
                :key="gname"
                class="tag"
                style="font-size: 10.5px; display: inline-flex; align-items: center; gap: 4px"
              >
                {{ gname }}
                <button
                  style="border: none; background: none; cursor: pointer; color: var(--text-3); padding: 0 2px; font-size: 11px"
                  :title="t('svc.leaveGroup')"
                  @click="leaveGroup(selected.id, gname)"
                >✕</button>
              </span>
            </template>
            <span v-else class="muted" style="font-size: 11.5px">{{ t('svc.noGroups') }}</span>
            <select
              v-if="joinableGroups(selected.id).length"
              class="input"
              style="width: auto; font-size: 11.5px; padding: 2px 6px"
              @change="joinGroup(selected.id, ($event.target as HTMLSelectElement).value); ($event.target as HTMLSelectElement).value = ''"
            >
              <option value="">+ {{ t('svc.joinGroup') }}</option>
              <option v-for="g in joinableGroups(selected.id)" :key="g.id" :value="g.id">{{ g.name }}</option>
            </select>
          </span>
        </div>

        <!-- 服务备注 -->
        <div class="kv" style="grid-column: 1 / -1">
          <span class="k">{{ t('svc.note') }}</span>
          <span class="v" style="display: flex; flex-direction: column; gap: 6px">
            <textarea
              v-model="svcNote"
              class="input mono"
              rows="2"
              style="width: 100%; font-size: 12px; resize: vertical"
              :placeholder="t('svc.notePh')"
            ></textarea>
            <span>
              <button class="btn sm" :disabled="svcNote.trim() === (settings.settings.serviceNotes?.[selected.id] ?? '')" @click="saveNote(selected)">
                {{ t('common.save') }}
              </button>
            </span>
          </span>
        </div>

        <!-- 资源占用 -->
        <div class="kv" v-if="selected.running" style="grid-column: 1 / -1">
          <span class="k">{{ t('svc.resources') }}</span>
          <span class="v mono">
            <template v-if="resLoading"><span class="spin"></span></template>
            <template v-else-if="resources && resources.pids.length">
              CPU {{ resources.cpu.toFixed(1) }}% · {{ resources.memMb.toFixed(1) }} MB
              <span v-if="resources.uptimeText" style="margin-left: 6px">⏱ {{ resources.uptimeText }}</span>
              <span class="muted" style="font-size: 10.5px; margin-left: 6px">PID {{ resources.pids.join(', ') }}</span>
            </template>
            <template v-else-if="resources">{{ t('svc.resourcesEmpty') }}</template>
            <span v-else class="muted">{{ t('svc.resourcesEmpty') }}</span>

            <button class="btn sm" style="margin-left: 8px" @click="loadResources(selected.id)">
              {{ t('common.refresh') }}
            </button>
            <button class="btn sm" :disabled="resExporting" :title="t('svc.resExport')" @click="exportResCsv">⤓</button>
            <Sparkline
              v-if="resHistory.length >= 2"
              :values="resHistory"
              :max="100"
              :height="22"
              color="var(--accent-2)"
            />
          </span>
        </div>

        <!-- 进程详情（F14） -->
        <div class="kv" v-if="selected.running" style="grid-column: 1 / -1; align-items: start">
          <span class="k">{{ t('svc.procDetail') }}</span>
          <span class="v" style="display: block">
            <template v-if="procLoading"><span class="spin"></span></template>
            <template v-else-if="procDetail.length">
              <div v-for="pd in procDetail" :key="pd.pid" class="mono" style="font-size: 10.5px; margin-bottom: 3px; word-break: break-all">
                <b>#{{ pd.pid }}</b> · {{ t('svc.openFiles') }} {{ pd.openFiles }}
                <div class="muted" style="font-size: 10px">{{ pd.command || '—' }}</div>
              </div>
            </template>
            <span v-else class="muted">—</span>
            <button class="btn sm" style="margin-left: 6px" @click="loadProcDetail(selected.id)">
              {{ t('common.refresh') }}
            </button>
          </span>
        </div>

        <!-- 最近动态（M125）：events.json 按当前服务过滤 -->
        <div class="kv" style="grid-column: 1 / -1; align-items: start">
          <span class="k">{{ t('svc.recentEvents') }}</span>
          <span class="v" style="display: block">
            <div v-if="!svcEvents.length" class="muted" style="font-size: 11.5px">{{ t('svc.noEvents') }}</div>
            <div v-for="e in svcEvents" :key="e.timestampMs" style="display: flex; align-items: center; gap: 8px; padding: 3px 0; font-size: 12px">
              <span class="mono muted" style="flex-shrink: 0">{{ fmtEvtTime(e.timestampMs) }}</span>
              <span class="tag" :class="e.ok ? 'ok' : 'err'" style="font-size: 9px; padding: 1px 6px">{{ e.ok ? '✓' : '✕' }}</span>
              <span style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{{ e.action }}</span>
            </div>
          </span>
        </div>
      </div>

      <!-- 版本列表 -->
      <div v-else-if="tab === 'versions'">
        <p class="muted" style="font-size: 12px; margin-bottom: 10px">{{ t('svc.switchHint') }}</p>
        <div v-if="selected?.brewName && selected?.installed" style="display: flex; justify-content: flex-end; margin-bottom: 10px">
          <button class="btn sm" :disabled="upgrading" @click="upgradeSelected">
            <span v-if="upgrading" class="spin"></span>⬆ {{ t('svc.upgrade') }}
          </button>
        </div>
        <div v-if="versionsLoading" class="empty"><span class="spin"></span> {{ t('common.loading') }}</div>
        <table v-else-if="versions.length" class="table">
          <thead>
            <tr>
              <th>Formula</th>
              <th style="width: 110px">{{ t('svc.version') }}</th>
              <th style="width: 100px">{{ t('svc.statusCol') }}</th>
              <th style="width: 190px; text-align: right"></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="v in versions" :key="v.formula">
              <td class="mono">{{ v.formula }}</td>
              <td class="mono">{{ v.version ?? '—' }}</td>
              <td>
                <span v-if="v.running" class="tag ok">{{ t('svc.current') }}</span>
                <span v-else-if="v.installed" class="tag info">{{ t('status.installed') }}</span>
                <span v-else class="tag">{{ t('status.notInstalled') }}</span>
              </td>
              <td style="text-align: right">
                <button v-if="!v.installed" class="btn sm primary" @click="selected && startInstall(selected, v.formula)">
                  {{ t('svc.install') }}
                </button>
                <button v-else-if="!v.running" class="btn sm" @click="setDefault(v.formula)">
                  {{ t('svc.setDefault') }}
                </button>
              </td>
            </tr>
          </tbody>
        </table>
        <div v-else class="empty">{{ t('common.none') }}</div>
      </div>

      <!-- 配置 -->
      <div v-else-if="tab === 'configs'">
        <div v-if="['nginx', 'mysql', 'mariadb'].includes(selected.id)" style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
          <button class="btn sm" :disabled="cfgCheckBusy" @click="cfgCheck">
            <span v-if="cfgCheckBusy" class="spin"></span>
            ✓ {{ t('svc.cfgCheck') }}
          </button>
          <span v-if="cfgCheckOk !== null" class="tag" :class="cfgCheckOk ? 'ok' : 'danger'" style="font-size: 10px">{{ cfgCheckOk ? t('svc.cfgOk') : t('svc.cfgBad') }}</span>
        </div>
        <div v-if="cfgCheckOut" class="log-box mono" style="padding: 8px 10px; font-size: 11px; margin-bottom: 10px; white-space: pre-wrap; word-break: break-all; max-height: 160px; overflow: auto">{{ cfgCheckOut }}</div>
        <div
          v-if="selected.brewName && selected.installed"
          class="path-row"
          style="cursor: pointer"
          :title="t('svc.cellarHint')"
          @click="brewPrefixReveal(selected)"
        >
          <span>📦</span>
          <span class="path mono">{{ brewPrefixes[selected.id] || `${t('svc.cellarOf')} ${selected.brewName}…` }}</span>
          <button class="btn sm" style="font-size: 10px" @click.stop="copyBrewPrefix(selected)">{{ t('common.copy') }}</button>
          <button class="btn sm" @click.stop="brewPrefixReveal(selected)">{{ t('svc.reveal') }}</button>
        </div>
        <div v-if="!selected.configs.length" class="empty">{{ t('svc.noConfig') }}</div>
        <div v-for="c in selected.configs" :key="c.path" class="path-row" :class="{ 'path-missing': c.exists === false }">
          <span>{{ c.isDir ? '📁' : '📄' }}</span>
          <span class="path mono">{{ c.path }}</span>
          <span v-if="c.exists === false" class="chip-missing">{{ t('svc.notCreated') }}</span>
          <template v-if="c.exists !== false">
            <button class="btn sm" @click="viewingFile = c.path">{{ t('common.view') }}</button>
            <button class="btn sm" style="font-size: 10px" :title="t('svc.diffToL')" @click="sendToDiff(c.path, 'L')">→L</button>
            <button class="btn sm" style="font-size: 10px" :title="t('svc.diffToR')" @click="sendToDiff(c.path, 'R')">→R</button>
            <button class="btn sm" :title="t('edit.open')" @click="editingFile = c.path">✎</button>
            <button v-if="!isWin" class="btn sm" :title="t('svc.quickLook')" @click="invoke('quick_look', { path: c.path }).catch((e) => toasts.error(String(e)))">
              👁
            </button>
            <button class="btn sm" @click="invoke('open_text', { path: c.path }).catch((e) => toasts.error(String(e)))">
              {{ t('common.edit') }}
            </button>
            <button class="btn sm" :title="t('common.copyPath')" @click="invoke('copy_text', { text: c.path }).then(() => toasts.success(t('common.copied'))).catch((e) => toasts.error(String(e)))">
              ⧉
            </button>
            <button class="btn sm" @click="invoke('reveal_path', { path: c.path }).catch((e) => toasts.error(String(e)))">
              {{ t('svc.reveal') }}
            </button>
            <button v-if="isWin" class="btn sm" :title="t('cfg.histTitle')" @click="openCfgHist(c.path)">⏱</button>
          </template>
        </div>
      </div>

      <!-- 日志 -->
      <div v-else-if="tab === 'logs'">
        <div v-if="!selected.logs.length" class="empty">{{ t('svc.noLogs') }}</div>
        <template v-else>
          <div class="path-row">
            <span>📜</span>
            <select v-model="logPath" class="input" style="flex: 1">
              <option v-for="l in selected?.logs ?? []" :key="l.path" :value="l.path">
                {{ l.path }}{{ l.exists === false ? ` (${t('svc.notCreated')})` : '' }}
              </option>
            </select>
            <label class="muted" style="display: flex; align-items: center; gap: 5px; font-size: 11.5px">
              <input type="checkbox" v-model="logAuto" @change="setLogAuto(logAuto)" /> {{ t('svc.auto') }}
            </label>
            <button class="btn sm" :disabled="logLoading" @click="refreshLog">
              <span v-if="logLoading" class="spin"></span>
              {{ t('svc.refreshLog') }}
            </button>
            <button class="btn sm" :title="t('common.view')" @click="viewingFile = logPath">
              {{ t('common.view') }}
            </button>
            <button v-if="!isWin" class="btn sm" :title="t('svc.quickLook')" @click="invoke('quick_look', { path: logPath }).catch((e) => toasts.error(String(e)))">
              👁
            </button>
            <button class="btn sm" @click="invoke('reveal_path', { path: logPath }).catch((e) => toasts.error(String(e)))">
              {{ t('svc.reveal') }}
            </button>
            <button class="btn sm" @click="invoke('open_text', { path: logPath }).catch((e) => toasts.error(String(e)))">
              {{ t('common.open') }}
            </button>
            <button class="btn sm" :title="t('svc.exportLogHint')" @click="exportLog">
              ⬇
            </button>
            <button class="btn sm" :title="t('svc.clearLogHint')" :disabled="!logContent" @click="clearLog">🧹</button>
          </div>
          <div ref="logBoxEl" class="log-box" style="max-height: 420px; overflow-y: auto">
            <div v-if="!logContent" style="opacity: 0.5"> </div>
            <div v-for="(line, li) in logContentLines" :key="li" class="mono" :style="logLineClass(line)" style="white-space: pre-wrap; word-break: break-all; line-height: 1.5">{{ line || ' ' }}</div>
          </div>
          <label class="muted" style="display: flex; align-items: center; gap: 5px; font-size: 11px; margin-top: 6px">
            <input type="checkbox" v-model="logAutoScroll" @change="onLogAutoScroll" /> {{ t('svc.logAutoScroll') }}
          </label>
          <div class="muted" style="font-size: 11px; margin-top: 6px">
            {{ t('svc.logTail', { n: 300 }) }}
          </div>
        </template>
      </div>

      <!-- Redis 键值浏览 -->
      <div v-else-if="tab === 'redis'">
        <RedisBrowser :initial-port="preferredPort" />
      </div>

      <!-- PHP 扩展管理 -->
      <div v-else-if="tab === 'ext'">
        <PhpExtensions />
      </div>

      <!-- S3 对象浏览器（B2，minio/rustfs 共用） -->
      <div v-else-if="tab === 's3'">
        <ObjectBrowser :initial-port="preferredPort" />
      </div>

      <!-- MongoDB 浏览器（B3） -->
      <div v-else-if="tab === 'mongo'">
        <MongoBrowser :initial-port="preferredPort" />
      </div>

      <!-- 数据库管理 -->
      <div v-else-if="tab === 'db'">
        <Databases :service-id="selected.id" :port="preferredPort" />
      </div>

      <!-- 自定义覆盖（按服务 schema 渲染字段） -->
      <div v-else-if="tab === 'custom'">
        <!-- WIN-MANAGED（r17-42 移入自定义页）：绿色版程序路径登记（登记后 installed=true，启停走托管）；
             scoop 完整安装且启动表命中时预填真实 exe 路径与参数 -->
        <div v-if="isWin && selected.kind === 'service'" class="card" style="margin-bottom: 14px; padding: 10px 14px">
          <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
            <span class="muted" style="font-size: 12px">{{ t('svc.managedPath') }}</span>
            <span v-if="managedPaths[selected.id]" class="tag ok mono" style="font-size: 10.5px">{{ managedPaths[selected.id].path }}</span>
            <span style="flex: 1"></span>
            <button v-if="managedPaths[selected.id]" class="btn sm danger" style="font-size: 10.5px" :disabled="managedSaving" @click="managedDraft.path = ''; managedDraft.args = ''; managedDraft.env = ''; saveManagedPath(selected)">
              {{ t('svc.managedClear') }}
            </button>
          </div>
          <div style="display: flex; gap: 8px; margin-top: 8px">
            <input
              v-model="managedDraft.path"
              class="input mono"
              style="flex: 1; min-width: 0"
              :placeholder="scoopSuggestion?.path || managedPaths[selected.id]?.path || t('svc.managedPathPh')"
            />
            <button class="btn sm primary" :disabled="managedSaving || !managedDraft.path.trim()" @click="saveManagedPath(selected)">
              <span v-if="managedSaving" class="spin"></span>
              {{ t('common.save') }}
            </button>
          </div>
          <div style="display: flex; gap: 8px; margin-top: 8px">
            <span class="muted" style="font-size: 12px; width: 90px; flex: none">{{ t('svc.managedArgs') }}</span>
            <input
              v-model="managedDraft.args"
              class="input mono"
              style="flex: 1; min-width: 0"
              :placeholder="scoopSuggestion?.args || managedPaths[selected.id]?.args || ''"
            />
          </div>
          <div style="display: flex; gap: 8px; margin-top: 8px">
            <span class="muted" style="font-size: 12px; width: 90px; flex: none">{{ t('svc.managedEnv') }}</span>
            <textarea
              v-model="managedDraft.env"
              class="input mono"
              rows="3"
              spellcheck="false"
              style="flex: 1; min-width: 0; font-size: 11.5px"
              :placeholder="scoopSuggestion?.env || managedPaths[selected.id]?.env || t('svc.managedEnvPh')"
            ></textarea>
          </div>
          <p class="muted" style="font-size: 11px; margin: 6px 0 0">{{ t('svc.managedHint') }}</p>
        </div>
        <p class="muted" style="font-size: 12px; margin-bottom: 12px">{{ t('svc.customHint') }}</p>
        <!-- FB：澄清自定义 tab 端口语义（写配置文件走信息 tab ✎）——用户曾误以为此处改端口会生效 -->
        <p v-if="overrideFields(selected.id).some((f) => f.kind === 'port')" class="muted" style="font-size: 11.5px; margin: -6px 0 12px; color: var(--warn)">
          💡 {{ t('svc.customPortNote') }}
        </p>
        <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 10px">
          <div v-for="f in overrideFields(selected.id, overrideCtx)" :key="f.key">
            <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t(f.labelKey) }}</div>
            <input
              v-model="customFields[f.key]"
              class="input mono"
              style="width: 100%; font-size: 12px"
              :placeholder="f.placeholder"
              @keyup.enter="saveCustom(selected)"
            />
          </div>
        </div>
        <div style="margin-top: 12px; display: flex; gap: 8px; align-items: center">
          <button class="btn sm primary" :disabled="!customDirty" @click="saveCustom(selected)">{{ t('common.save') }}</button>
          <span class="muted" style="font-size: 11px">{{ t('svc.customEffected') }}</span>
        </div>
      </div>

      <!-- M111/r17-40：危险区（卸载，输入 id 确认；win=scoop_uninstall / mac=brew_uninstall） -->
      <div v-if="(selected.brewName || (isWin && selected.installed)) && !selected.running" style="margin-top: 16px; padding-top: 12px; border-top: 1px dashed var(--border)">
        <button class="btn sm danger" :disabled="uninstalling" @click="uninstallService">
          🗑 {{ t('svc.uninstallBtn') }}
        </button>
        <span class="muted" style="font-size: 11px; margin-left: 8px">{{ t('svc.uninstallHint') }}</span>
      </div>
    </div>
  </div>

  </div>

  <!-- ROADMAP B3（r17-61）：配置文件快照历史（查看 + 回滚） -->
  <Modal v-if="cfgHistOpen" :title="t('cfg.histTitleFor', { path: cfgHistPath })" @close="cfgHistOpen = false">
    <div style="display: grid; gap: 12px">
      <div v-if="cfgHistBusy" class="muted" style="font-size: 12px">{{ t('common.loading') }}</div>
      <div v-else-if="!cfgHistList.length" class="empty" style="font-size: 12px">{{ t('cfg.noSnaps') }}</div>
      <template v-else>
        <table class="table mono" style="font-size: 12px">
          <tbody>
            <tr v-for="sn in cfgHistList" :key="sn.ts">
              <td style="white-space: nowrap">{{ new Date(sn.ts).toLocaleString() }}</td>
              <td style="width: 90px">{{ sn.size }} B</td>
              <td style="text-align: right; white-space: nowrap">
                <button class="btn sm" style="font-size: 10px; padding: 1px 8px" @click="viewSnap(sn.ts)">{{ t('common.view') }}</button>
                <button class="btn sm danger" style="font-size: 10px; padding: 1px 8px" @click="restoreSnap(sn.ts)">{{ t('cfg.restore') }}</button>
              </td>
            </tr>
          </tbody>
        </table>
        <div v-if="cfgViewTs != null">
          <div class="muted" style="font-size: 11px; margin-bottom: 6px">
            {{ t('cfg.viewing', { ts: new Date(cfgViewTs).toLocaleString() }) }}
          </div>
          <div class="log-box" style="max-height: 240px; overflow-y: auto">
            <div class="mono" style="white-space: pre-wrap; word-break: break-all; line-height: 1.5">{{ cfgViewContent || ' ' }}</div>
          </div>
        </div>
        <p class="muted" style="font-size: 11px; margin: 0">{{ t('cfg.hint') }}</p>
      </template>
    </div>
  </Modal>

  <!-- ROADMAP A1（r17-60）：服务诊断面板 -->
  <Modal v-if="diagOpen" :title="t('diag.titleFor', { id: diagService })" @close="diagOpen = false">
    <div style="display: grid; gap: 12px">
      <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
        <span class="tag" :class="diagReport?.running ? 'ok' : ''">{{ t(diagReport?.running ? 'status.running' : 'status.stopped') }}</span>
        <span class="tag" :class="diagReport?.installed ? 'ok' : ''">{{ t('svc.installedLabel') }}: {{ diagReport?.installed ? '✓' : '✕' }}</span>
        <span v-if="diagReport?.scmState" class="tag mono">SCM: {{ diagReport.scmState }}</span>
        <span v-if="diagReport?.managedPid" class="tag mono" :title="t('diag.managedPid')">
          {{ t('diag.managedPid') }}: {{ diagReport.managedPid?.pid }} {{ diagReport.managedPid?.alive ? '✓' : '✕' }}
        </span>
        <span style="flex: 1"></span>
        <button class="btn sm" :disabled="diagBusy" @click="openDiagnose(selected!)">↻ {{ t('svc.rerunDiag') }}</button>
      </div>

      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 6px">{{ t('diag.suggestions') }}</div>
        <div style="display: grid; gap: 6px">
          <div
            v-for="(sug, i) in diagReport?.suggestions ?? []"
            :key="i"
            style="border: 1px solid var(--border-soft); border-radius: 9px; padding: 8px 12px; background: var(--panel-2); font-size: 12px"
          >
            💡 {{ sug }}
          </div>
        </div>
      </div>

      <div v-if="diagReport?.ports?.length">
        <div class="muted" style="font-size: 11px; margin-bottom: 6px">{{ t('diag.ports') }}</div>
        <table class="table mono" style="font-size: 12px">
          <tbody>
            <tr v-for="p in diagReport.ports" :key="p.port">
              <td style="width: 90px">:{{ p.port }}</td>
              <td>
                <span class="tag" :class="p.listening ? 'ok' : ''" style="font-size: 10.5px">
                  {{ p.listening ? t('diag.listening') : t('diag.notListening') }}
                </span>
              </td>
              <td style="word-break: break-all">{{ p.owner || '—' }} <span v-if="p.pid" class="muted">pid={{ p.pid }}</span></td>
            </tr>
          </tbody>
        </table>
      </div>

      <div v-if="diagReport?.logPath">
        <div class="muted" style="font-size: 11px; margin-bottom: 6px">
          {{ t('diag.logTail') }} · <span class="mono">{{ diagReport.logPath }}</span>
        </div>
        <div class="log-box" style="max-height: 200px; overflow-y: auto">
          <div class="mono" style="white-space: pre-wrap; word-break: break-all; line-height: 1.5">{{ diagReport.logTail || ' ' }}</div>
        </div>
      </div>

      <div v-if="diagReport?.events?.length">
        <div class="muted" style="font-size: 11px; margin-bottom: 6px">{{ t('diag.recentEvents') }}</div>
        <div style="display: grid; gap: 4px">
          <div v-for="(ev, i) in diagReport.events" :key="i" class="mono" style="font-size: 11.5px">
            {{ ev.action }} · {{ ev.source }} ·
            <span :class="ev.ok ? 'muted' : ''" :style="ev.ok ? '' : 'color: var(--err)'">{{ ev.ok ? '✓' : '✕' }}</span>
          </div>
        </div>
      </div>
    </div>
  </Modal>

  <!-- 文件查看 -->
  <Modal
    v-if="editingFile"
    :title="t('edit.title')"
    :subtitle="editingFile"
    @close="editingFile = ''"
  >
    <EditFile :path="editingFile" @saved="onConfSaved" />
  </Modal>

  <Modal
    v-if="viewingFile"
    :title="t('common.view')"
    :subtitle="viewingFile"
    @close="viewingFile = ''"
  >
    <FileViewer :path="viewingFile" />
    <template #footer>
      <button class="btn" @click="viewingFile = ''">{{ t('common.close') }}</button>
    </template>
  </Modal>

  <!-- 安装进度 -->
  <Modal
    v-if="installTarget"
    :title="t('svc.installTitle', { name: installFormula ?? installTarget.id })"
    :subtitle="`${isWin ? 'scoop' : 'brew'} install ${installFormula ?? installTarget.brewName ?? installTarget.id}`"
    @close="installTarget = null"
  >
    <p class="muted" style="margin-bottom: 10px">{{ isWin ? t('svc.installHintWin', { formula: installFormula ?? installTarget.brewName ?? installTarget.id }) : t('svc.installHint', { formula: installFormula ?? installTarget.brewName ?? installTarget.id }) }}</p>
    <div class="log-box" style="max-height: 40vh">{{ installLogs.join('\n') || ' ' }}</div>
    <div style="margin-top: 10px">
      <template v-if="installDone === null"><span class="spin"></span> {{ t('svc.installing') }}…</template>
      <span v-else-if="installDone" class="tag ok">{{ t('svc.installDone') }}</span>
      <span v-else class="tag err">{{ t('svc.installFailed') }}</span>
    </div>
    <template #footer>
      <button class="btn" @click="installTarget = null">{{ t('common.close') }}</button>
    </template>
  </Modal>

  <!-- 修改服务端口 -->
  <Modal v-if="portEditOpen && selected" :title="t('svc.portEditTitle')" :subtitle="selected.id" @close="portEditOpen = false">
    <div style="display: flex; flex-direction: column; gap: 12px">
      <!-- FB：nginx 多 listen 指令——按生效端口逐行编辑（ipv4/ipv6 成对替换由后端处理） -->
      <template v-if="portEdit?.listens?.length">
        <div class="kv" style="display: flex; gap: 10px; font-size: 12.5px">
          <span class="muted" style="width: 80px; flex: none">{{ t('svc.portFile') }}</span>
          <span class="mono" style="word-break: break-all">{{ portEdit?.configFile || '—' }}</span>
        </div>
        <div v-for="li in nginxActiveListens" :key="li.lineNo" style="display: flex; align-items: center; gap: 10px; font-size: 12.5px">
          <span class="mono muted" style="flex: 1; text-align: right; word-break: break-all">{{ li.raw }}</span>
          <span style="flex: none">→</span>
          <input
            class="input mono"
            type="number"
            min="1"
            max="65535"
            v-model.number="nginxEdits[li.port]"
            style="width: 110px; flex: none"
            @keyup.enter="savePortEdit"
          />
        </div>
        <div class="muted" style="font-size: 11.5px">{{ portEdit?.note }} {{ t('svc.portBackupHint') }}</div>
      </template>
      <template v-else>
        <div class="kv" style="display: flex; gap: 10px; font-size: 12.5px">
          <span class="muted" style="width: 80px; flex: none">{{ t('svc.portCurrent') }}</span>
          <span class="mono">
            {{ portEdit?.current ?? '—' }}
            <span v-if="portEdit && !portEdit.active && portEdit.current" class="tag warn" style="font-size: 10px">{{ t('svc.portCommented') }}</span>
          </span>
        </div>
        <div class="kv" style="display: flex; gap: 10px; font-size: 12.5px">
          <span class="muted" style="width: 80px; flex: none">{{ t('svc.portFile') }}</span>
          <span class="mono" style="word-break: break-all">{{ portEdit?.configFile || '—' }}</span>
        </div>
        <label style="display: flex; align-items: center; gap: 10px">
          <span class="muted" style="width: 80px; flex: none">{{ t('svc.portNew') }}</span>
          <input class="input mono" type="number" min="1" max="65535" v-model.number="newPort" style="width: 120px" @keyup.enter="savePortEdit" />
        </label>
        <div class="muted" style="font-size: 11.5px">{{ portEdit?.note }} {{ t('svc.portBackupHint') }}</div>
      </template>
    </div>
    <template #footer>
      <button class="btn" @click="portEditOpen = false">{{ t('common.cancel') }}</button>
      <button class="btn primary" :disabled="portSaving" @click="savePortEdit">{{ t('common.save') }}</button>
    </template>
  </Modal>

  <!-- WIN-ScoopSetup：scoop 一键代装（用户级免提权，目录可自定义） -->
  <Modal v-if="showScoopSetup" :title="t('svc.scoopSetupTitle')" @close="showScoopSetup = false">
    <div style="display: grid; gap: 10px">
      <p class="muted" style="font-size: 12px; margin: 0">{{ t('svc.scoopSetupHint') }}</p>
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('svc.scoopSetupDir') }}</div>
        <input v-model="scoopDir" class="input mono" :placeholder="t('svc.scoopSetupDirPh')" />
      </div>
      <label style="display: flex; align-items: center; gap: 8px; font-size: 12px">
        <input type="checkbox" v-model="scoopGitee" />
        {{ t('svc.scoopSetupGitee') }}
      </label>
      <p class="muted" style="font-size: 11px; margin: 0">{{ t('svc.scoopSetupNote') }}</p>
      <div style="display: flex; justify-content: flex-end; gap: 8px">
        <button class="btn sm" @click="showScoopSetup = false">{{ t('common.cancel') }}</button>
        <button class="btn sm primary" :disabled="scoopInstalling" @click="runScoopSetup">
          <span v-if="scoopInstalling" class="spin"></span>
          {{ t('svc.scoopSetupRun') }}
        </button>
      </div>
    </div>
  </Modal>
</template>
