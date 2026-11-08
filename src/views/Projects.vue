<script setup lang="ts">
import { confirmDialog } from '../composables/confirm'
import { errText } from '../utils'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { pickDirectory } from '../api/dialog'
import { showContextMenu, type ContextMenuItem } from '../composables/contextMenu'
import { useToastStore } from '../stores/services'
import { useSettingsStore } from '../stores/settings'
import { t } from '../i18n'
import type { Project, ProjectWithState } from '../types'
import Modal from '../components/Modal.vue'
import EmptyState from '../components/EmptyState.vue'

const toasts = useToastStore()

// ROADMAP B2（r17-59）：项目 .env 管理（脱敏读 + 行内增删改 + 配置集切换）
interface DotenvVar { key: string; value: string; secret: boolean }
interface DotenvFile { name: string; exists: boolean; varCount: number }
const envOpen = ref(false)
const envDir = ref('')
const envProject = ref('')
const envFiles = ref<DotenvFile[]>([])
const envName = ref('.env')
const envVars = ref<DotenvVar[]>([])
const envSaving = ref(false)
const envNewKey = ref('')
const envNewVal = ref('')
async function openEnv(p: Project) {
  envDir.value = p.path
  envProject.value = p.name
  envOpen.value = true
  await loadEnvFiles()
  if (envFiles.value.some((f) => f.name === '.env' && f.exists)) {
    envName.value = '.env'
    await loadEnvVars()
  } else {
    envName.value = ''
    envVars.value = []
  }
}
async function loadEnvFiles() {
  try {
    envFiles.value = await invoke<DotenvFile[]>('dotenv_list', { dir: envDir.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function loadEnvVars() {
  if (!envName.value) { envVars.value = []; return }
  try {
    const r = await invoke<{ vars: DotenvVar[] }>('dotenv_read', { dir: envDir.value, name: envName.value })
    envVars.value = r.vars
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function selectEnvFile(name: string) {
  envName.value = name
  await loadEnvVars()
}
async function envSave(key: string, value: string) {
  if (!envName.value) { toasts.error(t('envf.pickFile')); return }
  envSaving.value = true
  try {
    const out = await invoke<string>('dotenv_set', { dir: envDir.value, name: envName.value, key, value })
    toasts.success(out)
    envNewKey.value = ''
    envNewVal.value = ''
    await loadEnvVars()
    await loadEnvFiles()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    envSaving.value = false
  }
}
async function envDel(key: string) {
  if (!(await confirmDialog(t('envf.delConfirm', { key })))) return
  try {
    const out = await invoke<string>('dotenv_delete', { dir: envDir.value, name: envName.value, key })
    toasts.success(out)
    await loadEnvVars()
    await loadEnvFiles()
  } catch (e) {
    toasts.error(errText(e))
  }
}
// secret 行内联覆盖：✎ → 行内输入新值 → 保存（原值不回显——安全优先）
const envEditKey = ref('')
const envEditVal = ref('')
function startSecretEdit(key: string) {
  envEditKey.value = key
  envEditVal.value = ''
}
async function saveSecretEdit() {
  const k = envEditKey.value
  await envSave(k, envEditVal.value)
  envEditKey.value = ''
  envEditVal.value = ''
}
async function envApply(src: string) {
  const dst = '.env'
  if (!(await confirmDialog(t('envf.applyConfirm', { src, dst })))) return
  try {
    const out = await invoke<string>('dotenv_apply', { dir: envDir.value, src, dst })
    toasts.success(out)
    if (envName.value === dst) await loadEnvVars()
    await loadEnvFiles()
  } catch (e) {
    toasts.error(errText(e))
  }
}
const settings = useSettingsStore()
const projects = ref<ProjectWithState[]>([])
const loading = ref(false)
const scanning = ref(false)
const scanRoot = ref('')

// ===== 快速建站（M16，对标 Laragon Quick create）=====
const qcKind = ref<'laravel' | 'wp' | 'thinkphp' | 'codeigniter' | 'plain'>('laravel')
const qcName = ref('')
const qcBusy = ref(false)
async function quickCreate() {
  const name = qcName.value.trim()
  if (!name) return
  const parent = scanRoot.value.trim()
  if (!parent) {
    toasts.error(t('proj.qcNoParent'))
    return
  }
  qcBusy.value = true
  try {
    const p = await invoke<string>('project_quick_create', { kind: qcKind.value, name, parent })
    toasts.success(t('proj.qcDone', { path: p }))
    qcName.value = ''
    await scan()
    await maybeRegisterSite(name, p)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    qcBusy.value = false
  }
}

// 快速建站后一键注册本地站点（M18）：复用 save_site（nginx vhost + hosts 同步）
async function maybeRegisterSite(name: string, path: string) {
  const domain = `${name}.test`
  if (!(await confirmDialog(t('proj.qcSiteAsk', { domain })))) return
  try {
    await invoke('save_site', {
      site: {
        id: '',
        domain,
        server: 'nginx',
        root: path,
        port: 80,
        php: true,
        ssl: false,
        enabled: true,
        createdAt: Math.floor(Date.now() / 1000),
        template: qcKind.value === 'wp' ? 'wordpress' : qcKind.value === 'laravel' ? 'laravel' : qcKind.value === 'thinkphp' ? 'thinkphp' : 'none',
        mode: 'static',
        proxyPort: 0
      },
      sync_hosts: true
    })
    toasts.success(t('proj.qcSiteDone', { domain }))
    // M21：注册后自动探活（nginx :80）
    try {
      const pr = await invoke<{ ok: boolean; latencyMs: number | null }>('probe_port', {
        port: 80,
        http: true,
        path: '/',
        ssl: false
      })
      if (pr.ok) toasts.success(t('proj.qcSiteAlive', { domain, ms: pr.latencyMs ?? 0 }))
      else toasts.push(t('proj.qcSiteDead', { domain }), 'info')
    } catch {
      /* 探活失败不打断 */
    }
  } catch (e) {
    toasts.error(errText(e))
  }
}

// M44：从运行日志提取 dev server URL（Vite/CRA/Next 等首现地址）
const URL_RE = /https?:\/\/(?:localhost|127\.0\.0\.1):\d+(?:\/[^\s"']*)?/
const lastLogUrls = ref<Record<string, string>>({})
function urlFromLog(p: ProjectWithState): string | null {
  if (!p.running) return null
  const cached = (lastLogUrls.value ?? {})[p.id]
  if (cached) return cached.replace(/\/$/, '')
  const m = ((lastLogs.value ?? {})[p.id] ?? '').match(URL_RE)
  return m ? m[0].replace(/\/$/, '') : null
}
function openProjectUrl(p: ProjectWithState) {
  const url = urlFromLog(p)
  if (!url) return
  const m = url.match(/^https?:\/\/[^:]+:(\d+)/)
  invoke('open_site_url', { domain: 'localhost', port: m ? Number(m[1]) : 80, ssl: url.startsWith('https') }).catch((e) =>
    toasts.error(errText(e))
  )
}

const editing = ref<Project | null>(null)
const logFor = ref<ProjectWithState | null>(null)
const logText = ref('')
const logAuto = ref(false)
let logTimer: number | undefined

function setLogAuto(on: boolean) {
  if (logTimer) {
    window.clearInterval(logTimer)
    logTimer = undefined
  }
  if (on) {
    logTimer = window.setInterval(() => {
      if (logFor.value) viewLog(logFor.value)
    }, 2000)
  }
}

onBeforeUnmount(() => {
  if (elapsedTimer !== null) clearInterval(elapsedTimer)
})

onBeforeUnmount(() => setLogAuto(false))
// 运行中项目的最近一行日志摘要（随轮询刷新）
const lastLogs = ref<Record<string, string>>({})
let pollTimer: number | undefined

async function refreshLastLogs(list: ProjectWithState[]) {
  for (const p of list) {
    if (!p.running) {
      delete lastLogs.value[p.id]
      continue
    }
    try {
      const text = await invoke<string>('project_log', { id: p.id, lines: 8 })
      const lines = text.split('\n').map((l) => l.trim()).filter(Boolean)
      lastLogs.value[p.id] = lines.length ? lines[lines.length - 1] : ''
      const um = text.match(URL_RE)
      if (um) lastLogUrls.value[p.id] = um[0]
      else delete lastLogUrls.value[p.id]
    } catch {
      /* 忽略 */
    }
  }
}

interface GitStatusInfo {
  branch: string
  dirty: number
  isRepo: boolean
}
const gitInfo = ref<Record<string, GitStatusInfo>>({})
async function refreshGit(list: ProjectWithState[]) {
  if (!list.length) return
  try {
    const infos = await invoke<GitStatusInfo[]>('projects_git_status', { paths: list.map((p) => p.path) })
    const map: Record<string, GitStatusInfo> = {}
    list.forEach((p, i) => { map[p.id] = infos[i] ?? { branch: '', dirty: 0, isRepo: false } })
    gitInfo.value = map
  } catch {
    gitInfo.value = {}
  }
}

// M76：运行时长实时显示（startedAt 为秒，30s tick 刷新）
const nowTick = ref(Date.now())
let elapsedTimer: number | null = null
const fmtElapsed = (fromSec: number) => {
  const s = Math.max(0, Math.floor((nowTick.value - fromSec * 1000) / 1000))
  if (s < 60) return `${s}s`
  const m = Math.floor(s / 60)
  if (m < 60) return `${m}m`
  const h = Math.floor(m / 60)
  if (h < 24) return `${h}h ${m % 60}m`
  return `${Math.floor(h / 24)}d ${h % 24}h`
}

async function load() {
  loading.value = true
  try {
    projects.value = await invoke<ProjectWithState[]>('get_projects')
    refreshLastLogs(projects.value)
    refreshGit(projects.value)
  } finally {
    loading.value = false
  }
}

async function scan() {
  scanning.value = true
  try {
    projects.value = await invoke<ProjectWithState[]>('scan_projects', {
      root: scanRoot.value.trim() || null
    })
    refreshGit(projects.value)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    scanning.value = false
  }
}

async function browsePath() {
  const dir = await pickDirectory()
  if (dir && editing.value) editing.value.path = dir
}

function add() {
  editing.value = { id: '', name: '', path: '', type: 'manual', command: '', autoDetected: false }
  editingOriginal.value = JSON.stringify(editing.value)
}
function edit(p: ProjectWithState) {
  editing.value = {
    id: p.id,
    name: p.name,
    path: p.path,
    type: p.type,
    command: p.command,
    autoDetected: p.autoDetected
  }
  editingOriginal.value = JSON.stringify(editing.value)
}

// 未保存提醒：弹窗内容与打开时快照不一致时，关闭需确认
const editingOriginal = ref('')
const editingDirty = computed(
  () => !!editing.value && JSON.stringify(editing.value) !== editingOriginal.value
)
async function closeEditing() {
  if (editingDirty.value && !(await confirmDialog(t('projects.unsavedConfirm')))) return
  editing.value = null
}

async function save() {
  if (!editing.value) return
  try {
    await invoke('save_project', { project: editing.value })
    toasts.success(t('projects.saved'))
    editing.value = null
    await load()
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function del(p: ProjectWithState) {
  try {
    const saved: Project = {
      id: p.id,
      name: p.name,
      path: p.path,
      type: p.type,
      command: p.command,
      autoDetected: p.autoDetected
    }
    await invoke('delete_project', { id: p.id })
    await load()
    toasts.push(`${t('projects.deleted')}: ${p.name}`, 'info', {
      label: t('common.undo'),
      run: async () => {
        try {
          await invoke('save_project', { project: saved })
          await load()
        } catch (e) {
          toasts.error(errText(e))
        }
      }
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 项目右键菜单
function projectMenu(e: MouseEvent, p: ProjectWithState) {
  const items: ContextMenuItem[] = []
  items.push({ label: t('common.copyPath'), action: () => {
    void navigator.clipboard.writeText(p.path).catch(() => invoke('copy_text', { text: p.path }))
    toasts.success(t('common.copied'))
  } })
  if (p.command) {
    items.push({
      label: t('projects.copyCommand'),
      action: () => {
        void navigator.clipboard.writeText(p.command).catch(() => invoke('copy_text', { text: p.command }))
        toasts.success(t('common.copied'))
      }
    })
    items.push({
      label: p.running ? t('projects.stop') : t('projects.start'),
      action: () => (p.running ? stop(p) : start(p))
    })
  }
  items.push({ label: t('projects.log'), action: () => viewLog(p) })
  items.push({ label: t('projects.openTerminal'), action: () => {
    invoke('open_in_terminal', { path: p.path }).catch((err) => toasts.error(errText(err)))
  } })
  items.push({
    label: t('svc.reveal'),
    action: () => {
      invoke('reveal_path', { path: p.path }).catch((err) => toasts.error(String(err)))
    }
  })
  items.push({ label: t('common.delete'), danger: true, action: () => del(p) })
  showContextMenu(e, items)
}

async function start(p: ProjectWithState) {
  // node 项目依赖未安装时提示（J20：仅提醒，不代跑——仍可继续启动）
  if (p.type === 'node' && p.command) {
    try {
      await invoke('read_path', { path: `${p.path}/node_modules` })
    } catch {
      if (!(await confirmDialog(t('prj.installHint', { name: p.name })))) return
    }
  }
  try {
    await invoke('start_project', { id: p.id })
    toasts.success(`${p.name}: ${t('projects.started')}`)
    await load()
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function stop(p: ProjectWithState) {
  try {
    await invoke('stop_project', { id: p.id })
    toasts.success(`${p.name}: ${t('projects.stopped')}`)
    await load()
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function viewLog(p: ProjectWithState) {
  logFor.value = p
  logText.value = ''
  try {
    logText.value = (await invoke<string>('project_log', { id: p.id, lines: 300 })) || '—'
  } catch (e) {
    logText.value = errText(e)
  }
}

const typeIcon = (kind: string) =>
  ({ node: '⬢', php: '🐘', docker: '🐳', rust: '🦀', go: '🐹', git: '📦' }[kind] ?? '📁')

// 名称/路径搜索（J5）
const prjQuery = ref('')
// 收藏置顶（J1）
const pinned = computed(() => settings.settings.pinnedProjects ?? [])
const sortedProjects = computed(() => {
  const p = pinned.value
  if (!p.length) return filteredProjects.value
  return [...filteredProjects.value].sort(
    (a, b) => Number(p.includes(b.id)) - Number(p.includes(a.id))
  )
})
async function togglePin(id: string) {
  const cur = new Set(pinned.value)
  if (cur.has(id)) cur.delete(id)
  else cur.add(id)
  await settings.save({ pinnedProjects: [...cur] })
}

// 框架过滤（H7）：徽章集合 → chips 一键过滤
const fwFilter = ref('')
const fwOptions = computed(() => [...new Set(projects.value.map((p) => p.framework).filter((f): f is string => !!f))])
const filteredProjects = computed(() => {
  let list = projects.value
  if (fwFilter.value) list = list.filter((p) => p.framework === fwFilter.value)
  const q = prjQuery.value.trim().toLowerCase()
  if (q) list = list.filter((p) => p.name.toLowerCase().includes(q) || p.path.toLowerCase().includes(q))
  return list
})

onMounted(() => {
  elapsedTimer = window.setInterval(() => (nowTick.value = Date.now()), 30000)
  load()
  pollTimer = window.setInterval(load, 5000)
})
onBeforeUnmount(() => {
  if (pollTimer) window.clearInterval(pollTimer)
})
</script>

<template>
  <div class="card" style="padding: 12px 14px; margin-bottom: 12px">
    <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
      <h3 style="margin: 0; font-size: 13px">⚡ {{ t('proj.quickCreate') }}</h3>
      <select class="input" v-model="qcKind" style="width: 150px">
        <option value="laravel">Laravel</option>
        <option value="wp">WordPress</option>
        <option value="thinkphp">ThinkPHP</option>
        <option value="codeigniter">CodeIgniter</option>
        <option value="plain">{{ t('proj.qcPlain') }}</option>
      </select>
      <input
        class="input mono"
        v-model="qcName"
        :placeholder="t('proj.qcNamePh')"
        style="width: 200px"
        @keyup.enter="quickCreate"
      />
      <button class="btn sm primary" :disabled="qcBusy || !qcName.trim()" @click="quickCreate">
        <span v-if="qcBusy" class="spin"></span>{{ t('proj.qcGo') }}
      </button>
      <span class="muted" style="font-size: 11px">{{ t('proj.qcHint') }}</span>
    </div>
  </div>
  <div class="page-head">
    <h1>{{ t('nav.projects') }}</h1>
    <span class="spacer"></span>
    <input
      class="input mono"
      :placeholder="t('projects.scanPlaceholder')"
      v-model="scanRoot"
      style="width: 220px"
      @keyup.enter="scan"
    />
    <button class="btn sm" :disabled="scanning" @click="scan">
      <span v-if="scanning" class="spin"></span>
      {{ t('projects.scan') }}
    </button>
    <button class="btn primary sm" @click="add">{{ t('projects.add') }}</button>
  </div>

  <div class="muted" style="font-size: 11.5px; margin-bottom: 14px">{{ t('projects.scanHint') }}</div>

  <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px; align-items: center">
    <input class="input" :placeholder="t('projects.search')" v-model="prjQuery" style="width: 200px" />
    <template v-if="fwOptions.length">
    <button class="fw-chip" :class="{ on: fwFilter === '' }" @click="fwFilter = ''">{{ t('common.all') }}</button>
    <button v-for="fw in fwOptions" :key="fw" class="fw-chip" :class="{ on: fwFilter === fw }" @click="fwFilter = fw">{{ fw }}</button>
    </template>
  </div>

  <div v-if="projects.length && !sortedProjects.length" class="muted" style="text-align: center; padding: 20px 0; font-size: 12.5px; margin-bottom: 12px">
    {{ t('projects.noMatch') }}
  </div>
  <div class="card" v-if="sortedProjects.length" style="padding: 6px 12px">
    <div v-for="p in sortedProjects" :key="p.id" class="path-row" @contextmenu="projectMenu($event, p)">
      <button
        class="btn sm"
        style="padding: 0 4px; border: none; background: none; font-size: 13px"
        :title="pinned.includes(p.id) ? t('prj.unpin') : t('prj.pin')"
        @click="togglePin(p.id)"
      >{{ pinned.includes(p.id) ? '★' : '☆' }}</button>
      <span style="font-size: 15px">{{ typeIcon(p.type) }}</span>
      <span class="path" style="font-weight: 700">{{ p.name }}</span>
      <span class="tag info">{{ p.type }}</span>
      <span v-if="p.framework" class="tag" style="background: color-mix(in srgb, var(--accent) 16%, transparent); color: var(--accent); font-size: 10px">{{ p.framework }}</span>
      <span
        v-if="gitInfo[p.id]?.isRepo"
        class="tag mono"
        :title="gitInfo[p.id].dirty ? t('proj.gitDirty', { n: gitInfo[p.id].dirty }) : ''"
        style="font-size: 10px"
      >⑂ {{ gitInfo[p.id].branch || 'HEAD' }}<b v-if="gitInfo[p.id].dirty" style="color: var(--warn)"> ·{{ gitInfo[p.id].dirty }}</b></span>
      <span v-if="p.autoDetected" class="tag">{{ t('projects.autoBadge') }}</span>
      <span v-if="p.running" class="tag ok">● {{ t('projects.running') }} · {{ t('projects.pid') }} {{ p.running.pid }} · {{ fmtElapsed(p.running.startedAt) }}</span>
      <button
        v-if="urlFromLog(p)"
        class="btn sm mono"
        :title="t('projects.openUrl')"
        style="font-size: 10.5px; padding: 2px 8px"
        @click="openProjectUrl(p)"
      >↗ {{ urlFromLog(p)!.replace('http://', '').replace('https://', '') }}</button>
      <span class="muted mono" style="font-size: 11px; flex: 1; text-align: left">{{ p.path }}</span>
      <span class="mono muted" style="font-size: 11.5px">{{ p.command || '—' }}</span>
      <span
        v-if="p.running && lastLogs[p.id]"
        class="mono"
        style="font-size: 10.5px; max-width: 260px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap"
        :style="lastLogs[p.id].match(/error|fail|ERR|Error/i) ? 'color: var(--err)' : 'color: var(--text-3)'"
        :title="lastLogs[p.id]"
      >
        {{ lastLogs[p.id] }}
      </span>
      <button class="btn sm" :title="t('svc.reveal')" @click="invoke('reveal_path', { path: p.path }).catch((e) => toasts.error(String(e)))">📂</button>
      <button class="btn sm" title=".env" @click="openEnv(p)">🔑</button>
      <button v-if="p.command && !p.running" class="btn sm primary" @click="start(p)">
        {{ t('projects.start') }}
      </button>
      <button v-else-if="p.running" class="btn sm danger" @click="stop(p)">
        {{ t('projects.stop') }}
      </button>
      <button class="btn sm" @click="viewLog(p)">{{ t('projects.log') }}</button>
      <button class="btn sm" @click="edit(p)">{{ t('common.edit') }}</button>
      <button class="btn sm danger" @click="del(p)">✕</button>
    </div>
  </div>
  <div class="card" v-else>
    <EmptyState v-if="loading" kind="folder" :title="t('common.loading')" />
    <EmptyState v-else kind="folder" :title="t('projects.empty')" :hint="t('projects.emptyHint')">
      <button class="btn sm primary" :disabled="scanning" @click="scan">
        <span v-if="scanning" class="spin"></span>{{ t('projects.rescan') }}
      </button>
    </EmptyState>
  </div>

  <!-- 编辑 -->
  <Modal
    v-if="editing"
    :title="editing.id ? t('projects.edit') : t('projects.add')"
    @close="closeEditing"
  >
    <div style="display: flex; flex-direction: column; gap: 12px">
      <label style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 90px; flex: none">{{ t('projects.name') }}</span>
        <input class="input" v-model="editing.name" style="flex: 1" />
      </label>
      <label style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 90px; flex: none">{{ t('projects.path') }}</span>
        <input class="input mono" v-model="editing.path" placeholder="/Users/you/Projects/myapp" style="flex: 1" />
        <button class="btn sm" @click="browsePath">{{ t('sites.browse') }}</button>
      </label>
      <label style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 90px; flex: none">{{ t('projects.type') }}</span>
        <select class="input" v-model="editing.type" style="flex: 1">
          <option value="node">Node</option>
          <option value="php">PHP</option>
          <option value="docker">Docker</option>
          <option value="rust">Rust</option>
          <option value="go">Go</option>
          <option value="git">Git</option>
          <option value="manual">Manual</option>
        </select>
      </label>
      <label style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 90px; flex: none">{{ t('projects.command') }}</span>
        <input class="input mono" v-model="editing.command" placeholder="npm run dev" style="flex: 1" />
      </label>
    </div>
    <template #footer>
      <button class="btn" @click="closeEditing">{{ t('common.cancel') }}</button>
      <button class="btn primary" @click="save">{{ t('common.save') }}</button>
    </template>
  </Modal>

  <!-- 日志 -->
  <Modal
    v-if="logFor"
    :title="`${t('projects.log')} — ${logFor.name}`"
    :subtitle="logFor.command"
    @close="logFor = null"
  >
    <div class="log-box" style="max-height: 46vh">{{ logText }}</div>
    <template #footer>
      <label class="muted" style="display: flex; align-items: center; gap: 5px; font-size: 11.5px">
        <input type="checkbox" v-model="logAuto" @change="setLogAuto(logAuto)" /> {{ t('svc.auto') }}
      </label>
      <button class="btn" @click="viewLog(logFor)">{{ t('common.refresh') }}</button>
      <button class="btn" @click="logFor = null; setLogAuto(false); logAuto = false">
        {{ t('common.close') }}
      </button>
    </template>
  </Modal>

  <!-- ROADMAP B2（r17-59）：项目 .env 管理（脱敏读 + 行内增删改 + 配置集切换） -->
  <Modal v-if="envOpen" :title="t('envf.title', { name: envProject })" @close="envOpen = false">
    <div style="display: grid; gap: 12px">
      <div style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center">
        <span
          v-for="f in envFiles"
          :key="f.name"
          class="fw-chip"
          :class="{ on: envName === f.name }"
          style="opacity: f.exists ? 1 : 0.5"
          :title="f.exists ? t('envf.vars', { n: f.varCount }) : t('envf.notCreated')"
          @click="f.exists && selectEnvFile(f.name)"
        >{{ f.name }}{{ f.exists ? ' (' + f.varCount + ')' : '' }}</span>
      </div>
      <template v-if="envName">
        <table class="table mono" style="font-size: 12px">
          <tbody>
            <tr v-for="v in envVars" :key="v.key">
              <td style="width: 220px; font-weight: 600; user-select: text">
                <span v-if="v.secret" class="muted" style="margin-right: 4px">🔒</span>{{ v.key }}
              </td>
              <td style="user-select: text; word-break: break-all">
                <template v-if="envEditKey === v.key">
                  <input
                    v-model="envEditVal"
                    class="input mono"
                    style="width: 100%; font-size: 12px"
                    :placeholder="v.secret ? t('envf.newSecretPh') : v.value"
                    @keyup.enter="saveSecretEdit"
                  />
                </template>
                <template v-else-if="v.secret"><span class="muted">{{ v.value }}</span></template>
                <template v-else>{{ v.value }}</template>
              </td>
              <td style="width: 130px; text-align: right; white-space: nowrap">
                <template v-if="envEditKey === v.key">
                  <button class="btn sm primary" style="font-size: 10px; padding: 1px 7px" :disabled="envSaving" @click="saveSecretEdit">✓</button>
                  <button class="btn sm" style="font-size: 10px; padding: 1px 7px" @click="envEditKey = ''">✕</button>
                </template>
                <template v-else>
                  <button
                    class="btn sm"
                    style="font-size: 10px; padding: 1px 7px"
                    :title="v.secret ? t('envf.overwriteSecret') : t('env.editVar')"
                    @click="v.secret ? startSecretEdit(v.key) : envSave(v.key, v.value)"
                  >✎</button>
                  <button class="btn sm danger" style="font-size: 10px; padding: 1px 7px" :title="t('env.deleteVar')" @click="envDel(v.key)">🗑</button>
                </template>
              </td>
            </tr>
          </tbody>
        </table>
        <div v-if="!envVars.length" class="empty" style="font-size: 12px">{{ t('envf.empty') }}</div>
        <div style="display: flex; gap: 8px">
          <input v-model="envNewKey" class="input mono" placeholder="KEY" style="width: 200px" />
          <input v-model="envNewVal" class="input mono" :placeholder="t('envf.valuePh')" style="flex: 1" @keyup.enter="envNewKey && envSave(envNewKey, envNewVal)" />
          <button class="btn sm primary" :disabled="envSaving || !envNewKey.trim()" @click="envSave(envNewKey, envNewVal)">
            <span v-if="envSaving" class="spin"></span>{{ t('common.save') }}
          </button>
        </div>
        <div v-if="envFiles.filter((f) => f.exists && f.name !== '.env' && f.name !== '.env.example').length" style="border-top: 1px dashed var(--border); padding-top: 10px">
          <div class="muted" style="font-size: 11px; margin-bottom: 6px">{{ t('envf.switchTitle') }}</div>
          <div style="display: flex; gap: 8px; flex-wrap: wrap">
            <button
              v-for="f in envFiles.filter((x) => x.exists && x.name !== '.env' && x.name !== '.env.example')"
              :key="f.name"
              class="btn sm"
              @click="envApply(f.name)"
            >{{ t('envf.applyTo', { src: f.name }) }} → .env</button>
          </div>
        </div>
      </template>
      <p v-else class="muted" style="font-size: 12px; margin: 0">{{ t('envf.noFile') }}</p>
    </div>
  </Modal>
</template>

<style scoped>
.fw-chip {
  border: 1px solid var(--line);
  background: var(--bg-1);
  color: var(--text-2);
  border-radius: 999px;
  padding: 3px 12px;
  font-size: 11px;
  cursor: pointer;
}
.fw-chip.on {
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  border-color: var(--accent);
  color: var(--accent);
}
</style>
