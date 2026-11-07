<script setup lang="ts">
import { confirmDialog } from '../composables/confirm'
import { withTask } from '../composables/tasks'
import { errText } from '../utils'
import { toCsv } from '../utils'
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { pickDirectory } from '../api/dialog'
import { useSitesStore } from '../stores/sites'
import { useSettingsStore } from '../stores/settings'
import { useServicesStore, useToastStore } from '../stores/services'
import { showContextMenu, type ContextMenuItem } from '../composables/contextMenu'
import { t } from '../i18n'
import type { CertEntry, ProbeResult, Site } from '../types'
import Modal from '../components/Modal.vue'
import EmptyState from '../components/EmptyState.vue'

const sites = useSitesStore()
const services = useServicesStore()
const toasts = useToastStore()
const settingsStore = useSettingsStore()
// WIN-HOSTS2：hosts 相关文案平台化（/etc/hosts mac 专属路径，Windows 显示中性 hosts 文件）
const isWin = computed(() => settingsStore.appInfo?.os === 'windows')
const syncHostsLabel = computed(() => t(isWin.value ? 'sites.syncHostsWin' : 'sites.syncHosts'))
const syncHostsHint = computed(() => `${syncHostsLabel.value} — ${saveHintText.value}`)
const saveHintText = computed(() => (isWin.value ? t('hosts.saveHintWin') : t('hosts.saveHint')))

// PHP 站点依赖 php-fpm：未运行时站点行显示警告（否则访问会 502）
const phpRunning = () => services.byId('php')?.running === true

// 站点探活结果：siteId → result
const probeMap = ref<Record<string, ProbeResult>>({})
const probingId = ref('')

// hosts 注册状态
const hostDomains = ref<Set<string>>(new Set())
const syncingHosts = ref(false)

// SSL 证书到期信息：domain → CertEntry
const certMap = ref<Record<string, CertEntry>>({})
const certTag = (s: Site) => {
  const c = certMap.value[s.domain]
  if (!c) return { cls: '', title: '' }
  if (c.expired) return { cls: 'err', title: t('sites.certExpired', { date: c.endDate }) }
  if (c.expiringSoon) return { cls: 'warn', title: t('sites.certExpiring', { date: c.endDate }) }
  return { cls: '', title: t('sites.certOk', { date: c.endDate }) }
}

async function loadCerts() {
  try {
    const list = await invoke<CertEntry[]>('certs_list')
    const m: Record<string, CertEntry> = {}
    for (const c of list) m[c.domain] = c
    certMap.value = m
  } catch {
    certMap.value = {}
  }
}

async function loadHostDomains() {
  try {
    const hf = await invoke<{ entries: { ip: string; hostname: string; aliases: string[] }[] }>('read_hosts')
    const set = new Set<string>()
    for (const e of hf.entries) {
      set.add(e.hostname)
      for (const a of e.aliases) set.add(a)
    }
    hostDomains.value = set
  } catch {
    hostDomains.value = new Set()
  }
}

async function syncHostsNow() {
  syncingHosts.value = true
  try {
    await withTask(t('sites.syncHostsNow'), async () => {
      await invoke('sync_sites_hosts_cmd')
      toasts.success(t('sites.synced'))
      await loadHostDomains()
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    syncingHosts.value = false
  }
}

const inHosts = (s: Site) => hostDomains.value.has(s.domain)

async function probeSite(s: Site) {
  probingId.value = s.id
  try {
    probeMap.value[s.id] = await invoke<ProbeResult>('probe_port', {
      port: s.port,
      http: true,
      path: '/',
      ssl: s.ssl
    })
  } catch (e) {
    probeMap.value[s.id] = { ok: false, kind: 'http', latencyMs: null, status: null, error: String(e) }
  } finally {
    probingId.value = ''
  }
}

// 站点批量探活（H2）：逐站 probe_port，徽章随 probeMap 实时更新，结束汇总 toast
const probingAll = ref(false)

// 站点搜索过滤（H5）：域名/路径匹配
const query = ref('')
const filteredSites = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return sites.sites
  return sites.sites.filter((s) => s.domain.toLowerCase().includes(q) || s.root.toLowerCase().includes(q))
})
async function probeAll() {
  if (probingAll.value) return
  probingAll.value = true
  let ok = 0
  let fail = 0
  try {
    for (const s of sites.sites) {
      probingId.value = s.id
      try {
        const r = await invoke<ProbeResult>('probe_port', { port: s.port, http: true, path: '/', ssl: s.ssl })
        probeMap.value[s.id] = r
        if (r.ok) ok++
        else fail++
      } catch {
        probeMap.value[s.id] = { ok: false, kind: 'http', latencyMs: null, status: null, error: 'probe failed' }
        fail++
      }
    }
    toasts.success(t('sites.probeAllDone', { ok, fail }))
  } finally {
    probingAll.value = false
    probingId.value = ''
  }
}

const editing = ref<Site | null>(null)
const syncHosts = ref(true)
const showConf = ref(false)
const confText = ref('')
const confDomain = ref('')
const confSite = ref<Site | null>(null)

function emptySite(): Site {
  return {
    id: '',
    domain: '',
    server: 'nginx',
    root: '',
    port: 80,
    php: false,
    ssl: false,
    enabled: true,
    createdAt: 0,
    template: 'none',
    mode: 'static',
    proxyPort: 0
  }
}

async function browseRoot() {
  const dir = await pickDirectory()
  if (dir && editing.value) editing.value.root = dir
}

function add() {
  editing.value = { ...emptySite(), template: 'none' }
  editingOriginal.value = JSON.stringify(editing.value)
  syncHosts.value = true
}
function edit(s: Site) {
  editing.value = { ...s, template: s.template || 'none' }
  editingOriginal.value = JSON.stringify(editing.value)
  syncHosts.value = false
}

// 页头语法检查（K4）：nginx -t 全局检查
const confChecking = ref(false)
async function checkConfAll() {
  confChecking.value = true
  try {
    const out = await invoke<string>('site_conf_test', { server: 'nginx' })
    out.includes('✓') ? toasts.success(out) : toasts.error(out)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    confChecking.value = false
  }
}

// 访问日志分析（L3）
interface AccessLogStats {
  ips: [string, number][]
  paths: [string, number][]
  statuses: [string, number][]
  total: number
  unparsed: number
}
const logStats = ref<AccessLogStats | null>(null)
const logStatsDomain = ref('')
const analyzeLines = ref(1000)
async function analyzeSite(s: Site) {
  const path = logPath(s.domain, 'access')
  if (!path) return
  logStatsDomain.value = s.domain
  try {
    logStats.value = await invoke<AccessLogStats>('analyze_access_log', { path, lines: analyzeLines.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
// Top 统计导出 CSV（L15）
function exportStats(rows: [string, number][], label: string) {
  const csv = toCsv(['type', label, 'count'], rows.map(([k, n]) => [label, k, String(n)]))
  void navigator.clipboard.writeText(csv).catch(() => invoke('copy_text', { text: csv }))
  toasts.success(t('common.copied'))
}

async function reanalyze() {
  if (!logStatsDomain.value) return
  const path = logPath(logStatsDomain.value, 'access')
  if (!path) return
  try {
    logStats.value = await invoke<AccessLogStats>('analyze_access_log', { path, lines: analyzeLines.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// SSL 证书点击重签（K1）：mkcert 覆盖生成
async function regenCert(s: Site) {
  if (!(await confirmDialog(t('sites.sslRegenConfirm', { domain: s.domain })))) return
  try {
    await sites.generateCert(s.domain)
    await loadCerts()
    toasts.success(t('sites.sslRegenDone', { domain: s.domain }))
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 站点批量启停（H22）：循环 store.toggle，nginx conf/Hosts 随单站 toggle 同步
const bulkBusy = ref(false)
async function bulkToggle(enable: boolean) {
  const targets = sites.sites.filter((s) => s.enabled !== enable)
  if (!targets.length) {
    toasts.success(t('sites.bulkNone'))
    return
  }
  const op = enable ? t('sites.bulkEnable') : t('sites.bulkDisable')
  if (!(await confirmDialog(t('sites.bulkConfirm', { n: targets.length, op })))) return
  bulkBusy.value = true
  try {
    for (const s of targets) await sites.toggle(s.id)
    toasts.success(t('sites.bulkDone', { n: targets.length }))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    bulkBusy.value = false
  }
}

// 克隆（H15）：复制 root/模板/端口/服务器/SSL 到新站点弹窗——域名留空强制填写，保存时生成新 id
function clone(s: Site) {
  editing.value = { ...s, id: '', domain: '', createdAt: 0, enabled: true, template: s.template || 'none' }
  editingOriginal.value = JSON.stringify(editing.value)
  syncHosts.value = true
  toasts.success(t('sites.cloneHint'))
}

// 未保存提醒：弹窗内容与打开时快照不一致时，关闭需确认
const editingOriginal = ref('')
const editingDirty = computed(
  () => !!editing.value && JSON.stringify(editing.value) !== editingOriginal.value
)
async function closeEditing() {
  if (editingDirty.value && !(await confirmDialog(t('sites.unsavedConfirm')))) return
  editing.value = null
}

async function save() {
  if (!editing.value) return
  if (editing.value.mode === 'proxy' && (editing.value.proxyPort < 1 || editing.value.proxyPort > 65535)) {
    toasts.error(t('sites.proxyPortRule'))
    return
  }
  try {
    await sites.save(editing.value, syncHosts.value)
    editing.value = null
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function del(s: Site) {
  try {
    const saved = { ...s }
    await sites.remove(s.id, syncHosts.value)
    // 可撤销：6 秒内可从 toast 恢复
    toasts.push(`${t('sites.deleted')}: ${s.domain}`, 'info', {
      label: t('common.undo'),
      run: async () => {
        try {
          await sites.save(saved, false)
        } catch (e) {
          toasts.error(errText(e))
        }
      }
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 站点日志（G7）：nginx vhost 约定路径；WIN-SITELOG 日志目录由后端按平台解析（Windows 找不到为 null → 菜单隐藏日志项）
const logDir = ref<string | null>(null)
const logFile = ref('')
const logPath = (domain: string, kind: 'access' | 'error') =>
  logDir.value ? `${logDir.value}/${domain}.${kind}.log` : null
function siteLog(s: Site, kind: 'access' | 'error') {
  const p = logPath(s.domain, kind)
  if (!p) return
  logFile.value = p
}

// 站点右键菜单
// 快速启停（H28）：右键项 + ON/OFF 徽章点击
async function quickToggle(s: Site) {
  try {
    await sites.toggle(s.id)
    toasts.success(t(s.enabled ? 'sites.disableAction' : 'sites.enableAction', { domain: s.domain }))
  } catch (e) {
    toasts.error(errText(e))
  }
}

function siteMenu(e: MouseEvent, s: Site) {
  const items: ContextMenuItem[] = [
    { label: t('sites.open'), action: () => openSite(s) },
    { label: t('svc.probe'), action: () => probeSite(s) },
    { label: s.enabled ? t('sites.disableAction') : t('sites.enableAction'), action: () => quickToggle(s) },
    ...(logDir.value
      ? [
          { label: t('sites.errorLog'), action: () => siteLog(s, 'error') },
          { label: t('sites.accessLog'), action: () => siteLog(s, 'access') },
          { label: t('sites.logAnalyze'), action: () => analyzeSite(s) }
        ]
      : []),
    { label: t('common.copyPath'), action: () => {
      void navigator.clipboard.writeText(s.root).catch(() => invoke('copy_text', { text: s.root }))
      toasts.success(t('common.copied'))
    } },
    { label: t('sites.copyUrl'), action: () => {
      const url = `${s.ssl ? 'https' : 'http'}://${s.domain}${s.port !== 80 && s.port !== 443 ? ':' + s.port : ''}`
      void navigator.clipboard.writeText(url).catch(() => invoke('copy_text', { text: url }))
      toasts.success(t('common.copied'))
    } },
    { label: t('sites.clone'), action: () => clone(s) },
    {
      label: t('svc.reveal'),
      action: () => {
        invoke('reveal_path', { path: s.root }).catch((err) => toasts.error(String(err)))
      }
    },
    { label: t('common.delete'), danger: true, action: () => del(s) }
  ]
  showContextMenu(e, items)
}

async function viewConf(s: Site) {
  try {
    confText.value = await invoke<string>('get_site_conf', { id: s.id })
    confDomain.value = s.domain
    confSite.value = s
    showConf.value = true
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function runConfTest() {
  const server = confSite.value?.server ?? 'nginx'
  const out = await invoke<string>('site_conf_test', { server })
  out.startsWith('✓') ? toasts.success(out) : toasts.error(out)
}

async function copyConf() {
  try {
    await navigator.clipboard.writeText(confText.value)
    toasts.success(t('sites.confCopied'))
  } catch {
    await invoke('copy_text', { text: confText.value })
    toasts.success(t('sites.confCopied'))
  }
}

function openSite(s: Site) {
  invoke('open_site_url', { domain: s.domain, port: s.port, ssl: s.ssl }).catch((e) =>
    toasts.error(String(e))
  )
}

// ---- 拖拽排序 ----
const dragId = ref('')
const overId = ref('')
function onDragStart(s: Site, e: DragEvent) {
  dragId.value = s.id
  e.dataTransfer?.setData('text/plain', s.id)
}
function onDragOver(s: Site) {
  overId.value = s.id
}
async function onDrop(s: Site) {
  const from = dragId.value
  overId.value = ''
  dragId.value = ''
  if (!from || from === s.id) return
  const list = [...sites.sites]
  const fi = list.findIndex((x) => x.id === from)
  const ti = list.findIndex((x) => x.id === s.id)
  if (fi < 0 || ti < 0) return
  const [moved] = list.splice(fi, 1)
  list.splice(ti, 0, moved)
  try {
    await invoke('sites_reorder', { ids: list.map((x) => x.id) })
    await sites.load()
    toasts.success(t('sites.reordered'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

const newCertDomain = ref('')
async function genCert() {
  const d = newCertDomain.value.trim()
  if (!d) return
  try {
    await sites.generateCert(d)
    newCertDomain.value = ''
  } catch (e) {
    toasts.error(errText(e))
  }
}

onMounted(() => {
  sites.load().catch((e) => toasts.error(errText(e)))
  loadHostDomains()
  loadCerts()
  // WIN-SITELOG：nginx 日志目录平台解析（Windows 无 nginx 布局时为 null，右键隐藏日志项）
  invoke<string | null>('nginx_log_dir')
    .then((d) => (logDir.value = d))
    .catch(() => (logDir.value = null))
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.sites') }}</h1>
    <span class="spacer"></span>
    <input class="input" :placeholder="t('sites.search')" v-model="query" style="width: 180px" />
    <button class="btn sm" :disabled="confChecking" @click="checkConfAll">
      <span v-if="confChecking" class="spin"></span>
      {{ t('sites.confCheckAll') }}
    </button>
    <button class="btn sm" :disabled="probingAll" @click="probeAll">
      <span v-if="probingAll" class="spin"></span>
      {{ t('sites.probeAll') }}
    </button>
    <button class="btn sm" :disabled="bulkBusy" @click="bulkToggle(true)">{{ t('sites.bulkEnable') }}</button>
    <button class="btn sm" :disabled="bulkBusy" @click="bulkToggle(false)">{{ t('sites.bulkDisable') }}</button>
    <button class="btn sm" :disabled="syncingHosts" @click="syncHostsNow">
      <span v-if="syncingHosts" class="spin"></span>
      {{ t('sites.syncHostsNow') }}
    </button>
    <button class="btn sm" @click="sites.reloadNginx()">{{ t('sites.reload') }}</button>
    <button class="btn primary sm" @click="add">{{ t('sites.add') }}</button>
  </div>

  <div class="site-grid" v-if="filteredSites.length">
    <div
      v-for="s in filteredSites"
      :key="s.id"
      class="site-card"
      :class="{ off: !s.enabled, dragging: dragId === s.id, over: overId === s.id && dragId !== s.id }"
      draggable="true"
      @contextmenu="siteMenu($event, s)"
      @dragstart="onDragStart(s, $event)"
      @dragover.prevent="onDragOver(s)"
      @drop.prevent="onDrop(s)"
      @dragend="dragId = ''; overId = ''"
    >
      <div class="site-head">
        <span class="site-glyph">{{ s.ssl ? '🔒' : '🌐' }}</span>
        <span class="site-domain mono">{{ s.domain }}</span>
        <span
  class="tag"
  :class="s.enabled ? 'ok' : ''"
  style="font-size: 9.5px; cursor: pointer"
  :title="s.enabled ? t('sites.disableAction') : t('sites.enableAction')"
  @click.stop="quickToggle(s)"
>{{ s.enabled ? 'ON' : 'OFF' }}</span>
      </div>
      <div class="site-tags">
        <span class="tag info">{{ s.server }}</span>
        <span v-if="s.mode === 'proxy'" class="tag mono" style="font-size: 10px">↔ :{{ s.proxyPort }}</span>
        <span v-if="s.php" class="tag" :class="phpRunning() ? '' : 'warn'" :title="phpRunning() ? '' : t('sites.phpNotRunning')">
          {{ t('sites.php') }}<template v-if="!phpRunning()"> ⚠  <Modal v-if="logFile" :title="t('sites.logTitle')" :subtitle="logFile" @close="logFile = ''">
    <FileViewer :path="logFile" />
  </Modal>

</template>
        </span>
        <span
          v-if="s.ssl"
          class="tag"
          :class="certTag(s).cls"
          style="cursor: pointer"
          :title="certTag(s).title + ' · ' + t('sites.sslClickRegen')"
          @click.stop="regenCert(s)"
        >SSL</span>
        <span v-if="s.enabled" class="tag mono" :class="inHosts(s) ? 'ok' : ''" style="font-size: 10px">
          {{ inHosts(s) ? 'hosts ✓' : 'hosts —' }}
        </span>
        <span class="spacer" style="flex: 1"></span>
        <span v-if="probeMap[s.id]" class="tag mono" :class="probeMap[s.id].ok ? 'ok' : 'err'" style="font-size: 10px">
          {{ probeMap[s.id].ok ? '✓' : '✕' }}
          <template v-if="probeMap[s.id].ok">{{ probeMap[s.id].latencyMs }}ms<template v-if="probeMap[s.id].status"> · {{ probeMap[s.id].status }}</template></template>
        </span>
      </div>
      <div class="site-root mono" :title="s.root">{{ s.root }}</div>
      <div class="site-actions">
        <button class="btn sm" :disabled="probingId === s.id" @click="probeSite(s)">
          <span v-if="probingId === s.id" class="spin"></span>
          {{ t('svc.probe') }}
        </button>
        <button class="btn sm" :title="t('svc.reveal')" @click="invoke('reveal_path', { path: s.root }).catch((e) => toasts.error(String(e)))">📂</button>
        <button class="btn sm" @click="openSite(s)">{{ t('sites.open') }}</button>
        <button class="btn sm" @click="viewConf(s)">{{ t('sites.conf') }}</button>
        <span style="flex: 1"></span>
        <button class="btn sm" @click="edit(s)">{{ t('common.edit') }}</button>
        <button class="btn sm danger" @click="del(s)">✕</button>
      </div>
    </div>
  </div>
  <div class="card" v-else-if="!query.trim()" style="margin-bottom: 14px">
    <EmptyState kind="globe" :title="t('sites.empty')">
      <button class="btn sm primary" @click="add">{{ t('sites.add') }}</button>
      <button class="btn sm" @click="syncHostsNow">{{ t('sites.syncHostsNow') }}</button>
    </EmptyState>
  </div>
  <div v-else class="muted" style="text-align: center; padding: 28px 0; font-size: 12.5px">
    {{ t('sites.noMatch') }}
  </div>

  <div class="grid-2" style="align-items: start">
    <!-- mkcert 证书 -->
    <div class="card">
      <h3>🔐 {{ t('sites.mkcert') }}</h3>
      <template v-if="sites.mkcert.installed">
        <div class="kv" style="display: flex; gap: 10px; font-size: 12px; margin-bottom: 6px">
          <span class="muted" style="width: 70px; flex: none">{{ t('sites.mkcertPath') }}</span>
          <span class="mono" style="user-select: text">{{ sites.mkcert.path }}</span>
        </div>
        <div class="kv" style="display: flex; gap: 10px; font-size: 12px; margin-bottom: 10px">
          <span class="muted" style="width: 70px; flex: none">{{ t('sites.mkcertCaroot') }}</span>
          <span class="mono" style="user-select: text">{{ sites.mkcert.caroot ?? '—' }}</span>
        </div>
        <button class="btn sm" @click="sites.installCA()">{{ t('sites.mkcertInstallCA') }}</button>

        <div style="margin-top: 14px; font-size: 12px; font-weight: 600; color: var(--text-2)">
          {{ t('sites.mkcertCerts') }} ({{ sites.mkcert.certs.length }})
        </div>
        <div v-for="c in sites.mkcert.certs" :key="c.domain" class="mono" style="font-size: 11.5px; margin-top: 4px">
          🔑 {{ c.domain }}
        </div>
        <div style="display: flex; gap: 8px; margin-top: 10px">
          <input class="input mono" v-model="newCertDomain" :placeholder="t('sites.domain')" @keyup.enter="genCert" />
          <button class="btn sm primary" @click="genCert">{{ t('sites.mkcertGenerate') }}</button>
        </div>
      </template>
      <div v-else class="muted" style="font-size: 12.5px">{{ t('sites.mkcertMissing') }}</div>
    </div>

    <div class="card">
      <h3>ℹ️ {{ t('sites.enabledHint', { path: '/opt/homebrew/etc/nginx/servers/' }) }}</h3>
      <p class="muted" style="font-size: 12.5px">
        {{ syncHostsHint }}
      </p>
    </div>
  </div>

  <!-- 编辑弹窗 -->
  <Modal
    v-if="editing"
    :title="editing.id ? t('sites.edit') : t('sites.add')"
    @close="closeEditing"
  >
    <div style="display: flex; flex-direction: column; gap: 12px">
      <label style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 110px; flex: none">{{ t('sites.domain') }}</span>
        <input class="input mono" v-model="editing.domain" placeholder="myapp.test" style="flex: 1" />
      </label>
      <label style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 110px; flex: none">{{ t('sites.mode') }}</span>
        <select class="input" v-model="editing.mode" style="flex: 1">
          <option value="static">{{ t('sites.modeStatic') }}</option>
          <option value="proxy">{{ t('sites.modeProxy') }}</option>
        </select>
        <template v-if="editing.mode === 'proxy'">
          <span class="muted" style="flex: none">{{ t('sites.proxyPort') }}</span>
          <input class="input mono" type="number" min="1" max="65535" v-model.number="editing.proxyPort" placeholder="3000" style="width: 90px" />
        </template>
      </label>
      <label v-if="editing.mode !== 'proxy'" style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 110px; flex: none">{{ t('sites.root') }}</span>
        <input class="input mono" v-model="editing.root" placeholder="/Users/you/Projects/myapp/public" style="flex: 1" />
        <button class="btn sm" @click="browseRoot">{{ t('sites.browse') }}</button>
      </label>
      <label style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 110px; flex: none">{{ t('sites.server') }}</span>
        <select class="input" v-model="editing.server" style="flex: 1">
          <option value="nginx">Nginx</option>
          <option value="caddy">Caddy</option>
          <option value="apache">Apache</option>
        </select>
        <span class="muted" style="width: 40px; flex: none; text-align: right">{{ t('sites.port') }}</span>
        <input class="input mono" type="number" v-model.number="editing.port" style="width: 90px" />
      </label>
      <label v-if="editing.mode === 'proxy'" style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 110px; flex: none">{{ t('sites.proxyPreset') }}</span>
        <button class="btn sm" @click="editing.proxyPort = 3000">Nuxt/Next :3000</button>
        <button class="btn sm" @click="editing.proxyPort = 5173">Vite :5173</button>
        <button class="btn sm" @click="editing.proxyPort = 8080">Java :8080</button>
      </label>
      <label v-if="editing.mode !== 'proxy'" style="display: flex; align-items: center; gap: 10px">
        <span class="muted" style="width: 110px; flex: none">{{ t('sites.rewriteTpl') }}</span>
        <select class="input" v-model="editing.template" style="flex: 1">
          <option value="none">{{ t('sites.tplNone') }}</option>
          <option value="wordpress">WordPress</option>
          <option value="laravel">Laravel</option>
          <option value="thinkphp">ThinkPHP</option>
          <option value="spa">{{ t('sites.tplSpa') }}</option>
        </select>
      </label>
      <label style="display: flex; gap: 18px; font-size: 12.5px">
        <span v-if="editing.mode !== 'proxy'" style="display: flex; align-items: center; gap: 6px">
          <input type="checkbox" v-model="editing.php" /> {{ t('sites.php') }}
        </span>
        <span style="display: flex; align-items: center; gap: 6px">
          <input type="checkbox" v-model="editing.ssl" /> {{ t('sites.ssl') }}
        </span>
        <span style="display: flex; align-items: center; gap: 6px">
          <input type="checkbox" v-model="editing.enabled" /> {{ t('sites.enabled') }}
        </span>
      </label>
      <label style="display: flex; align-items: center; gap: 6px; font-size: 12.5px">
        <input type="checkbox" v-model="syncHosts" /> {{ syncHostsLabel }}
      </label>
    </div>
    <template #footer>
      <button class="btn" @click="closeEditing">{{ t('common.cancel') }}</button>
      <button class="btn primary" @click="save">{{ t('common.save') }}</button>
    </template>
  </Modal>

  <!-- conf 查看 -->
  <Modal v-if="showConf" :title="t('sites.conf')" :subtitle="confDomain" @close="showConf = false">
    <div class="log-box" style="max-height: 48vh">{{ confText }}</div>
    <template #footer>
      <button
        v-if="confSite?.server === 'nginx' || confSite?.server === 'apache'"
        class="btn sm"
        @click="runConfTest"
      >
        {{ t('sites.confTest') }}
      </button>
      <button class="btn" @click="copyConf">{{ t('common.copy') }}</button>
      <button class="btn" @click="showConf = false">{{ t('common.close') }}</button>
    </template>
  </Modal>
      <Modal v-if="logStats" :title="t('sites.logAnalyze')" :subtitle="logStatsDomain" @close="logStats = null">
        <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
          <span class="muted" style="font-size: 11.5px">{{ t('sites.analyzeLines') }}</span>
          <select class="input" style="width: 110px" v-model.number="analyzeLines" @change="reanalyze">
            <option :value="500">500</option>
            <option :value="1000">1000</option>
            <option :value="3000">3000</option>
            <option :value="5000">5000</option>
          </select>
        </div>
        <div class="mono" style="font-size: 11.5px; display: grid; gap: 10px">
          <div class="muted">{{ t('sites.logTotal', { n: logStats.total }) }}</div>
          <div>
            <div class="muted" style="margin-bottom: 4px; display: flex; align-items: center; gap: 6px">
              Top IP
              <button class="btn sm" style="font-size: 9px; padding: 1px 6px" @click="exportStats(logStats?.ips ?? [], 'ip')">⤓</button>
            </div>
            <div v-for="[ip, n] in logStats.ips" :key="ip" style="display: flex; padding: 1px 0">
              <span style="flex: 1">{{ ip }}</span><span class="muted">{{ n }}</span>
            </div>
          </div>
          <div>
            <div class="muted" style="margin-bottom: 4px; display: flex; align-items: center; gap: 6px">
              {{ t('sites.logTopPaths') }}
              <button class="btn sm" style="font-size: 9px; padding: 1px 6px" @click="exportStats(logStats?.paths ?? [], 'path')">⤓</button>
            </div>
            <div v-for="[pth, n] in logStats.paths" :key="pth" style="display: flex; padding: 1px 0">
              <span style="flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{{ pth }}</span><span class="muted">{{ n }}</span>
            </div>
          </div>
          <div>
            <div class="muted" style="margin-bottom: 4px">{{ t('sites.logStatuses') }}</div>
            <div style="display: flex; gap: 6px; flex-wrap: wrap">
              <span v-for="[sc, n] in logStats.statuses" :key="sc" class="tag mono" :class="sc.startsWith('2') ? 'ok' : sc.startsWith('5') ? 'err' : ''" style="font-size: 11px">{{ sc }} ×{{ n }}</span>
            </div>
          </div>
        </div>
      </Modal>
</template>

<style scoped>
/* 站点卡片网格（对齐启动组/服务卡片风格） */
.site-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
  gap: 12px;
  margin-bottom: 14px;
}
.site-card {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 13px 15px;
  border-radius: 12px;
  background: var(--panel-2);
  border: 1px solid var(--border-soft);
  transition: border-color var(--dur-fast) var(--ease-out), transform var(--dur-fast) var(--ease-out), box-shadow var(--dur-fast) var(--ease-out);
}
.site-card:hover {
  border-color: var(--border);
  transform: translateY(-1px);
  box-shadow: 0 4px 14px color-mix(in srgb, #000 8%, transparent);
}
.site-card.off {
  opacity: 0.55;
}
.site-card.dragging {
  opacity: 0.4;
}
.site-card.over {
  border-color: var(--accent);
  border-style: dashed;
}
.site-head {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.site-glyph {
  font-size: 15px;
}
.site-domain {
  font-weight: 700;
  font-size: 13.5px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.site-tags {
  display: flex;
  align-items: center;
  gap: 5px;
  flex-wrap: wrap;
}
.site-root {
  font-size: 11px;
  color: var(--text-3);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.site-actions {
  display: flex;
  align-items: center;
  gap: 6px;
  padding-top: 8px;
  border-top: 1px solid var(--border-soft);
}
</style>
