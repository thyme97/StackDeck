<script setup lang="ts">
// PHP 扩展管理（对标 FlyEnv）：php -m 已加载 + ini extension= 行可视化 + 托管开关
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useServicesStore, useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'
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

async function restartPhp() {
  try {
    await services.act('php', 'restart')
    await load()
  } catch (e) {
    toasts.error(errText(e))
  }
}

onMounted(load)
</script>

<template>
  <div v-if="report && !report.phpFound" class="empty" style="padding: 24px 0">
    <span class="empty-icon">🧩</span>{{ t('phpext.notFound') }}
  </div>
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
