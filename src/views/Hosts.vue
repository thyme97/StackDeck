<script setup lang="ts">
import { confirmDialog } from '../composables/confirm'
import { errText } from '../utils'
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import Modal from '../components/Modal.vue'
import { t } from '../i18n'
import type { HostEntry, HostsProfile } from '../types'
import { useSettingsStore } from '../stores/settings'

const toasts = useToastStore()
// 提示文案平台化：保存提权交互 mac=管理员密码 / Windows=UAC（hosts.saveHintWin）
const settingsStore = useSettingsStore()
const isWin = computed(() => settingsStore.appInfo?.os === 'windows')
const saveHintText = computed(() => (isWin.value ? t('hosts.saveHintWin') : t('hosts.saveHint')))

/**
 * 单一数据源策略：
 * - rows：结构化条目（表格模式编辑）
 * - rawText：原始文本（原始模式编辑）
 * 两种模式切换时互相转换，保存时取当前模式的文本。
 */
interface EntryRow {
  type: 'entry'
  ip: string
  hostname: string
  aliases: string
  comment: string
  enabled: boolean
}
interface RawRow {
  type: 'raw'
  text: string
}
type Row = EntryRow | RawRow

const rows = ref<Row[]>([])
// 搜索过滤（H14）：v-show 隐藏不匹配行——行内编辑/removeRow 依赖索引，不动数组
const hostQuery = ref('')
function rowVisible(r: Row): boolean {
  const q = hostQuery.value.trim().toLowerCase()
  if (!q) return true
  if (r.type === 'raw') return r.text.toLowerCase().includes(q)
  return (r.ip + ' ' + r.hostname + ' ' + r.aliases + ' ' + r.comment).toLowerCase().includes(q)
}
const entryRowCount = () => rows.value.filter((r) => r.type === 'entry').length
const matchedCount = () => rows.value.filter(rowVisible).length
const rawText = ref('')
const rawMode = ref(false)
const dirty = ref(false)
const saving = ref(false)
const writableHint = ref('')

const IPV4 = /^\d{1,3}(\.\d{1,3}){3}$/
const IPV6 = /^[0-9a-fA-F:]*:[0-9a-fA-F:%.]*$/
const isIp = (s: string) => IPV4.test(s) || (s.includes(':') && IPV6.test(s))

function parseRows(text: string): Row[] {
  const out: Row[] = []
  for (const line of text.split('\n')) {
    const trimmed = line.trim()
    let enabled = true
    let content = trimmed
    if (trimmed.startsWith('#')) {
      enabled = false
      content = trimmed.slice(1).trim()
    }
    const hashPos = content.indexOf('#')
    let comment = ''
    if (hashPos >= 0) {
      comment = content.slice(hashPos + 1).trim()
      content = content.slice(0, hashPos).trim()
    }
    const tokens = content.split(/\s+/).filter(Boolean)
    if (tokens.length >= 2 && isIp(tokens[0])) {
      out.push({
        type: 'entry',
        ip: tokens[0],
        hostname: tokens[1],
        aliases: tokens.slice(2).join(' '),
        comment,
        enabled
      })
    } else {
      out.push({ type: 'raw', text: line })
    }
  }
  return out
}

function serializeRows(rs: Row[]): string {
  return rs
    .map((r) => {
      if (r.type === 'raw') return r.text
      const parts = [r.ip, r.hostname]
      if (r.aliases.trim()) parts.push(r.aliases.trim())
      let line = parts.join(' ')
      if (r.comment.trim()) line += ` # ${r.comment.trim()}`
      return r.enabled ? line : `# ${line}`
    })
    .join('\n')
}

async function load() {
  const hf = await invoke<{ entries: HostEntry[]; raw: string; writableHint: string }>('read_hosts')
  rows.value = parseRows(hf.raw)
  writableHint.value = hf.writableHint
  dirty.value = false
}

function switchMode(toRaw: boolean) {
  if (toRaw === rawMode.value) return
  if (toRaw) {
    rawText.value = serializeRows(rows.value)
  } else {
    rows.value = parseRows(rawText.value)
  }
  rawMode.value = toRaw
}

async function save() {
  // 重复条目校验（同 IP + 主机名，仅检查启用条目）
  const seen = new Map<string, number>()
  const dups: string[] = []
  for (const r of rows.value) {
    if (r.type !== 'entry' || !r.enabled) continue
    const k = `${r.ip} ${r.hostname}`
    seen.set(k, (seen.get(k) ?? 0) + 1)
    if (seen.get(k) === 2) dups.push(k)
  }
  if (dups.length && !await confirmDialog(t('hosts.dupConfirm', { keys: dups.join(', ') }))) {
    return
  }
  saving.value = true
  try {
    const content = rawMode.value ? rawText.value : serializeRows(rows.value)
    const r = await invoke<{ ok: boolean; output: string }>('write_hosts', { content })
    toasts.success(t('hosts.saved'))
    await load()
    if (rawMode.value) rawText.value = content
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    saving.value = false
  }
}

async function restoreBackup() {
  if (!await confirmDialog(t(isWin.value ? 'hosts.restoreConfirmWin' : 'hosts.restoreConfirm'))) return
  try {
    const r = await invoke<{ ok: boolean; output: string }>('restore_hosts_backup')
    toasts.success(r.output)
    await load()
    if (rawMode.value) rawText.value = serializeRows(rows.value)
  } catch (e) {
    toasts.error(errText(e))
  }
}

function addEntry() {
  rows.value.push({
    type: 'entry',
    ip: '127.0.0.1',
    hostname: 'app.local',
    aliases: '',
    comment: '',
    enabled: true
  })
  dirty.value = true
}

async function removeRow(i: number) {
  const removed = rows.value[i]
  rows.value.splice(i, 1)
  dirty.value = true
  toasts.push(t('hosts.rowDeleted'), 'info', {
    label: t('common.undo'),
    run: () => {
      rows.value.splice(Math.min(i, rows.value.length), 0, removed)
      dirty.value = true
    }
  })
}

const entryCount = computed(() => rows.value.filter((r) => r.type === 'entry').length)

onMounted(() => {
  load()
  loadProfiles()
})

// ---- 多方案切换 ----
const profiles = ref<HostsProfile[]>([])
const profileName = ref('')
const profileBusy = ref(false)

async function loadProfiles() {
  try {
    profiles.value = await invoke<HostsProfile[]>('hosts_profiles')
  } catch {
    profiles.value = []
  }
}

async function saveProfile() {
  const name = profileName.value.trim()
  if (!name) return
  if (!/^[A-Za-z0-9_-]+$/.test(name) || name.length > 32) {
    toasts.error(t('hosts.profileName'))
    return
  }
  profileBusy.value = true
  try {
    // 后端直接读取磁盘当前 /etc/hosts 存为方案（无需授权写入）
    await invoke('hosts_profile_save', { name })
    toasts.success(t('hosts.profileSaved'))
    profileName.value = ''
    await loadProfiles()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    profileBusy.value = false
  }
}

// M42：方案切换前 diff 预览（当前 hosts vs 方案内容）
interface DiffLine {
  tag: string
  text: string
}
const diffBusy = ref('')
const diffOpen = ref(false)
const diffName = ref('')
const diffLines = ref<DiffLine[]>([])
async function previewProfile(name: string) {
  diffBusy.value = name
  try {
    const raw = await invoke<string>('hosts_profile_read', { name })
    const curResp = await invoke<{ raw: string }>('read_hosts')
    const [lines] = await invoke<[DiffLine[], unknown]>('text_diff', { a: curResp.raw, b: raw })
    diffLines.value = lines
    diffName.value = name
    diffOpen.value = true
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    diffBusy.value = ''
  }
}

async function applyProfile(name: string) {
  if (!(await confirmDialog(t(isWin.value ? 'hosts.profileApplyConfirmWin' : 'hosts.profileApplyConfirm', { name })))) return
  profileBusy.value = true
  try {
    const raw = await invoke<string>('hosts_profile_read', { name })
    await invoke('write_hosts', { content: raw })
    toasts.success(t('hosts.profileApplied'))
    dirty.value = false
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    profileBusy.value = false
  }
}

async function delProfile(name: string) {
  if (!(await confirmDialog(t('hosts.profileDeleteConfirm', { name })))) return
  try {
    await invoke('hosts_profile_delete', { name })
    toasts.success(t('hosts.profileDeleted'))
    await loadProfiles()
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 从剪贴板导入方案（J18）：自动命名 import-<时分秒>
async function importProfile() {
  let text = ''
  try {
    text = await navigator.clipboard.readText()
  } catch {
    toasts.error(t('hosts.profileImportNoClip'))
    return
  }
  if (!text.trim()) {
    toasts.error(t('hosts.profileImportNoClip'))
    return
  }
  const d = new Date()
  const name = `import-${String(d.getHours()).padStart(2, '0')}${String(d.getMinutes()).padStart(2, '0')}${String(d.getSeconds()).padStart(2, '0')}`
  try {
    await invoke('hosts_profile_import', { name, content: text })
    toasts.success(t('hosts.profileImported', { name }))
    await loadProfiles()
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function exportProfile(name: string) {
  try {
    const text = await invoke<string>('hosts_profile_content', { name })
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      await invoke('copy_text', { text })
    }
    toasts.success(t('hosts.profileExported', { name }))
  } catch (e) {
    toasts.error(errText(e))
  }
}
</script>

<template>
  <div class="page-head">
    <!-- WIN-HOSTS1：Windows 实际路径为 drivers\etc\hosts，标题中性化避免误导 -->
    <h1>{{ isWin ? 'hosts' : '/etc/hosts' }}</h1>
    <span class="tag mono">{{ entryCount }}</span>
    <span class="spacer"></span>
    <button class="btn sm" :class="!rawMode ? 'primary' : ''" @click="switchMode(false)">
      {{ t('hosts.tableMode') }}
    </button>
    <button class="btn sm" :class="rawMode ? 'primary' : ''" @click="switchMode(true)">
      {{ t('hosts.rawMode') }}
    </button>
    <input class="input" :placeholder="t('hosts.search')" v-model="hostQuery" style="width: 180px" />
  </div>

  <div class="card" style="margin-bottom: 12px; display: flex; gap: 10px; align-items: center; flex-wrap: wrap">
    <button class="btn sm" @click="addEntry">{{ t('hosts.addEntry') }}</button>
    <button class="btn sm" @click="restoreBackup">{{ t('hosts.restoreBackup') }}</button>
    <span style="flex: 1"></span>
    <span class="muted" style="font-size: 11.5px">{{ writableHint || saveHintText }}</span>
    <button class="btn primary" :disabled="saving" @click="save">
      <span v-if="saving" class="spin"></span>
      {{ t('common.save') }}{{ dirty ? ' •' : '' }}
    </button>
  </div>

  <!-- 表格编辑 -->
  <div v-if="!rawMode" class="card" style="padding: 6px 12px">
    <table class="table" v-if="rows.some((r) => r.type === 'entry')">
      <thead>
        <tr>
          <th style="width: 56px">{{ t('hosts.enable') }}</th>
          <th style="width: 150px">{{ t('hosts.ip') }}</th>
          <th style="width: 200px">{{ t('hosts.hostname') }}</th>
          <th>{{ t('hosts.aliases') }}</th>
          <th style="width: 180px">{{ t('hosts.comment') }}</th>
          <th style="width: 60px"></th>
        </tr>
      </thead>
      <tbody>
        <template v-for="(r, i) in rows" :key="i">
          <tr v-if="r.type === 'entry'" v-show="rowVisible(r)" :style="r.enabled ? '' : 'opacity: 0.5'">
            <td><input type="checkbox" v-model="r.enabled" @change="dirty = true" /></td>
            <td><input class="input mono" v-model="r.ip" style="width: 100%" @input="dirty = true" /></td>
            <td><input class="input mono" v-model="r.hostname" style="width: 100%" @input="dirty = true" /></td>
            <td><input class="input mono" v-model="r.aliases" style="width: 100%" @input="dirty = true" /></td>
            <td><input class="input" v-model="r.comment" style="width: 100%" @input="dirty = true" /></td>
            <td style="text-align: right">
              <button class="btn sm danger" @click="removeRow(i)">✕</button>
            </td>
          </tr>
        </template>
      </tbody>
    </table>
    <div v-if="entryRowCount() > 0 && matchedCount() === 0" class="muted" style="text-align: center; padding: 18px 0; font-size: 12px">
      {{ t('hosts.noMatch') }}
    </div>
    <div v-else class="empty">{{ t('hosts.noEntries') }}</div>
  </div>

  <!-- 原始编辑 -->
  <div v-else class="card">
    <textarea class="input" rows="20" v-model="rawText" @input="dirty = true"></textarea>
    <div class="muted" style="font-size: 11.5px; margin-top: 8px">
      {{ t('hosts.rawMode') }} — {{ saveHintText }}
    </div>
  </div>

  <!-- 多方案切换 -->
  <div class="card" style="margin-top: 14px">
    <h3>
      {{ t('hosts.profiles') }} ({{ profiles.length }})
      <span style="margin-left: auto"></span>
      <input
        class="input"
        v-model="profileName"
        :placeholder="t('hosts.profileName')"
        style="width: 180px; padding: 4px 10px; font-size: 12px"
        @keyup.enter="saveProfile"
      />
      <button class="btn sm primary" :disabled="profileBusy || !profileName.trim()" @click="saveProfile">
        {{ t('hosts.profileSave') }}
      </button>
      <button class="btn sm" :title="t('hosts.profileImportTip')" @click="importProfile">⇩ {{ t('hosts.profileImport') }}</button>
    </h3>
    <div v-if="profiles.length">
      <div v-for="p in profiles" :key="p.name" class="path-row">
        <button class="btn sm" :title="t('hosts.profileExportTip')" @click="exportProfile(p.name)">⤓</button>
        <span>🗂️</span>
        <span class="mono" style="font-weight: 700">{{ p.name }}</span>
        <span class="muted" style="font-size: 11.5px">{{ t('hosts.profileEntries', { n: p.entryCount }) }}</span>
        <span class="muted mono" style="font-size: 11px">{{ new Date(p.savedAtMs).toLocaleString() }}</span>
        <span style="flex: 1"></span>
        <button class="btn sm" :disabled="profileBusy" @click="previewProfile(p.name)">{{ t('hosts.profileDiff') }}</button>
        <button class="btn sm primary" :disabled="profileBusy" @click="applyProfile(p.name)">{{ t('hosts.profileApply') }}</button>
        <button class="btn sm danger" :disabled="profileBusy" @click="delProfile(p.name)">✕</button>
      </div>
    </div>
    <div v-else class="muted" style="font-size: 12.5px">{{ t('hosts.profileEmpty') }}</div>
  </div>

  <Modal v-if="diffOpen" :title="t('hosts.profileDiffTitle', { name: diffName })" @close="diffOpen = false">
    <div class="mono" style="max-height: 46vh; overflow: auto; font-size: 11.5px; border: 1px solid var(--line); border-radius: 8px; padding: 10px">
      <div v-if="!diffLines.length" class="muted">{{ t('hosts.profileDiffSame') }}</div>
      <div
        v-for="(l, i) in diffLines"
        :key="i"
        :style="l.tag === 'add' ? 'color: var(--ok)' : l.tag === 'del' ? 'color: var(--err)' : ''"
      >{{ l.tag === 'add' ? '+' : l.tag === 'del' ? '-' : ' ' }} {{ l.text }}</div>
    </div>
    <div style="display: flex; justify-content: flex-end; gap: 8px; margin-top: 12px">
      <button class="btn sm" @click="diffOpen = false">{{ t('common.cancel') }}</button>
      <button class="btn sm primary" :disabled="profileBusy" @click="applyProfile(diffName); diffOpen = false">
        {{ t('hosts.profileDiffApply') }}
      </button>
    </div>
  </Modal>
</template>
