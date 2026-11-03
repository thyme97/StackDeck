<script setup lang="ts">
// PHP 扩展管理（对标 FlyEnv）：php -m 已加载 + ini extension= 行可视化 + 托管开关
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useServicesStore, useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'
import EmptyState from '../components/EmptyState.vue'
import type { PhpExtReport } from '../types'

const toasts = useToastStore()
const services = useServicesStore()

const report = ref<PhpExtReport | null>(null)
const search = ref('')
const loading = ref(false)
const busy = ref('')

const norm = (s: string) =>
  s.trim().replace(/^"|"$/g, '').replace(/\.so$/i, '').toLowerCase().replace(/ /g, '_')
const matches = (module: string, ext: string) => {
  const m = norm(module)
  const e = norm(ext)
  return m === e || m.replace(/^zend_/, '') === e
}

async function load() {
  loading.value = true
  try {
    report.value = await invoke<PhpExtReport>('php_ext_list')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

interface ExtRow {
  name: string
  loaded: boolean
  iniEnabled: boolean
  managed: boolean
  available: boolean
  source: string
}

const rows = computed<ExtRow[]>(() => {
  const r = report.value
  if (!r) return []
  const q = search.value.trim().toLowerCase()
  const names: string[] = []
  const push = (n: string) => {
    if (!names.some((x) => matches(x, n))) names.push(n)
  }
  r.loaded.forEach(push)
  r.iniEnabled.forEach(push)
  r.available.forEach(push)
  const out: ExtRow[] = names.map((name) => {
    const src = r.iniSources.find(([n]) => matches(n, name))?.[1] ?? ''
    return {
      name,
      loaded: r.loaded.some((m) => matches(m, name)),
      iniEnabled: r.iniEnabled.some((n) => matches(n, name)),
      managed: r.managedEnabled.some((n) => matches(n, name)),
      available: r.available.some((n) => matches(n, name)),
      source: src ? src.split('/').pop() ?? src : ''
    }
  })
  // 已启用在前，组内按名称排序
  out.sort((a, b) => Number(b.loaded) - Number(a.loaded) || a.name.localeCompare(b.name))
  return q ? out.filter((x) => x.name.toLowerCase().includes(q)) : out
})

const stateOf = (x: ExtRow): { label: string; cls: string } => {
  if (x.loaded && x.iniEnabled) return { label: t('phpext.loaded'), cls: 'ok' }
  if (x.loaded) return { label: t('phpext.loadedOnly'), cls: 'info' }
  if (x.iniEnabled) return { label: t('phpext.pendingRestart'), cls: 'warn' }
  if (x.available) return { label: t('phpext.available'), cls: '' }
  return { label: '—', cls: '' }
}

async function toggle(name: string, enable: boolean) {
  busy.value = `${name}:${enable}`
  try {
    const r = await invoke<[boolean, string]>('php_ext_toggle', { name, enable })
    if (r[0]) toasts.success(r[1])
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = ''
  }
}

interface TuningEntry {
  key: string
  value: string
  managed: boolean
  hint: string
}

const tuning = ref<TuningEntry[]>([])
const tuneVals = ref<Record<string, string>>({})
const tuneBusy = ref(false)

async function loadTuning() {
  try {
    tuning.value = await invoke<TuningEntry[]>('php_tuning_get')
    const v: Record<string, string> = {}
    tuning.value.forEach((e) => (v[e.key] = e.value))
    tuneVals.value = v
  } catch {
    tuning.value = [] // php 未安装时静默
  }
}

async function saveTuning() {
  tuneBusy.value = true
  try {
    await invoke<string>('php_tuning_set', { values: tuneVals.value })
    toasts.success(t('phpext.tuneSaved'))
    await loadTuning()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    tuneBusy.value = false
  }
}

async function restartPhp() {
  try {
    await services.act('php', 'restart')
    await load()
  } catch (e) {
    toasts.error(errText(e))
  }
}

onMounted(() => {
  load()
  loadTuning()
})
</script>

<template>
  <EmptyState v-if="report && !report.phpFound" kind="box" :title="t('phpext.notFound')" />
  <div v-else-if="report" class="phpext">
    <div class="pe-meta muted">
      <span class="mono">PHP {{ report.version || '?' }}</span>
      <span class="mono" :title="report.iniPath">{{ report.iniPath || '—' }}</span>
      <span class="spacer" style="flex: 1"></span>
      <button class="btn sm" :disabled="loading" @click="load">
        <span v-if="loading" class="spin"></span>{{ t('common.refresh') }}
      </button>
      <button class="btn sm" :disabled="busy !== ''" @click="restartPhp">{{ t('phpext.restartPhp') }}</button>
    </div>
    <div class="muted" style="font-size: 11.5px">{{ t('phpext.hint') }}</div>

    <input class="input" v-model="search" :placeholder="t('phpext.searchPlaceholder')" style="max-width: 280px" />

    <div v-if="tuning.length" class="card" style="padding: 12px 14px">
      <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 8px; flex-wrap: wrap">
        <h3 style="margin: 0; font-size: 13px">⚙️ {{ t('phpext.tuneTitle') }}</h3>
        <span class="muted" style="font-size: 11px">{{ t('phpext.tuneHint') }}</span>
        <span style="flex: 1"></span>
        <button class="btn sm primary" :disabled="tuneBusy" @click="saveTuning">
          <span v-if="tuneBusy" class="spin"></span>{{ t('common.save') }}
        </button>
      </div>
      <div v-for="e in tuning" :key="e.key" style="display: flex; gap: 8px; align-items: center; margin-bottom: 6px; flex-wrap: wrap">
        <span class="mono" style="font-size: 12px; min-width: 170px; font-weight: 600">{{ e.key }}</span>
        <input class="input mono" v-model="tuneVals[e.key]" style="width: 130px" :placeholder="e.hint" spellcheck="false" />
        <span v-if="e.managed" class="tag ok" style="font-size: 10px">{{ t('phpext.tuneManaged') }}</span>
        <span class="muted" style="font-size: 11px">{{ t('phpext.tuneDefault', { v: e.hint }) }}</span>
      </div>
    </div>

    <div class="pe-list">
      <div v-for="x in rows" :key="x.name" class="pe-row">
        <span class="mono pe-name">{{ x.name }}</span>
        <span class="tag" :class="stateOf(x).cls" style="font-size: 10px">{{ stateOf(x).label }}</span>
        <span v-if="x.source" class="tag mono" style="font-size: 9.5px" :title="t('phpext.managedBy', { file: x.source })">{{ x.source }}</span>
        <span class="spacer" style="flex: 1"></span>
        <button v-if="!x.iniEnabled && !x.loaded" class="btn sm primary" :disabled="busy !== ''" @click="toggle(x.name, true)">
          {{ t('phpext.enable') }}
        </button>
        <button v-else-if="x.managed" class="btn sm danger" :disabled="busy !== ''" @click="toggle(x.name, false)">
          {{ t('phpext.disable') }}
        </button>
        <span v-else class="muted" style="font-size: 11px" :title="t('phpext.managedBy', { file: x.source })">
          {{ t('phpext.managedBy', { file: x.source }) }}
        </span>
      </div>
      <div v-if="!rows.length" class="empty" style="padding: 18px 0">
        {{ search ? t('common.none') : t('phpext.none') }}
      </div>
    </div>
    <div class="muted" style="font-size: 11px">{{ t('phpext.count', { n: rows.length }) }}</div>
  </div>
  <div v-else class="empty" style="padding: 24px 0"><span class="spin"></span></div>
</template>

<style scoped>
.phpext {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.pe-meta {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 11.5px;
  flex-wrap: wrap;
}
.pe-list {
  border: 1px solid var(--border-soft);
  border-radius: 10px;
  max-height: 380px;
  overflow-y: auto;
}
.pe-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 12px;
  border-bottom: 1px solid var(--border-soft);
  font-size: 12.5px;
}
.pe-row:last-child {
  border-bottom: none;
}
.pe-name {
  font-weight: 600;
  min-width: 140px;
}
</style>
