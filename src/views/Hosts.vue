<script setup lang="ts">
import { confirmDialog } from '../composables/confirm'
import { errText } from '../utils'
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'
import type { HostEntry } from '../types'

const toasts = useToastStore()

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
  if (!await confirmDialog(t('hosts.restoreConfirm'))) return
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

onMounted(load)
</script>

<template>
  <div class="page-head">
    <h1>/etc/hosts</h1>
    <span class="tag mono">{{ entryCount }}</span>
    <span class="spacer"></span>
    <button class="btn sm" :class="!rawMode ? 'primary' : ''" @click="switchMode(false)">
      {{ t('hosts.tableMode') }}
    </button>
    <button class="btn sm" :class="rawMode ? 'primary' : ''" @click="switchMode(true)">
      {{ t('hosts.rawMode') }}
    </button>
  </div>

  <div class="card" style="margin-bottom: 12px; display: flex; gap: 10px; align-items: center; flex-wrap: wrap">
    <button class="btn sm" @click="addEntry">{{ t('hosts.addEntry') }}</button>
    <button class="btn sm" @click="restoreBackup">{{ t('hosts.restoreBackup') }}</button>
    <span style="flex: 1"></span>
    <span class="muted" style="font-size: 11.5px">{{ writableHint || t('hosts.saveHint') }}</span>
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
          <tr v-if="r.type === 'entry'" :style="r.enabled ? '' : 'opacity: 0.5'">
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
    <div v-else class="empty">{{ t('hosts.noEntries') }}</div>
  </div>

  <!-- 原始编辑 -->
  <div v-else class="card">
    <textarea class="input" rows="20" v-model="rawText" @input="dirty = true"></textarea>
    <div class="muted" style="font-size: 11.5px; margin-top: 8px">
      {{ t('hosts.rawMode') }} — {{ t('hosts.saveHint') }}
    </div>
  </div>
</template>
