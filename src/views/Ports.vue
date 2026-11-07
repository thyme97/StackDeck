<script setup lang="ts">
import { confirmDialog } from '../composables/confirm'
import { errText } from '../utils'
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore, useServicesStore } from '../stores/services'
import { useRouter } from 'vue-router'
import { useCopy } from '../composables/useCopy'
import { showContextMenu, type ContextMenuItem } from '../composables/contextMenu'
import { useSettingsStore } from '../stores/settings'
import { t } from '../i18n'
import type { PortEntry } from '../types'

const toasts = useToastStore()
const { copy } = useCopy()
const settings = useSettingsStore()
// WIN-KILLCMD：复制出的结束命令按平台分支（Windows taskkill /F /T 才能杀进程树）
const isWin = computed(() => settings.appInfo?.os === 'windows')
const killCmd = (pid: number) => (isWin.value ? `taskkill /F /T /PID ${pid}` : `kill -9 ${pid}`)

function isWatched(port: number) {
  return (settings.settings.watchedPorts ?? []).includes(port)
}
async function toggleWatch(port: number) {
  const cur = new Set(settings.settings.watchedPorts ?? [])
  if (cur.has(port)) cur.delete(port)
  else cur.add(port)
  await settings.save({ watchedPorts: [...cur] })
}

// 常见端口标注（技术名词不做 i18n）
// 端口右键菜单
// 监听列表导出 CSV（复制：端口/PID/用户/地址/进程）
async function exportPortsCsv() {
  if (!filtered.value.length) return
  const rows = ['port,pid,user,addr,command']
  for (const e of sortedWatchedFirst.value) {
    const esc = (v: string) => (/[",\n]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v)
    rows.push([e.port, e.pid, e.user, e.addr, esc(e.command)].join(','))
  }
  const csv = rows.join('\n')
  try {
    await navigator.clipboard.writeText(csv)
  } catch {
    await invoke('copy_text', { text: csv })
  }
  toasts.success(t('ports.exported', { n: String(entries.value.length) }))
}

// M88：通配监听地址（局域网/外网可达）安全提醒
const isPublicBind = (addr: string) => /^(\*|0\.0\.0\.0|\[::\]|::)/.test(addr.trim())

function portMenu(ev: MouseEvent, e: PortEntry) {
  const items: ContextMenuItem[] = [
    { label: t('ports.openBrowser'), action: () => { invoke('open_site_url', { domain: 'localhost', port: e.port, ssl: false }).catch((err) => toasts.error(errText(err))) } },
    { label: t('ports.copyUrl'), action: () => copy(`http://localhost:${e.port}`) },
    { label: t('ports.kill'), danger: true, action: () => kill(e) },
    { label: `PID ${e.pid}`, action: () => copy(String(e.pid)) },
    { label: t('ports.copyKill'), action: () => copy(killCmd(e.pid)) },
    { label: e.command, action: () => copy(e.command) }
  ]
  showContextMenu(ev, items)
}

const KNOWN_PORTS: Record<number, string> = {
  80: 'HTTP',
  443: 'HTTPS',
  3000: 'Node dev',
  3306: 'MySQL',
  5432: 'PostgreSQL',
  6379: 'Redis',
  8080: 'HTTP-alt',
  9000: 'PHP-FPM/MinIO',
  9200: 'Elasticsearch',
  27017: 'MongoDB',
  11211: 'Memcached',
  5672: 'AMQP',
  15672: 'RabbitMQ UI',
  8025: 'Mailpit',
  5173: 'Vite',
  7700: 'Meilisearch',
  8108: 'Typesense',
  8500: 'Consul'
}
// M22：托管服务端口 → 服务名映射（归属徽标）
const services = useServicesStore()
const svcPortMap = computed(() => {
  const m = new Map<number, string>()
  for (const g of services.groups) {
    for (const s of g.services) {
      for (const p of s.ports) m.set(p, s.id)
    }
  }
  return m
})
const svcOf = (port: number) => svcPortMap.value.get(port)

// M124：托管服务 tag 点击跳服务详情
const router = useRouter()
const jumpSvc = (id?: string) => {
  if (id) router.push({ path: '/services', query: { svc: id } })
}

const entries = ref<PortEntry[]>([])
const loading = ref(false)
const search = ref('')
const checkPort = ref<number | null>(null)
const checkResult = ref<PortEntry | null | 'invalid'>(null)
const autoRefresh = ref(true)
let timer: number | undefined

async function load() {
  loading.value = true
  try {
    entries.value = await invoke<PortEntry[]>('get_ports')
  } finally {
    loading.value = false
  }
}

// 表头排序（H26）：port/pid/process 三列，点击切换升/降序；未排序保持关注置顶
// M39：排序持久化
const LS_SORT = 'stackdeck.portsSort'
function loadSort(): { k: '' | 'port' | 'pid' | 'command'; d: number } {
  try {
    const raw = JSON.parse(localStorage.getItem(LS_SORT) ?? 'null')
    if (raw && ['port', 'pid', 'command'].includes(raw.k)) return { k: raw.k, d: raw.d === -1 ? -1 : 1 }
  } catch { /* ignore */ }
  return { k: '', d: 1 }
}
const initSort = loadSort()
const sortKey = ref<'' | 'port' | 'pid' | 'command' | 'addr'>(initSort.k)
const sortDir = ref(initSort.d)
function thSort(k: 'port' | 'pid' | 'command' | 'addr') {
  // M54：三态循环 升 → 降 → 清除（回扫描序）
  if (sortKey.value !== k) {
    sortKey.value = k
    sortDir.value = 1
  } else if (sortDir.value === 1) {
    sortDir.value = -1
  } else {
    sortKey.value = ''
    sortDir.value = 1
  }
  localStorage.setItem(LS_SORT, JSON.stringify({ k: sortKey.value, d: sortDir.value }))
}
const ind = (k: 'port' | 'pid' | 'command' | 'addr') => (sortKey.value === k ? (sortDir.value === 1 ? ' ▲' : ' ▼') : '')
const sortedWatchedFirst = computed(() => {
  const k = sortKey.value
  if (!k) return filtered.value
  return [...filtered.value].sort((a, b) => {
    const va = a[k] as string | number
    const vb = b[k] as string | number
    const cmp = typeof va === 'number' && typeof vb === 'number' ? va - vb : String(va).localeCompare(String(vb))
    return cmp * sortDir.value
  })
})
const watchedOnly = ref(false)
const managedOnly = ref(false)
const filtered = computed(() => {
  const q = search.value.trim().toLowerCase()
  const watchedSet = new Set(settings.settings.watchedPorts ?? [])
  let base = entries.value.filter(
    (e) => (!watchedOnly.value || watchedSet.has(e.port)) && (!managedOnly.value || svcPortMap.value.has(e.port))
  )
  base = base.filter(
    (e) =>
      !q ||
      e.command.toLowerCase().includes(q) ||
      String(e.port).includes(q) ||
      String(e.pid).includes(q) ||
      e.user.toLowerCase().includes(q) ||
      e.addr.toLowerCase().includes(q)
  )
  // 关注端口置顶
  return base.sort((a, b) => {
    const wa = watchedSet.has(a.port) ? 0 : 1
    const wb = watchedSet.has(b.port) ? 0 : 1
    return wa - wb || a.port - b.port
  })
})

async function doCheck() {
  const p = checkPort.value
  if (p == null || Number.isNaN(p) || p < 1 || p > 65535) {
    checkResult.value = 'invalid'
    return
  }
  checkResult.value = await invoke<PortEntry | null>('check_port', { port: p })
}

async function kill(e: PortEntry) {
  if (!await confirmDialog(t('ports.killConfirm', { cmd: e.command, pid: e.pid, port: e.port }))) return
  try {
    const r = await invoke<{ ok: boolean; output: string }>('kill_port', { port: e.port })
    if (r.ok) {
      toasts.success(`${t('ports.killed')}: ${e.command}:${e.port}`)
      // SIGKILL 后端口释放与 lsof 刷新有延迟，稍等再刷新列表
      await new Promise((r) => setTimeout(r, 500))
    } else {
      toasts.error(r.output)
    }
    await load()
  } catch (err) {
    toasts.error(errText(err))
  }
}

onMounted(() => {
  load()
  timer = window.setInterval(() => {
    if (autoRefresh.value) load()
  }, 5000)
})
onBeforeUnmount(() => {
  if (timer) window.clearInterval(timer)
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.ports') }}</h1>
    <span class="spacer"></span>
    <button class="btn sm" :disabled="!entries.length" :title="t('ports.export')" @click="exportPortsCsv">⤓ CSV</button>
    <label class="muted" style="display: flex; align-items: center; gap: 6px; font-size: 12px">
      <input type="checkbox" v-model="autoRefresh" />
      {{ t('ports.autoRefresh') }}
    </label>
    <button class="btn sm" :disabled="loading" @click="load()">
      <span v-if="loading" class="spin"></span>
      {{ t('common.refresh') }}
    </button>
  </div>

  <div class="card" style="margin-bottom: 14px; display: flex; gap: 10px; align-items: center; flex-wrap: wrap">
    <input class="input" :placeholder="t('common.search')" v-model="search" style="width: 220px" />
    <label class="muted" style="display: flex; align-items: center; gap: 5px; font-size: 11.5px; cursor: pointer">
      <input v-model="watchedOnly" type="checkbox" /> {{ t('ports.watchedOnly') }}
    </label>
        <label style="display: flex; gap: 4px; align-items: center; font-size: 12px; cursor: pointer">
          <input type="checkbox" v-model="managedOnly" />
          {{ t('ports.managedOnly') }}
        </label>
    <span style="flex: 1"></span>
    <input
      class="input mono"
      :placeholder="t('ports.checkPlaceholder')"
      type="number"
      v-model.number="checkPort"
      style="width: 160px"
      @keyup.enter="doCheck"
    />
    <button class="btn primary sm" @click="doCheck">{{ t('ports.check') }}</button>
  </div>

  <div v-if="checkResult === 'invalid'" class="toast error" style="position: static; margin-bottom: 12px; animation: none">
    1 – 65535
  </div>
  <div v-else-if="checkResult" class="toast" style="position: static; margin-bottom: 12px; animation: none; border-left-color: var(--err)">
    {{ t('ports.checkResult', { port: checkResult.port, result: t('ports.occupied') }) }} —
    {{ checkResult.command }} (pid {{ checkResult.pid }}, {{ checkResult.addr }})
  </div>
  <div v-else-if="checkResult === null && checkPort" class="toast success" style="position: static; margin-bottom: 12px; animation: none">
    {{ t('ports.checkResult', { port: checkPort, result: t('ports.free') }) }}
  </div>

  <div class="card" style="padding: 6px 12px">
    <table class="table mono" v-if="filtered.length">
      <thead>
        <tr>
          <th style="width: 132px; cursor: pointer" @click="thSort('port')">{{ t('ports.port') }}{{ ind('port') }}</th>
          <th style="cursor: pointer" @click="thSort('addr')">{{ t('ports.address') }}{{ ind('addr') }}</th>
          <th style="cursor: pointer" @click="thSort('command')">{{ t('ports.process') }}{{ ind('command') }}</th>
          <th style="width: 100px; cursor: pointer" @click="thSort('pid')">{{ t('ports.pid') }}{{ ind('pid') }}</th>
          <th style="width: 110px">{{ t('ports.user') }}</th>
          <th style="width: 90px"></th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="e in sortedWatchedFirst"
          :key="e.port + '-' + e.pid"
          :style="isWatched(e.port) ? 'background: color-mix(in srgb, var(--accent) 5%, transparent)' : ''"
          @contextmenu="portMenu($event, e)"
        >
          <td style="font-weight: 700; white-space: nowrap">
            <span
              v-if="svcOf(e.port)"
              class="tag ok"
              style="font-size: 9.5px; margin-right: 6px; cursor: pointer"
              :title="t('ports.svcJump')"
              @click="jumpSvc(svcOf(e.port))"
            >{{ svcOf(e.port) }}</span>
            <button
              class="btn sm"
              style="padding: 0 5px; border: none; background: none; font-size: 13px"
              :title="isWatched(e.port) ? '取消关注' : '关注此端口'"
              @click="toggleWatch(e.port)"
            >
              {{ isWatched(e.port) ? '★' : '☆' }}
            </button>
            {{ e.port }}
            <span v-if="KNOWN_PORTS[e.port]" class="tag info" style="font-size: 10px; margin-left: 4px">
              {{ KNOWN_PORTS[e.port] }}
            </span>
          </td>
          <td>
            <span class="mono" style="font-size: 11.5px">{{ e.addr }}</span>
            <span v-if="isPublicBind(e.addr)" class="tag warn" style="font-size: 9px; margin-left: 4px" :title="t('ports.publicBind')">⚠</span>
          </td>
          <td>{{ e.command }}</td>
          <td>{{ e.pid }}</td>
          <td>{{ e.user }}</td>
          <td style="text-align: right">
            <button class="btn sm danger" @click="kill(e)">{{ t('ports.kill') }}</button>
          </td>
        </tr>
      </tbody>
    </table>
    <EmptyState v-else kind="plug" :title="t('ports.noPorts')" />
  </div>
</template>
