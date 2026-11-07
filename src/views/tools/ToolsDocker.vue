<script setup lang="ts">
// Docker 只读浏览（F5）：容器表 + 日志 tail
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'
import { confirmDialog } from '../../composables/confirm'
import { withTask } from '../../composables/tasks'
import { useCopy } from '../../composables/useCopy'
import EmptyState from '../../components/EmptyState.vue'
import Modal from '../../components/Modal.vue'

const toasts = useToastStore()
const { copy } = useCopy()

interface ContainerInfo {
  id: string
  name: string
  image: string
  state: string
  status: string
  ports: string
}

const items = ref<ContainerInfo[]>([])
const selected = ref('')
const logs = ref('')
const loading = ref(false)
const logLoading = ref(false)
const logsOfLabel = ref('')

// 日志跟随（K5）：2s 重拉 + 滚底
const followName = ref('')
let followTimer: number | undefined
const logBox = ref<HTMLElement | null>(null)
async function pollLogs() {
  if (!followName.value) return
  try {
    const cfg = composeProjs.value.find((p) => p.name === followName.value)?.configFiles
    const isCompose = logsOfLabel.value.includes('Compose')
    const text = isCompose
      ? await invoke<string>('docker_compose_logs', { name: followName.value, configFiles: cfg ?? '', tail: 60 })
      : await invoke<string>('docker_logs', { name: followName.value, tail: 60 })
    logs.value = text
    await new Promise((r) => setTimeout(r, 0))
    if (logBox.value) logBox.value.scrollTop = logBox.value.scrollHeight
  } catch {
    /* 轮询失败静默 */
  }
}
function toggleFollow() {
  if (followTimer) {
    window.clearInterval(followTimer)
    followTimer = undefined
    followName.value = ''
  } else {
    followName.value = selected.value
    followTimer = window.setInterval(pollLogs, 2000)
    pollLogs()
  }
}

// 容器资源占用（L5）
const statsMap = ref<Record<string, { cpu: string; mem: string }>>({})
async function loadStats() {
  try {
    const list = await invoke<{ name: string; cpu: string; mem: string }[]>('docker_container_stats')
    const m: Record<string, { cpu: string; mem: string }> = {}
    for (const c of list) m[c.name] = { cpu: c.cpu, mem: c.mem }
    statsMap.value = m
  } catch {
    statsMap.value = {}
  }
}

// daemon 状态（J9）
const daemon = ref<{ installed: boolean; ok: boolean } | null>(null)
async function loadDaemon() {
  try {
    const [installed, ok] = await invoke<[boolean, boolean]>('docker_daemon_status')
    daemon.value = { installed, ok }
  } catch {
    daemon.value = null
  }
}

// 容器详情（H18）
interface ContainerDetail {
  name: string
  image: string
  state: string
  startedAt: string
  restartPolicy: string
  ports: string[]
  mounts: string[]
  networks: string[]
}
const detail = ref<ContainerDetail | null>(null)
const detailLoading = ref(false)
async function viewDetail(name: string) {
  detailLoading.value = true
  try {
    detail.value = await invoke<ContainerDetail>('docker_container_detail', { name })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    detailLoading.value = false
  }
}

async function load() {
  loading.value = true
  try {
    items.value = await invoke<ContainerInfo[]>('docker_containers')
    loadStats()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

// Compose 项目浏览（F20）
interface ComposeProject {
  name: string
  status: string
  configFiles: string
}
const composeProjs = ref<ComposeProject[]>([])
const selProject = ref('')
const projContainers = ref<ContainerInfo[]>([])
const projLoading = ref(false)

async function loadCompose() {
  try {
    composeProjs.value = await invoke<ComposeProject[]>('compose_projects')
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 全部启动（BATCH-1）：循环 Compose 项目 start（up -d），withTask 长操作反馈 + 单项失败不中断
const startAllBusy = ref(false)
async function startAllCompose() {
  if (!composeProjs.value.length) return
  if (!(await confirmDialog(t('docker.startAllConfirm', { n: composeProjs.value.length })))) return
  startAllBusy.value = true
  try {
    await withTask(t('docker.startAll'), async () => {
      let ok = 0
      for (const p of composeProjs.value) {
        try {
          await invoke('docker_compose_action', {
            name: p.name,
            action: 'start',
            configFiles: p.configFiles ?? ''
          })
          ok++
        } catch (e) {
          toasts.error(`${p.name}: ${errText(e)}`)
        }
      }
      toasts.success(t('docker.startAllDone', { ok, n: composeProjs.value.length }))
      await loadCompose()
    })
  } finally {
    startAllBusy.value = false
  }
}

async function pickProject(name: string) {
  selProject.value = name
  projLoading.value = true
  try {
    projContainers.value = await invoke<ContainerInfo[]>('compose_project_containers', { name })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    projLoading.value = false
  }
}

// 容器操作（F22）
const actBusy = ref('')

async function containerAct(name: string, action: 'start' | 'stop' | 'restart') {
  if (!(await confirmDialog(t('docker.actConfirm', { action, name })))) return
  actBusy.value = name
  try {
    await invoke('docker_container_action', { name, action })
    toasts.success(t('docker.actDone', { action, name }))
    await load()
    if (selProject.value) await pickProject(selProject.value)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    actBusy.value = ''
  }
}

// Compose 项目级操作（H1）：start=up -d / stop / restart；stop/restart 需确认
async function composeAct(name: string, action: 'start' | 'stop' | 'restart') {
  if (action !== 'start' && !(await confirmDialog(t('docker.composeActConfirm', { action, name })))) return
  const cfg = composeProjs.value.find((p) => p.name === name)?.configFiles ?? ''
  actBusy.value = name
  try {
    await invoke('docker_compose_action', { name, action, configFiles: cfg })
    toasts.success(t('docker.composeActDone', { action, name }))
    await loadCompose()
    await pickProject(name)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    actBusy.value = ''
  }
}

async function viewLogs(name: string) {
  selected.value = name
  logLoading.value = true
  logsOfLabel.value = t('docker.logsOf', { name })
  try {
    logs.value = await invoke<string>('docker_logs', { name, tail: 60 })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    logLoading.value = false
  }
}

// Compose 项目日志（H3）
async function composeViewLogs(name: string) {
  const cfg = composeProjs.value.find((p) => p.name === name)?.configFiles ?? ''
  selected.value = name
  logLoading.value = true
  logsOfLabel.value = t('docker.composeLogsOf', { name })
  try {
    logs.value = await invoke<string>('docker_compose_logs', { name, configFiles: cfg, tail: 60 })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    logLoading.value = false
  }
}

onBeforeUnmount(() => {
  if (followTimer) window.clearInterval(followTimer)
})
onMounted(() => {
  load()
  loadCompose()
  loadDaemon()
  loadStats()
})
</script>

<template>
  <div class="card">
    <h3>{{ t('docker.title') }}</h3>
    <div v-if="daemon && daemon.installed && !daemon.ok" class="tag warn" style="display: inline-block; font-size: 11.5px; padding: 5px 10px; margin-bottom: 8px">
      ⚠ Docker daemon 未运行——启动 Docker Desktop 后可浏览与操作容器
    </div>
    <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('docker.hint') }}</div>
    <div style="display: flex; gap: 8px; margin-bottom: 10px">
      <button class="btn sm primary" :disabled="loading" @click="load">
        <span v-if="loading" class="spin"></span>
        {{ t('common.refresh') }}
      </button>
    </div>

    <!-- Compose 项目（F20） -->
    <div v-if="composeProjs.length" style="margin-bottom: 10px">
      <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 6px">
        <span class="muted" style="font-size: 11px">{{ t('docker.composeProjects') }} ({{ composeProjs.length }})</span>
        <span style="flex: 1"></span>
        <button class="btn sm" :disabled="startAllBusy" style="font-size: 10px" @click="startAllCompose">
          <span v-if="startAllBusy" class="spin"></span>
          {{ t('docker.startAll') }}
        </button>
      </div>
      <div style="display: flex; gap: 6px; flex-wrap: wrap">
        <button
          v-for="cp in composeProjs"
          :key="cp.name"
          class="chip"
          :class="{ on: selProject === cp.name }"
          style="font-size: 11px"
          :title="cp.status"
          @click="pickProject(cp.name)"
        >
          {{ cp.name }}
        </button>
      </div>
      <div v-if="selProject" style="margin-top: 8px">
        <div class="muted" style="font-size: 11px; margin-bottom: 4px; display: flex; align-items: center; gap: 6px">
          <span style="flex: 1">{{ selProject }} · {{ projContainers.length }} {{ t('docker.containersOf') }}</span>
          <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :disabled="actBusy !== ''" @click="composeAct(selProject, 'start')">▶ start</button>
          <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :disabled="actBusy !== ''" @click="composeAct(selProject, 'restart')">↻</button>
          <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :disabled="actBusy !== ''" @click="composeAct(selProject, 'stop')">■</button>
          <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :disabled="actBusy !== ''" @click="composeViewLogs(selProject)">{{ t('docker.logs') }}</button>
        </div>
        <div v-for="c in projContainers" :key="c.id" class="mono" style="display: flex; gap: 8px; font-size: 11px; padding: 2px 0">
          <span class="tag" :class="c.state === 'running' ? 'ok' : ''" style="font-size: 9px; padding: 1px 5px">{{ c.state }}</span>
          <span>{{ c.name }}</span>
          <span class="muted">{{ c.image }}</span>
          <button class="btn sm" style="font-size: 9px; padding: 1px 6px" @click="viewDetail(c.name)">{{ t('docker.detail') }}</button>
          <button class="btn sm" style="font-size: 9px; padding: 1px 6px" @click="viewLogs(c.name)">{{ t('docker.logs') }}</button>
          <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :disabled="actBusy !== ''" @click="containerAct(c.name, 'restart')">↻</button>
        </div>
      </div>
    </div>

    <div v-if="items.length" class="dk-tablewrap">
      <table class="mono">
        <thead>
          <tr>
            <th>{{ t('docker.name') }}</th>
            <th>{{ t('docker.image') }}</th>
            <th style="width: 90px">{{ t('docker.state') }}</th>
            <th style="width: 130px">{{ t('docker.stats') }}</th>
            <th>{{ t('docker.ports') }}</th>
            <th>{{ t('docker.status') }}</th>
            <th style="width: 60px"></th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in items" :key="c.id">
            <td>{{ c.name }}</td>
            <td :title="c.image">{{ c.image.length > 30 ? c.image.slice(0, 30) + '…' : c.image }}</td>
            <td>
              <span class="tag" :class="c.state === 'running' ? 'ok' : ''" style="font-size: 10px">{{ c.state }}</span>
            </td>
            <td class="muted" style="font-size: 10.5px; white-space: nowrap">
              {{ statsMap[c.name]?.cpu ?? '—' }}<template v-if="statsMap[c.name]"> · {{ statsMap[c.name]?.mem.split(' / ')[0] }}</template>
            </td>
            <td :title="c.ports" style="max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">
              {{ c.ports || '—' }}
            </td>
            <td class="muted" style="font-size: 10.5px">{{ c.status }}</td>
            <td style="white-space: nowrap">
              <button class="btn sm" @click="viewDetail(c.name)">{{ t('docker.detail') }}</button>
              <button class="btn sm" @click="viewLogs(c.name)">{{ t('docker.logs') }}</button>
              <button class="btn sm" :disabled="actBusy !== ''" @click="containerAct(c.name, c.state === 'running' ? 'stop' : 'start')">
                {{ c.state === 'running' ? '■' : '▶' }}
              </button>
              <button class="btn sm" :disabled="actBusy !== ''" @click="containerAct(c.name, 'restart')">↻</button>
            </td>
          </tr>
        </tbody>
      </table>
    </div>
    <EmptyState v-else kind="key" :title="loading ? t('common.loading') : t('docker.noContainers')" />

    <template v-if="selected">
      <div class="muted" style="font-size: 11px; margin: 10px 0 4px">
        {{ logsOfLabel }}
        <button class="btn sm" style="margin-left: 8px" @click="copy(logs)">{{ t('common.copy') }}</button>
        <button class="btn sm" :class="{ primary: followTimer }" @click="toggleFollow">
          {{ followTimer ? '⏸' : '▶' }} {{ t('files.follow') }}
        </button>
      </div>
      <div ref="logBox" class="log-box mono" style="padding: 10px; max-height: 300px; overflow: auto; white-space: pre-wrap; word-break: break-all">
        {{ logs || (logLoading ? t('common.loading') : '—') }}
      </div>
    </template>
  </div>

    <Modal v-if="detail" :title="t('docker.detailOf', { name: detail.name })" @close="detail = null">
      <div class="mono" style="font-size: 12px; display: grid; gap: 6px">
        <div>🐳 {{ detail.image }} · {{ detail.state }}</div>
        <div><span class="muted">{{ t('docker.detailRestart') }}:</span> {{ detail.restartPolicy }}</div>
        <div><span class="muted">{{ t('docker.detailStartedAt') }}:</span> {{ detail.startedAt || '—' }}</div>
        <div><span class="muted">{{ t('docker.detailPorts') }}:</span><template v-if="detail.ports.length"><div v-for="pt in detail.ports" :key="pt" style="padding-left: 12px">{{ pt }}</div></template><span v-else> —</span></div>
        <div><span class="muted">{{ t('docker.detailMounts') }}:</span><template v-if="detail.mounts.length"><div v-for="m in detail.mounts" :key="m" style="padding-left: 12px">{{ m }}</div></template><span v-else> —</span></div>
        <div><span class="muted">{{ t('docker.detailNetworks') }}:</span> {{ detail.networks.join(', ') || '—' }}</div>
      </div>
    </Modal>

</template>

<style scoped>
.dk-tablewrap {
  border: 1px solid var(--line);
  border-radius: 10px;
  overflow: auto;
  background: var(--bg-1);
}
table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11.5px;
}
th {
  background: var(--bg-2);
  color: var(--text-3);
  text-align: left;
  padding: 6px 10px;
  border-bottom: 1px solid var(--line);
  white-space: nowrap;
  font-weight: 600;
}
td {
  padding: 6px 10px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
}
tbody tr:hover {
  background: var(--bg-2);
}
.chip {
  border: 1px solid var(--line);
  background: var(--bg-1);
  color: var(--text-2);
  border-radius: 999px;
  padding: 3px 12px;
  font-size: 11px;
  cursor: pointer;
}
.chip.on {
  background: var(--accent-soft, color-mix(in srgb, var(--accent) 14%, transparent));
  border-color: var(--accent);
  color: var(--accent);
}
</style>
