<script setup lang="ts">
import { errText, timeAgo } from '../utils'
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { invoke } from '../api/client'
import { useServicesStore, useToastStore } from '../stores/services'
import { useSettingsStore } from '../stores/settings'
import { t } from '../i18n'
import type { ProjectWithState, SysInfo } from '../types'
import Sparkline from '../components/Sparkline.vue'
import Toggle from '../components/Toggle.vue'
import Modal from '../components/Modal.vue'
import ServicePicker from '../components/ServicePicker.vue'
import ServiceIcon from '../components/ServiceIcon.vue'

// 最近服务事件（启停时间线）
const recentEvents = ref<{ timestampMs: number; service: string; action: string; source: string; ok: boolean }[]>([])
const eventFilter = ref<'all' | 'service' | 'config' | 'alerts'>('all')
// F24：关键字搜索 + 加载更多
const eventQuery = ref('')
const eventCount = ref(8)
// F36：看护自愈统计（本月 auto restart 事件）
async function selfHealExport() {
  exportingHeal.value = true
  try {
    const path = await invoke<string>('selfheal_report_export')
    toasts.success(t('dash.selfHealExported', { path }))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    exportingHeal.value = false
  }
}

const exportingHeal = ref(false)
const selfHeal = computed(() => {
  const monthStart = new Date()
  monthStart.setDate(1)
  monthStart.setHours(0, 0, 0, 0)
  const events = recentEvents.value.filter(
    (e) => e.source === 'watchdog' && e.action.includes('auto restart') && e.timestampMs >= monthStart.getTime()
  )
  const byService = new Map<string, number>()
  for (const e of events) byService.set(e.service, (byService.get(e.service) ?? 0) + 1)
  const top = [...byService.entries()].sort((a, b) => b[1] - a[1])[0]
  return { count: events.length, topService: top?.[0], topCount: top?.[1] ?? 0 }
})

const isConfigEvent = (e: { source: string }) => e.source === 'watch' || e.source === 'config'
const isAlertEvent = (e: { source: string; ok: boolean }) => e.source === 'log-alert' || e.source === 'db-backup' || e.source === 'db-restore'
const filteredEvents = computed(() => {
  const base =
    eventFilter.value === 'all'
      ? recentEvents.value
      : eventFilter.value === 'alerts'
        ? recentEvents.value.filter(isAlertEvent)
        : recentEvents.value.filter((e) => (eventFilter.value === 'config' ? isConfigEvent(e) : !isConfigEvent(e)))
  const q = eventQuery.value.trim().toLowerCase()
  if (!q) return base
  return base.filter(
    (e) =>
      e.service.toLowerCase().includes(q) ||
      e.action.toLowerCase().includes(q) ||
      e.source.toLowerCase().includes(q)
  )
})
// M89：最新体检健康分
interface CheckupScore {
  date: string
  score: number
}
const latestScore = ref<number | null>(null)
const scoreDelta = ref<number | null>(null)
const scoreTrend = ref<CheckupScore[]>([])
async function loadScore() {
  try {
    scoreTrend.value = await invoke<CheckupScore[]>('checkup_scores')
    latestScore.value = scoreTrend.value.length ? scoreTrend.value[scoreTrend.value.length - 1].score : null
    // M118：环比（最新 - 上一次）
    scoreDelta.value =
      scoreTrend.value.length >= 2
        ? scoreTrend.value[scoreTrend.value.length - 1].score - scoreTrend.value[scoreTrend.value.length - 2].score
        : null
  } catch {
    latestScore.value = null
  }
}

async function loadEvents() {
  try {
    recentEvents.value = await invoke('get_recent_events', { count: eventCount.value })
  } catch {
    /* 无事件文件时静默 */
  }
}

// M85：新增失败事件 → 桌面系统通知（首轮跳过，防历史事件打扰）
let seenEventIds = new Set<number>()
let eventsFirstLoad = true
watch(recentEvents, (list) => {
  const ids = new Set(list.map((e) => e.timestampMs))
  if (eventsFirstLoad) {
    eventsFirstLoad = false
    seenEventIds = ids
    return
  }
  list
    .filter((e) => !seenEventIds.has(e.timestampMs) && !e.ok)
    .forEach((e) => {
      invoke('desktop_notify', { title: 'StackDeck', text: `${e.service}: ${e.action}` }).catch(() => {})
    })
  seenEventIds = ids
})
function fmtTime(ms: number) {
  return timeAgo(ms, t)
}

// 快捷入口书签
const showBookmarkForm = ref(false)
const bmLabel = ref('')
const bmUrl = ref('')
async function addBookmark() {
  const label = bmLabel.value.trim()
  const url = bmUrl.value.trim()
  if (!label || !url.startsWith('http')) return
  const bm = { id: `b-${Date.now()}`, label, url }
  await settings.save({ bookmarks: [...(settings.settings.bookmarks ?? []), bm] })
  bmLabel.value = ''
  bmUrl.value = ''
  showBookmarkForm.value = false
}
async function removeBookmark(id: string) {
  await settings.save({ bookmarks: (settings.settings.bookmarks ?? []).filter((b) => b.id !== id) })
}
function openBookmark(url: string) {
  invoke('open_url', { url }).catch((e) => toasts.error(errText(e)))
}
import { confirmDialog } from '../composables/confirm'
import { saveFileDialog } from '../api/dialog'

const services = useServicesStore()

// ROADMAP B1（r17-58）：一键环境模板
interface TplService { id: string; installed: boolean }
interface EnvTemplate { id: string; icon: string; services: TplService[] }
const tplList = ref<EnvTemplate[]>([])
const tplBusy = ref('')
// FB：模板卡默认收纳（总览卡片过多；展开状态记忆）
const tplOpen = ref(localStorage.getItem('dashTplOpen') === '1')
function toggleTplOpen() {
  tplOpen.value = !tplOpen.value
  localStorage.setItem('dashTplOpen', tplOpen.value ? '1' : '0')
}
async function loadTemplates() {
  try {
    tplList.value = await invoke<EnvTemplate[]>('env_templates_list')
  } catch {
    tplList.value = []
  }
}
async function applyTemplate(tpl: EnvTemplate) {
  if (tplBusy.value) return
  if (!(await confirmDialog(t('tpl.applyConfirm', { name: t('tpl.' + tpl.id + '.name') })))) return
  tplBusy.value = tpl.id
  try {
    const r = await invoke<{ ok: boolean; steps: { service: string; action: string; ok: boolean; output: string }[] }>('env_template_apply', { id: tpl.id })
    for (const st of r.steps) {
      const line = `${st.service} ${st.action === 'install' ? t('tpl.stepInstall') : t('tpl.stepStart')}: ${st.ok ? '✓' : '✕'} ${st.output.slice(0, 120)}`
      if (st.ok) toasts.success(line)
      else toasts.error(line)
    }
    if (r.ok) toasts.success(t('tpl.applied', { name: t('tpl.' + tpl.id + '.name') }))
    else toasts.error(t('tpl.applyFailed', { name: t('tpl.' + tpl.id + '.name') }))
    await services.load()
    await loadTemplates()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    tplBusy.value = ''
  }
}
const settings = useSettingsStore()
const toasts = useToastStore()
// WIN-MANAGED：启动组导出等平台分支（Windows = SCM/托管 .cmd）
const isWin = computed(() => settings.appInfo?.os === 'windows')

// 服务可见性（空 = 全部）+ 可见分组
const isVisible = (id: string) => {
  const list = settings.settings.enabledServices
  return list == null || list.includes(id)
}
const visibleGroups = computed(() =>
  services.groups
    .map((g) => ({ ...g, services: g.services.filter((s) => isVisible(s.id)) }))
    .filter((g) => g.services.length)
)

// 启动组操作
const groupBusy = ref<string>('')
const busyService = ref<string>('')

/** 组内全部运行中？ */
function groupAllRunning(ids: string[]) {
  return ids.length > 0 && ids.every((id) => services.byId(id)?.running)
}

/** 组级开关：有任一未运行 → 启动未运行的成员；全部运行中 → 停止全部 */
async function toggleGroup(gid: string, ids: string[]) {
  groupBusy.value = gid
  const action: 'start' | 'stop' = groupAllRunning(ids) ? 'stop' : 'start'
  try {
    for (const id of ids) {
      // 启动时跳过已运行成员（避免整组重启打断服务）
      if (action === 'start' && services.byId(id)?.running) continue
      try {
        await services.act(id, action)
      } catch {
        /* 单个失败不阻塞整组 */
      }
    }
    toasts.success(`${action === 'start' ? t('dash.groupStartAll') : t('dash.groupStopAll')} ✓`)
  } finally {
    groupBusy.value = ''
  }
}

/** 导出启动组（mac = brew services shell 脚本 / WIN-MANAGED = 后端按 SCM/托管生成 .cmd 内容） */
async function exportGroupScript(g: { services: { id: string; group?: string; brewName?: string | null }[] }) {
  let script: string
  if (isWin.value) {
    try {
      script = await invoke<string>('win_group_script', {
        ids: g.services.map((s) => s.id),
        groupName: g.services[0]?.group ?? ''
      })
    } catch (e) {
      toasts.error(errText(e))
      return
    }
  } else {
    const lines = [
      '#!/bin/sh',
      `# StackDeck 启动组「${g.services[0]?.group ?? ''}」— 生成于 ${new Date().toLocaleString()}`,
      '# 逐个启动成员服务（brew services），单个失败不影响后续',
      ''
    ]
    for (const s of g.services) {
      const formula = s.brewName || s.id
      lines.push(`echo "==> start ${s.id}"`)
      lines.push(`brew services start ${formula} || true`)
    }
    script = lines.join('\n') + '\n'
  }
  navigator.clipboard
    .writeText(script)
    .then(() => toasts.success(t('dash.groupScriptCopied')))
    .catch(() => invoke('copy_text', { text: script }).then(() => toasts.success(t('dash.groupScriptCopied'))))
}

/** 单个成员开关 */
async function toggleMember(id: string) {
  const s = services.byId(id)
  if (!s) return
  busyService.value = id
  try {
    await services.act(id, s.running ? 'stop' : 'start')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busyService.value = ''
  }
}

// 默认启动组
function setDefaultGroup(gid: string) {
  settings.save({ defaultGroupId: settings.settings.defaultGroupId === gid ? null : gid })
}

// 添加成员
const addMemberFor = ref<{ id: string; name: string } | null>(null)
const addMemberPick = ref<string[]>([])

function openAddMember(g: { id: string; name: string }) {
  addMemberFor.value = { id: g.id, name: g.name }
  addMemberPick.value = []
}

async function confirmAddMember() {
  const target = addMemberFor.value
  if (!target || !addMemberPick.value.length) return
  const groups = (settings.settings.serviceGroups ?? []).map((g) =>
    g.id === target.id
      ? { ...g, services: [...g.services, ...addMemberPick.value.filter((s) => !g.services.includes(s))] }
      : g
  )
  await settings.save({ serviceGroups: groups })
  addMemberFor.value = null
  addMemberPick.value = []
}

// 删除组
async function removeGroup(gid: string, name: string) {
  if (!(await confirmDialog(t('dash.groupDeleteConfirm', { name })))) return
  await settings.save({
    serviceGroups: (settings.settings.serviceGroups ?? []).filter((g) => g.id !== gid),
    defaultGroupId: settings.settings.defaultGroupId === gid ? null : settings.settings.defaultGroupId
  })
}

// 新建启动组（直接在总览页创建；fromRunning=true 预填当前运行中的服务）
const showCreateGroup = ref(false)
const newGroupName = ref('')
const newGroupPicks = ref<string[]>([])

function openCreateGroup(fromRunning = false) {
  newGroupName.value = fromRunning ? t('dash.groupFromRunningName') : ''
  newGroupPicks.value = fromRunning
    ? services.flat.filter((s) => s.running && s.kind === 'service').map((s) => s.id)
    : []
  showCreateGroup.value = true
}

async function confirmCreateGroup() {
  const name = newGroupName.value.trim()
  if (!name || !newGroupPicks.value.length) return
  const group = { id: `g-${Date.now()}`, name, services: [...newGroupPicks.value] }
  await settings.save({
    serviceGroups: [...(settings.settings.serviceGroups ?? []), group]
  })
  showCreateGroup.value = false
}

// 组内成员排序（↑↓，决定启动组执行顺序）
async function moveMember(gid: string, idx: number, dir: -1 | 1) {
  const groups = settings.settings.serviceGroups ?? []
  const g = groups.find((x) => x.id === gid)
  if (!g) return
  const j = idx + dir
  if (j < 0 || j >= g.services.length) return
  ;[g.services[idx], g.services[j]] = [g.services[j], g.services[idx]]
  await settings.save({ serviceGroups: groups })
}

// 可添加的候选服务（排除已在组内的）
function addCandidates(gid: string) {
  const g = settings.settings.serviceGroups?.find((x) => x.id === gid)
  const inGroup = new Set(g?.services ?? [])
  return services.flat.filter((s) => s.kind === 'service' && !inGroup.has(s.id))
}

// ---- 事件时间线：导出 CSV / 清空 ----
async function exportEvents() {
  try {
    const ts = new Date().toISOString().slice(0, 16).replace(/[-:T]/g, '')
    const dest = await saveFileDialog(`stackdeck-events-${ts}.csv`, [
      { name: 'CSV', extensions: ['csv'] }
    ])
    if (!dest) return
    const msg = await invoke<string>('events_export', { dest })
    toasts.success(msg)
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 复制事件为 Markdown 表格（M19）：粘进周报/工单即用
async function copyEventsMd() {
  try {
    const rows = filteredEvents.value.slice(0, 50)
    if (!rows.length) return
    const fmt = (ms: number) => new Date(ms).toLocaleString()
    const md = [
      '| 时间 | 服务 | 动作 | 来源 |',
      '| --- | --- | --- | --- |',
      ...rows.map((e) => `| ${fmt(e.timestampMs)} | ${e.service} | ${e.action.replace(/\|/g, '\\|')} | ${e.source} |`)
    ].join('\n')
    try {
      await navigator.clipboard.writeText(md)
    } catch {
      await invoke('copy_text', { text: md })
    }
    toasts.success(t('dash.evCopied', { n: rows.length }))
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function clearEvents() {
  if (!(await confirmDialog(t('dash.evClearConfirm')))) return
  try {
    const n = await invoke<number>('events_clear')
    recentEvents.value = []
    toasts.success(t('dash.evCleared', { n: String(n) }))
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 健康总览行：可见服务按「有停机采样在前」排序（后端每 30s 采样一轮）
// FB：只看「常驻且已安装」——runtime（python/java 等非常驻）与未安装服务的历史误采样
// 曾把条带污染成「近期停机 40 次」（后端同步只采样这两类并清理旧数据）
const healthRows = computed(() => {
  const rows = services.flat
    .filter((s) => isVisible(s.id) && s.kind === 'service' && s.installed && (services.health[s.id]?.length ?? 0) > 0)
    .map((s) => {
      const samples = services.health[s.id] ?? []
      const down = samples.filter((x) => !x).length
      return { id: s.id, samples, down }
    })
  rows.sort((a, b) => b.down - a.down)
  return rows
})
const maxSamples = computed(() => healthRows.value.reduce((m, r) => Math.max(m, r.samples.length), 0))
// FB：默认只展示前 6 行（停机行优先），其余收纳进展开按钮
const HEALTH_VISIBLE = 6
const healthExpanded = ref(false)
const downCount = computed(() => healthRows.value.filter((r) => r.down > 0).length)
const visibleHealthRows = computed(() =>
  healthExpanded.value ? healthRows.value : healthRows.value.slice(0, HEALTH_VISIBLE)
)

// 一键重启全部停机服务（L8）
const restartDownBusy = ref(false)
async function restartDown() {
  const downs = healthRows.value
    .map((r) => services.flat.find((s) => s.id === r.id))
    .filter((s): s is NonNullable<typeof s> => !!s && s.kind === 'service' && s.installed && s.running === false)
  if (!downs.length) {
    toasts.success(t('dash.noDown'))
    return
  }
  if (!(await confirmDialog(t('dash.restartDownConfirm', { n: downs.length, names: downs.map((s) => s.id).join(', ') })))) return
  restartDownBusy.value = true
  try {
    for (const s of downs) {
      try {
        await services.act(s.id, 'restart')
      } catch {
        /* 单个失败继续 */
      }
    }
    toasts.success(t('dash.restartDownDone', { n: downs.length }))
  } finally {
    restartDownBusy.value = false
  }
}
const router = useRouter()
const runningProjects = ref<ProjectWithState[]>([])

async function loadProjects() {
  try {
    const all = await invoke<ProjectWithState[]>('get_projects')
    runningProjects.value = all.filter((p) => p.running)
  } catch {
    /* 项目数据失败不影响总览 */
  }
}

async function stopProject(p: ProjectWithState) {
  try {
    await invoke('stop_project', { id: p.id })
    toasts.success(`${p.name}: ${t('projects.stopped')}`)
    await loadProjects()
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 点击服务行直达服务详情
function openService(id: string) {
  router.push({ path: '/services', query: { svc: id } })
}
const sys = ref<SysInfo | null>(null)
// CPU / 内存历史（40 点，约 3.5 分钟趋势）
const cpuHistory = ref<number[]>([])
const memHistory = ref<number[]>([])
const loadHistory = ref<number[]>([])
// M35：系统运行时长（boot_secs → 天/时）
const uptimeText = computed(() => {
  const boot = sys.value?.bootSecs
  if (!boot) return ''
  const secs = Math.max(0, Math.floor(Date.now() / 1000) - boot)
  const d = Math.floor(secs / 86400)
  const h = Math.floor((secs % 86400) / 3600)
  if (d > 0) return t('dash.uptimeDays', { d, h })
  const m = Math.floor((secs % 3600) / 60)
  return t('dash.uptimeHours', { h, m })
})

const netNow = ref<{ rx: number; tx: number } | null>(null)
// F2：网络速率历史（KB/s，前端每 tick 对 net_sample 差分；落盘样本 prefell 同语义）
const netRateHistory = ref<number[]>([])
const netMax = computed(() => Math.max(64, ...netRateHistory.value))
// IO-1：磁盘 IO 速率（KB/s，disk_io_sample 累计差分；恢复段读落盘 io_kb）
const ioNow = ref<number | null>(null)
const ioHistory = ref<number[]>([])
const ioMax = computed(() => Math.max(64, ...ioHistory.value))
const HISTORY_MAX = 40

function pushHistory(cpu: number | null, mem: number, load1: number | null, net: { rx: number; tx: number } | null) {
  if (cpu != null) {
    cpuHistory.value.push(cpu)
    if (cpuHistory.value.length > HISTORY_MAX) cpuHistory.value.shift()
  }
  memHistory.value.push(mem)
  if (memHistory.value.length > HISTORY_MAX) memHistory.value.shift()
  if (load1 != null) {
    loadHistory.value.push(load1)
    if (loadHistory.value.length > HISTORY_MAX) loadHistory.value.shift()
  }
  if (net) {
    netNow.value = net
    netRateHistory.value.push(net.rx + net.tx)
    if (netRateHistory.value.length > HISTORY_MAX) netRateHistory.value.shift()
  }
}
let timer: number | undefined
const tickN = ref(0)

// 事件卡自动刷新（J15）：开关存 localStorage，开则 10s 轮询 loadEvents
const evAuto = ref(localStorage.getItem('stackdeck.evAuto') === '1')
let evTimer: number | undefined
function toggleEvAuto() {
  evAuto.value = !evAuto.value
  localStorage.setItem('stackdeck.evAuto', evAuto.value ? '1' : '0')
  if (evAuto.value) {
    evTimer = window.setInterval(loadEvents, 10000)
    loadEvents()
  } else if (evTimer) {
    window.clearInterval(evTimer)
    evTimer = undefined
  }
}
loadScore()
  onMounted(() => {
    loadTemplates()
  if (evAuto.value) evTimer = window.setInterval(loadEvents, 10000)
})

// F2：每 tick 对 net_sample 差分 → 实时速率（不依赖 60s 落盘采样）
let lastTotals: { rx: number; tx: number; at: number } | null = null
let netInFlight = false
async function sampleNet() {
  if (netInFlight) return
  netInFlight = true
  try {
    const s = await invoke<[number, number]>('net_sample')
    if (!s || s.length !== 2) return
    const now = Date.now()
    if (lastTotals) {
      const dt = (now - lastTotals.at) / 1000
      if (dt > 1) {
        const rx = Math.max(0, (s[0] - lastTotals.rx) / dt / 1024)
        const tx = Math.max(0, (s[1] - lastTotals.tx) / dt / 1024)
        netNow.value = { rx, tx }
        netRateHistory.value.push(rx + tx)
        if (netRateHistory.value.length > HISTORY_MAX) netRateHistory.value.shift()
      }
    }
    lastTotals = { rx: s[0], tx: s[1], at: now }
  } catch {
    /* ignore */
  } finally {
    netInFlight = false
  }
}

let lastIo: { mb: number; at: number } | null = null
let ioInFlight = false
async function sampleIo() {
  if (ioInFlight) return
  ioInFlight = true
  try {
    const mb = await invoke<number | null>('disk_io_sample')
    if (mb == null) return
    const now = Date.now()
    if (lastIo) {
      const dt = (now - lastIo.at) / 1000
      if (dt > 1) {
        const kbs = Math.max(0, (mb - lastIo.mb) * 1024 / dt)
        ioNow.value = kbs
        ioHistory.value.push(kbs)
        if (ioHistory.value.length > HISTORY_MAX) ioHistory.value.shift()
      }
    }
    lastIo = { mb, at: now }
  } catch {
    /* ignore */
  } finally {
    ioInFlight = false
  }
}

// WIN-PERF2：在飞保护——采样命令在低配机可能贴近超时上限，不堆叠调用
let sysInFlight = false
async function loadSys() {
  if (sysInFlight) return
  sysInFlight = true
  try {
    sys.value = await invoke<SysInfo>('get_sysinfo')
    pushHistory(
      sys.value?.cpuUsage ?? null,
      sys.value?.memTotal && sys.value?.memUsed != null ? (sys.value.memUsed / sys.value.memTotal) * 100 : 0,
      sys.value?.load1 ?? null,
      null
    )
  } catch {
    /* ignore */
  } finally {
    sysInFlight = false
  }
}

onMounted(() => {
  // 跨重启趋势：先读落盘指标历史（cap 120，取最近 40 对齐 Sparkline）
  invoke('metrics_load')
    .then((list) => {
      const arr = list as { cpu: number | null; mem: number; load1?: number | null; netRx?: number | null; netTx?: number | null; ioKb?: number | null }[]
      if (Array.isArray(arr) && arr.length) {
        cpuHistory.value = arr.slice(-HISTORY_MAX).filter((x) => x.cpu != null).map((x) => x.cpu as number)
        memHistory.value = arr.slice(-HISTORY_MAX).map((x) => x.mem)
        loadHistory.value = arr.slice(-HISTORY_MAX).filter((x) => x.load1 != null).map((x) => x.load1 as number)
        const nets = arr.slice(-HISTORY_MAX).filter((x) => x.netRx != null && x.netTx != null)
        netRateHistory.value = nets.map((x) => (x.netRx as number) + (x.netTx as number))
        if (nets.length) netNow.value = { rx: nets[nets.length - 1].netRx as number, tx: nets[nets.length - 1].netTx as number }
        const ios = arr.slice(-HISTORY_MAX).filter((x) => x.ioKb != null)
        ioHistory.value = ios.map((x) => x.ioKb as number)
        if (ios.length) ioNow.value = ios[ios.length - 1].ioKb as number
      }
    })
    .catch(() => {})
  loadSys()
  loadProjects()
  restartSampling()
  loadEvents()
  // r17-71：采样节奏跟随设置 refreshSec（低配机一键预设调到 10s 后，本页 netstat/Get-Counter 采样同步放缓）
  watch(() => settings.settings.refreshSec, () => restartSampling())
})
function restartSampling() {
  if (timer) window.clearInterval(timer)
  // 钳制 5~60s：下限防打爆后端，上限防趋势线断流
  const ms = Math.min(Math.max(settings.settings.refreshSec || 5, 5), 60) * 1000
  timer = window.setInterval(() => {
    // WIN-PERF：窗口隐藏（最小化/托盘）时跳过采样——netstat/Get-Counter 每拍 spawn 外部进程
    if (typeof document !== 'undefined' && document.hidden) return
    loadSys()
    loadProjects()
    // 网络（F2）+ 磁盘（IO-1）：每拍实时差分采样
    tickN.value++
    sampleNet()
    sampleIo()
  }, ms)
}
onBeforeUnmount(() => {
  if (evTimer) window.clearInterval(evTimer)
  if (timer) window.clearInterval(timer)
})

const running = computed(() => services.runningCount)
const total = computed(() => services.serviceCount)
const portsCount = computed(() => services.listeningCount)

function fmtBytes(n: number | null | undefined): string {
  if (n == null) return '—'
  const gb = n / 1024 ** 3
  return gb >= 1 ? gb.toFixed(1) + ' GB' : Math.round(gb * 1024) + ' MB'
}
const memPct = computed(() => {
  if (!sys.value?.memTotal || sys.value.memUsed == null) return 0
  return Math.round((sys.value.memUsed / sys.value.memTotal) * 100)
})
const diskPct = computed(() => sys.value?.diskUsedPct ?? null)
// 磁盘数值后端给的是 MB
function fmtGb(mb: number | null | undefined): string {
  if (mb == null) return '—'
  const gb = mb / 1024
  return gb >= 10 ? gb.toFixed(0) + ' GB' : gb >= 1 ? gb.toFixed(1) + ' GB' : Math.round(mb) + ' MB'
}
// M97：服务组卡片折叠（localStorage 记忆）
const collapsedGroups = ref(new Set<string>((localStorage.getItem('dashCollapsedGroups') ?? '').split(',').filter(Boolean)))
function toggleGroupCollapse(key: string) {
  const s = new Set(collapsedGroups.value)
  if (s.has(key)) s.delete(key)
  else s.add(key)
  collapsedGroups.value = s
  localStorage.setItem('dashCollapsedGroups', [...s].join(','))
}

const groupKey = (k: string) => t('svc.group' + k[0].toUpperCase() + k.slice(1))
const updatedTime = computed(() =>
  services.lastUpdated ? new Date(services.lastUpdated).toLocaleTimeString() : '—'
)

function statusOf(s: { installed: boolean; running: boolean; brewState: string; kind: string }) {
  if (s.kind === 'runtime') return { cls: 'info', key: 'status.runtime' }
  if (!services.brewAvailable) return { cls: 'warn', key: 'status.noBrew' }
  if (!s.installed) return { cls: '', key: 'status.notInstalled' }
  if (s.brewState === 'error') return { cls: 'err', key: 'status.error' }
  return s.running ? { cls: 'ok', key: 'status.running' } : { cls: '', key: 'status.stopped' }
}

async function toggle(id: string, running: boolean) {
  try {
    await services.act(id, running ? 'stop' : 'start')
  } catch (e) {
    toasts.error(errText(e))
  }
}
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.overview') }}</h1>
    <span class="spacer"></span>
    <span class="sub">{{ t('dash.lastUpdated', { time: updatedTime }) }}</span>
    <button class="btn sm" :disabled="services.loading" @click="services.load()">
      <span v-if="services.loading" class="spin"></span>
      {{ t('common.refresh') }}
    </button>
  </div>

  <div v-if="!services.brewAvailable" class="card" style="margin-bottom: 14px; border-color: color-mix(in srgb, var(--warn) 45%, transparent)">
    <span class="tag warn">{{ t('status.noBrew') }}</span>
    <span style="margin-left: 10px">{{ t('dash.brewMissing') }}</span>
  </div>

  <!-- Hero 主视觉：大号运行数 + 指标瓦片 -->
  <div class="dash-hero" style="margin-bottom: 14px">
    <div class="dash-hero-main">
      <div class="dash-hero-num">{{ running }}<span class="dash-hero-total">/ {{ total }}</span></div>
      <div class="dash-hero-label">
        {{ t('dash.runningServices') }}
        <span v-if="uptimeText" class="muted" style="margin-left: 8px; font-size: 11px">⏱ {{ uptimeText }}</span>
      </div>
    </div>
    <div class="dash-hero-tiles">
      <!-- M89（FB 收纳）：体检健康分并入 hero 瓦片（原独立卡片是总览卡片过多的来源之一） -->
      <div v-if="latestScore !== null" class="dash-tile" style="cursor: pointer" :title="t('dash.checkupLatest', { n: scoreTrend.length })" @click="router.push('/checkup')">
        <div class="num" :style="latestScore < 85 ? (latestScore < 60 ? 'color: var(--err)' : 'color: #d98a1f') : ''">{{ latestScore }}</div>
        <div class="label">
          {{ t('dash.checkupScore') }}
          <span v-if="scoreDelta !== null" :style="scoreDelta >= 0 ? 'color: var(--ok)' : 'color: var(--err)'"> {{ scoreDelta >= 0 ? '↑' : '↓' }}{{ Math.abs(scoreDelta) }}</span>
        </div>
        <Sparkline v-if="scoreTrend.length >= 2" :values="scoreTrend.map((s) => s.score)" :max="100" :height="24" show-latest />
      </div>
      <div class="dash-tile">
        <div class="num">{{ portsCount }}</div>
        <div class="label">{{ t('dash.listeningPorts') }}</div>
      </div>
      <div class="dash-tile">
        <div class="num">{{ sys?.cpuUsage != null ? sys.cpuUsage.toFixed(1) + '%' : '—' }}</div>
        <div class="label">{{ t('dash.cpuUsage') }}</div>
        <Sparkline :values="cpuHistory" :max="100" :height="24" show-latest />
      </div>
      <div class="dash-tile dash-tile-wide">
        <div class="num">{{ fmtBytes(sys?.memUsed) }}<span class="muted" style="font-size: 13px"> · {{ memPct }}%</span></div>
        <div class="label">
          {{ t('dash.memory') }}<span v-if="sys?.load1 != null" class="muted"> · {{ t('dash.loadAvg') }} {{ sys.load1.toFixed(2) }}</span>
        </div>
        <div class="bar"><i :style="{ width: memPct + '%' }"></i></div>
        <Sparkline :values="memHistory" :max="100" :height="24" color="var(--accent-2)" show-latest />
        <Sparkline v-if="loadHistory.length >= 2" :values="loadHistory" :max="8" :height="24" color="#d98a1f" show-latest />
      </div>
      <div class="dash-tile">
        <div class="num" style="font-size: 17px">
          {{ netNow ? `↓${netNow.rx.toFixed(0)} ↑${netNow.tx.toFixed(0)}` : '—' }}
          <span class="muted" style="font-size: 11px">KB/s</span>
        </div>
        <div class="label">{{ t('dash.netIo') }}</div>
        <Sparkline v-if="netRateHistory.length >= 2" :values="netRateHistory" :max="netMax" :height="24" color="#3fb6a8" show-latest />
      </div>
      <div class="dash-tile">
        <div class="num" style="font-size: 17px">
          {{ ioNow != null ? ioNow.toFixed(0) : '—' }}
          <span class="muted" style="font-size: 11px">KB/s</span>
        </div>
        <div class="label">{{ t('dash.diskIo') }}</div>
        <Sparkline v-if="ioHistory.length >= 2" :values="ioHistory" :max="ioMax" :height="24" color="#8a7bd8" show-latest />
      </div>
      <div class="dash-tile">
        <div class="num" :style="diskPct != null && diskPct >= 90 ? 'color: var(--err)' : ''">
          {{ diskPct != null ? diskPct.toFixed(0) + '%' : '—' }}
        </div>
        <div class="label">
          {{ t('dash.disk') }}<span v-if="sys?.diskUsedMb != null" class="muted"> · {{ fmtGb(sys.diskUsedMb) }} / {{ fmtGb(sys.diskTotalMb) }}</span>
        </div>
        <div class="bar"><i :style="{ width: (diskPct ?? 0) + '%', background: diskPct != null && diskPct >= 90 ? 'var(--err)' : 'var(--accent)' }"></i></div>
      </div>
    </div>
  </div>

  <div class="card" style="margin-bottom: 14px" v-if="isWin || services.brewAvailable">
    <!-- FB：环境模板默认收纳（总览卡片过多；展开状态记忆） -->
    <h3 style="cursor: pointer" @click="toggleTplOpen">
      <span style="font-size: 11px; color: var(--text-3); margin-right: 4px">{{ tplOpen ? '▾' : '▸' }}</span>
      {{ t('tpl.title') }}
      <span class="muted" style="font-weight: 400; font-size: 11px">{{ t('tpl.subtitle') }}</span>
      <span style="margin-left: auto"></span>
      <button class="btn sm" @click.stop="loadTemplates">↻</button>
    </h3>
    <div v-if="tplOpen" style="display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 10px">
      <div v-for="tpl in tplList" :key="tpl.id" style="border: 1px solid var(--border-soft); border-radius: 10px; padding: 10px 12px; background: var(--panel-2)">
        <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 6px">
          <span style="font-size: 16px">{{ tpl.icon }}</span>
          <b style="font-size: 12.5px">{{ t('tpl.' + tpl.id + '.name') }}</b>
        </div>
        <div class="muted" style="font-size: 11px; margin-bottom: 8px">{{ t('tpl.' + tpl.id + '.desc') }}</div>
        <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 10px">
          <span v-for="sv in tpl.services" :key="sv.id" class="tag mono" style="font-size: 10.5px" :class="sv.installed ? 'ok' : ''">
            {{ sv.id }} {{ sv.installed ? '✓' : '✕' }}
          </span>
        </div>
        <button class="btn sm primary" style="width: 100%" :disabled="tplBusy === tpl.id" @click="applyTemplate(tpl)">
          <span v-if="tplBusy === tpl.id" class="spin"></span>
          {{ t('tpl.apply') }}
        </button>
      </div>
    </div>
  </div>

  <div class="dash-cols" style="margin-bottom: 14px">
  <div class="card dash-side-a" style="margin-bottom: 14px">
    <h3>
      {{ t('dash.bookmarks') }}
      <span style="margin-left: auto"></span>
      <button class="btn sm" style="font-weight: 500" @click="showBookmarkForm = !showBookmarkForm">
        ＋ {{ t('dash.addBookmark') }}
      </button>
    </h3>
    <div v-if="showBookmarkForm" style="display: flex; gap: 8px; margin-bottom: 10px">
      <input class="input" v-model="bmLabel" :placeholder="t('dash.bookmarkLabel')" style="width: 130px" />
      <input class="input mono" v-model="bmUrl" :placeholder="t('dash.bookmarkUrl')" style="flex: 1" @keyup.enter="addBookmark" />
      <button class="btn sm primary" @click="addBookmark">{{ t('common.confirm') }}</button>
    </div>
    <div v-if="settings.settings.bookmarks?.length" style="display: flex; gap: 8px; flex-wrap: wrap">
      <span
        v-for="b in settings.settings.bookmarks"
        :key="b.id"
        class="tag"
        style="cursor: pointer; font-size: 12px; padding: 4px 10px; gap: 6px"
        @click="openBookmark(b.url)"
      >
        🔗 {{ b.label }}
        <button
          style="border: none; background: none; color: var(--text-3); cursor: pointer; padding: 0 2px"
          @click.stop="removeBookmark(b.id)"
        >✕</button>
      </span>
    </div>
    <div v-else class="muted" style="font-size: 12px">{{ t('dash.bookmarkEmpty') }}</div>
  </div>

  <div class="card dash-side-b" v-if="recentEvents.length" style="margin-bottom: 14px">
    <div v-if="selfHeal.count" style="display: flex; gap: 8px; align-items: center; margin-bottom: 8px; font-size: 11.5px">
      <span class="tag ok" style="font-size: 10px">🛟 {{ t('dash.selfHeal', { n: selfHeal.count }) }}</span>
      <span v-if="selfHeal.topService" class="muted">{{ t('dash.selfHealTop', { service: selfHeal.topService, n: selfHeal.topCount }) }}</span>
      <span style="flex: 1"></span>
      <button class="btn sm" style="font-size: 10px; padding: 1px 8px" :disabled="exportingHeal" :title="t('dash.selfHealExport')" @click="selfHealExport">⤓</button>
    </div>
    <h3>
      {{ t('dash.recentEvents') }}
      <span style="margin-left: auto; display: flex; gap: 4px">
        <button class="btn sm" :class="{ primary: evAuto }" style="font-size: 10.5px; padding: 2px 8px" :title="t('dash.evAutoTip')" @click="toggleEvAuto">
          {{ evAuto ? '⏸' : '▶' }} {{ t('dash.evAuto') }}
        </button>
      </span>
    </h3>
    <!-- FB：工具行拆两行可换行——原 h3 内塞 4 筛选 + 3 动作按钮，窄侧栏溢出卡片 -->
    <div class="ev-toolbar">
      <div style="display: flex; gap: 4px; flex-wrap: wrap">
        <button
          v-for="f in (['all', 'service', 'config', 'alerts'] as const)"
          :key="f"
          class="btn sm"
          :class="{ primary: eventFilter === f }"
          style="font-size: 10.5px; padding: 2px 8px"
          @click="eventFilter = f"
        >{{ t('dash.ev' + f) }}</button>
      </div>
      <div style="display: flex; gap: 4px">
        <button class="btn sm" style="font-size: 10.5px; padding: 2px 8px" :title="t('dash.evCopyMd')" @click="copyEventsMd">⧉</button>
        <button class="btn sm" style="font-size: 10.5px; padding: 2px 8px" :title="t('dash.evExport')" @click="exportEvents">⤓</button>
        <button class="btn sm" style="font-size: 10.5px; padding: 2px 8px" :title="t('dash.evClear')" @click="clearEvents">🗑</button>
      </div>
    </div>
    <div style="display: flex; gap: 6px; align-items: center; margin-bottom: 6px; flex-wrap: wrap">
      <input class="input" v-model="eventQuery" :placeholder="t('dash.evSearchPh')" style="font-size: 11.5px; flex: 1; min-width: 100px" />
      <button class="btn sm" style="font-size: 10.5px; flex: none" :disabled="eventCount >= 200" @click="eventCount += 100; loadEvents()">{{ t('dash.evLoadMore') }}</button>
    </div>
    <div v-if="!filteredEvents.length" class="muted" style="font-size: 11.5px; padding: 6px 0">{{ t('dash.evNone') }}</div>
    <div v-for="(e, i) in filteredEvents.slice(0, 4)" :key="i" style="display: flex; align-items: center; gap: 10px; padding: 4px 0; font-size: 12.5px; cursor: pointer" :title="t('dash.evJump')" @click="services.byId(e.service) && openService(e.service)">
      <span class="dot" :class="e.action === 'start' ? 'ok' : ''" style="width: 7px; height: 7px"></span>
      <span class="mono" style="font-weight: 600">{{ e.service }}</span>
      <span class="muted">{{ e.action === 'start' ? t('svc.start') : e.action === 'stop' ? t('svc.stop') : e.action }}</span>
      <span class="muted" style="font-size: 11px; margin-left: auto" :title="new Date(e.timestampMs).toLocaleString()">via {{ e.source }} · {{ fmtTime(e.timestampMs) }}</span>
    </div>
    <div v-if="filteredEvents.length > 4" class="muted" style="font-size: 11px; padding-top: 2px">
      {{ t('dash.evMore', { n: filteredEvents.length - 4 }) }}
    </div>
  </div>

  <div class="card dash-main-card" style="margin-bottom: 14px">
    <h3>
      {{ t('dash.serviceGroups') }}
      <template v-if="settings.settings.serviceGroups?.length">({{ settings.settings.serviceGroups.length }})</template>
      <span style="margin-left: auto"></span>
      <button class="btn sm" style="font-weight: 500" :disabled="!services.runningCount" @click="openCreateGroup(true)">
        ⚡ {{ t('dash.groupFromRunning') }}
      </button>
      <button class="btn sm primary" style="font-weight: 500" @click="openCreateGroup()">
        ＋ {{ t('dash.groupCreate') }}
      </button>
    </h3>
    <div
      v-if="!settings.settings.serviceGroups?.length"
      class="muted"
      style="font-size: 12.5px"
    >
      {{ t('dash.groupEmptyHint') }}
      <a href="#" @click.prevent="openCreateGroup()">{{ t('dash.groupCreateNow') }} →</a>
    </div>
    <div
      v-for="g in settings.settings.serviceGroups"
      :key="g.id"
      class="group-card"
    >
      <div class="group-head">
        <Toggle
          :model-value="groupAllRunning(g.services)"
          :disabled="groupBusy === g.id"
          @update:model-value="toggleGroup(g.id, g.services)"
        />
        <span class="group-name">{{ g.name }}</span>
        <span v-if="settings.settings.defaultGroupId === g.id" class="tag info" style="font-size: 10px">
          {{ t('dash.defaultGroup') }}
        </span>
        <span class="muted" style="font-size: 11px">
          {{ t('dash.groupRunningCount', { n: g.services.filter((id) => services.byId(id)?.running).length }) }}
        </span>
        <span style="flex: 1"></span>
        <button class="btn sm" @click="openAddMember(g)">＋ {{ t('dash.groupAddMember') }}</button>
        <button class="btn sm danger" @click="removeGroup(g.id, g.name)">✕</button>
      </div>
      <div
        v-for="(id, midx) in g.services"
        :key="id"
        class="group-member"
        :class="{ missing: services.byId(id)?.installed === false }"
      >
        <ServiceIcon :id="id" :size="20" />
        <span class="member-name">{{ id }}</span>
        <span class="dot" :class="services.byId(id)?.running ? 'ok' : ''"></span>
        <span class="muted mono" style="font-size: 10.5px">{{ services.byId(id)?.version ?? '—' }}</span>
        <span
          v-if="services.byId(id)?.installed === false"
          class="tag warn"
          style="font-size: 9.5px"
          :title="t('dash.groupMemberMissing')"
        >⚠</span>
        <span style="flex: 1"></span>
        <span style="display: flex; gap: 2px">
          <button class="btn sm" style="padding: 1px 5px" :title="t('dash.moveUp')" @click.stop="moveMember(g.id, midx, -1)" :disabled="midx === 0">↑</button>
          <button class="btn sm" style="padding: 1px 5px" :title="t('dash.moveDown')" @click.stop="moveMember(g.id, midx, 1)" :disabled="midx === g.services.length - 1">↓</button>
        </span>
        <Toggle
          size="sm"
          :model-value="services.byId(id)?.running === true"
          :disabled="busyService === id || services.byId(id)?.installed === false"
          @update:model-value="toggleMember(id)"
        />
      </div>
      <div class="group-foot">
        <label style="display: inline-flex; align-items: center; gap: 6px; font-size: 11.5px" class="muted">
          <input
            type="checkbox"
            :checked="settings.settings.defaultGroupId === g.id"
            @change="setDefaultGroup(g.id)"
          />
          {{ t('dash.defaultGroup') }}
        </label>
      </div>
    </div>

    <!-- 新建启动组弹窗 -->
    <Modal v-if="showCreateGroup" :title="t('dash.groupCreate')" @close="showCreateGroup = false">
      <input
        class="input"
        v-model="newGroupName"
        :placeholder="t('settings.groupNamePlaceholder')"
        style="width: 100%; margin-bottom: 12px"
      />
      <div style="max-height: 40vh; overflow-y: auto">
        <ServicePicker
          v-model="newGroupPicks"
          :services="services.flat.filter((x) => x.kind === 'service' && isVisible(x.id))"
        />
      </div>
      <template #footer>
        <button class="btn" @click="showCreateGroup = false">{{ t('common.cancel') }}</button>
        <button
          class="btn primary"
          :disabled="!newGroupName.trim() || !newGroupPicks.length"
          @click="confirmCreateGroup"
        >
          {{ t('common.confirm') }}
        </button>
      </template>
    </Modal>

    <!-- 添加成员弹窗 -->
    <Modal
      v-if="addMemberFor"
      :title="t('dash.groupAddMemberTitle', { name: addMemberFor.name })"
      @close="addMemberFor = null"
    >
      <div style="max-height: 40vh; overflow-y: auto">
        <ServicePicker v-model="addMemberPick" :services="addCandidates(addMemberFor.id)" />
      </div>
      <template #footer>
        <button class="btn" @click="addMemberFor = null">{{ t('common.cancel') }}</button>
        <button class="btn primary" :disabled="!addMemberPick.length" @click="confirmAddMember">
          {{ t('common.confirm') }}
        </button>
      </template>
    </Modal>
  </div>
  </div>

  <div class="card" v-if="runningProjects.length" style="margin-bottom: 14px">
    <h3>
      <a href="#" @click.prevent="router.push('/projects')">{{ t('dash.runningProjects') }} ({{ runningProjects.length }}) →</a>
    </h3>
    <div v-for="p in runningProjects" :key="p.id" style="display: flex; align-items: center; gap: 10px; padding: 6px 0">
      <span class="dot ok"></span>
      <span style="font-weight: 600">{{ p.name }}</span>
      <span class="tag info" style="font-size: 10.5px">{{ p.type }}</span>
      <span class="muted mono" style="font-size: 11px">PID {{ p.running?.pid }} · {{ p.command }}</span>
      <span style="flex: 1"></span>
      <button class="btn sm danger" @click="stopProject(p)">{{ t('projects.stop') }}</button>
    </div>
  </div>

  <div class="grid-2">
    <div v-for="g in visibleGroups" :key="g.key" class="card">
      <h3 style="cursor: pointer" @click="toggleGroupCollapse(g.key)">
        <span style="font-size: 11px; color: var(--text-3); margin-right: 4px">{{ collapsedGroups.has(g.key) ? '▸' : '▾' }}</span>
        {{ groupKey(g.key) }}
        <span style="margin-left: auto; font-weight: 400; font-size: 11px">
          {{ g.services.filter((s) => s.running).length }}/{{ g.services.length }}
        </span>
        <button class="btn sm" style="font-size: 10.5px; padding: 2px 8px" :title="t('dash.groupScript')" @click.stop="exportGroupScript(g)">
          ⤓ sh
        </button>
      </h3>
      <template v-if="!collapsedGroups.has(g.key)">
      <div
        v-for="(s, mi) in g.services"
        :key="s.id"
        style="display: flex; align-items: center; gap: 10px; padding: 7px 0; cursor: pointer; border-radius: 8px"
        @click="openService(s.id)"
      >
        <span class="mono muted" style="font-size: 10px; width: 14px; flex: none; text-align: right">{{ mi + 1 }}</span>
        <span class="dot" :class="statusOf(s).cls"></span>
        <span style="font-weight: 600">{{ s.id }}</span>
        <span class="muted" style="font-size: 11.5px">{{ s.version ?? '—' }}</span>
        <span v-if="s.listeningPorts.length" class="tag info mono" style="font-size: 10.5px">
          {{ s.listeningPorts.join(', ') }}
        </span>
        <span style="flex: 1"></span>
        <template v-if="s.kind === 'service' && s.installed">
          <button
            v-if="!s.running"
            class="btn sm"
            :disabled="services.busy[s.id]"
            @click="toggle(s.id, false)"
          >
            {{ t('svc.start') }}
          </button>
          <button
            v-else
            class="btn sm"
            :disabled="services.busy[s.id]"
            @click="toggle(s.id, true)"
          >
            {{ t('svc.stop') }}
          </button>
        </template>
        <span class="muted" style="font-size: 11px; min-width: 52px; text-align: right">
          {{ t(statusOf(s).key) }}
        </span>
      </div>
      <div style="text-align: right; margin-top: 6px">
        <router-link to="/services" style="font-size: 11.5px">
          {{ t('dash.viewAll') }} →
        </router-link>
      </div>
      </template>
    </div>
  </div>

  <!-- 健康总览：常驻已安装服务条带总览（有停机采样的服务标红置顶；默认前 6 行其余收纳） -->
  <div class="card" v-if="healthRows.length" style="margin-top: 14px">
    <h3>
      🫀 {{ t('dash.healthOverview') }}
      <span class="tag" :class="downCount ? 'err' : 'ok'" style="font-size: 10.5px">{{ downCount }}</span>
      <span class="muted" style="margin-left: auto; font-weight: 400; font-size: 11px">
        {{ healthRows.length }} · 30s × {{ maxSamples }}
      </span>
      <button class="btn sm" style="font-weight: 500" :disabled="restartDownBusy" @click="restartDown">
        ↻ {{ t('dash.restartDown') }}
      </button>
    </h3>
    <div
      v-for="r in visibleHealthRows"
      :key="r.id"
      style="display: flex; align-items: center; gap: 10px; padding: 5px 0; cursor: pointer; border-radius: 8px"
      @click="openService(r.id)"
    >
      <span class="dot" :class="r.down > 0 ? 'err' : 'ok'"></span>
      <span style="font-weight: 600; font-size: 12.5px" :style="r.down > 0 ? 'color: var(--err)' : ''">{{ r.id }}</span>
      <span class="muted" style="font-size: 11px">{{ r.down > 0 ? t('dash.healthHadDown', { n: r.down }) : t('dash.healthAllUp') }}</span>
      <span style="flex: 1"></span>
      <span class="health-strip">
        <span
          v-for="(ok, i) in r.samples"
          :key="i"
          class="health-cell"
          :class="ok ? 'up' : 'down'"
          :title="ok ? '✓' : '✕'"
        ></span>
      </span>
    </div>
    <div v-if="healthRows.length > HEALTH_VISIBLE" style="text-align: center; padding-top: 6px">
      <button class="btn sm" style="font-size: 11px" @click="healthExpanded = !healthExpanded">
        {{ healthExpanded ? t('dash.healthCollapse') : t('dash.healthExpand', { n: healthRows.length - HEALTH_VISIBLE }) }}
      </button>
    </div>
  </div>
</template>

<style scoped>
/* Hero 主视觉：大号运行数 + 右侧指标瓦片 */
.dash-hero {
  display: flex;
  align-items: stretch;
  gap: 18px;
  padding: 18px 22px;
  border: 1px solid var(--border-soft);
  border-radius: 14px;
  background:
    radial-gradient(120% 160% at 0% 0%, color-mix(in srgb, var(--accent) 9%, transparent), transparent 55%),
    var(--panel-2);
  flex-wrap: wrap;
}
.dash-hero-main {
  display: flex;
  flex-direction: column;
  justify-content: center;
  min-width: 150px;
}
.dash-hero-num {
  font-size: 46px;
  font-weight: 800;
  line-height: 1;
  letter-spacing: -1px;
  background: linear-gradient(135deg, var(--accent), var(--accent-2));
  -webkit-background-clip: text;
  background-clip: text;
  color: transparent;
}
.dash-hero-total {
  font-size: 20px;
  font-weight: 600;
  color: var(--text-3);
  margin-left: 6px;
  -webkit-text-fill-color: var(--text-3);
}
.dash-hero-label {
  margin-top: 6px;
  font-size: 12.5px;
  color: var(--text-2);
  font-weight: 600;
}
.dash-hero-tiles {
  display: flex;
  gap: 10px;
  flex: 1;
  min-width: 300px;
}
.dash-tile {
  flex: 1;
  padding: 10px 14px;
  border-radius: 10px;
  background: var(--panel);
  border: 1px solid var(--border-soft);
  display: flex;
  flex-direction: column;
  gap: 4px;
  min-width: 0;
}
.dash-tile .num {
  font-size: 17px;
  font-weight: 700;
}
.dash-tile .label {
  font-size: 11px;
  color: var(--text-3);
}

/* 两栏区：启动组主列 + 书签/动态侧列 */
.dash-cols {
  display: grid;
  grid-template-columns: minmax(0, 1.6fr) minmax(280px, 1fr);
  gap: 14px;
  align-items: start;
}
.dash-cols > .card {
  margin-bottom: 0 !important;
}
.dash-main-card {
  grid-column: 1;
  grid-row: 1 / span 2;
}
.dash-side-a {
  grid-column: 2;
  grid-row: 1;
}
.dash-side-b {
  grid-column: 2;
  grid-row: 2;
}

/* FB：动态卡工具行——筛选与动作按钮拆行 + 可换行，防窄侧栏溢出卡片 */
.ev-toolbar {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
  margin-bottom: 6px;
}
@media (max-width: 1020px) {
  .dash-cols {
    grid-template-columns: 1fr;
  }
  .dash-main-card,
  .dash-side-a,
  .dash-side-b {
    grid-column: auto;
    grid-row: auto;
  }
}
</style>
