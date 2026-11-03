<script setup lang="ts">
// 开发缓存清理（M3）：npm/pnpm/yarn/pip/composer 缓存大小扫描 + 逐项/全部一键清理。
// 清理走各包管理器官方命令；目录不存在仅提示；每项清理需确认。
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../../api/client'
import { confirmDialog } from '../../composables/confirm'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'

const toasts = useToastStore()

interface CacheItem {
  name: string
  path: string
  exists: boolean
  size_mb: number
}

const items = ref<CacheItem[]>([])
const busy = ref(false)
const cleanBusy = ref('')
const output = ref('')

const totalMb = computed(() => items.value.reduce((a, i) => a + i.size_mb, 0))
const cleanable = computed(() => items.value.filter((i) => i.exists))

async function scan() {
  busy.value = true
  try {
    items.value = await invoke<CacheItem[]>('devcache_scan')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

async function cleanOne(item: CacheItem) {
  if (!(await confirmDialog(t('cache.cleanConfirm', { name: item.name, mb: item.size_mb })))) return
  cleanBusy.value = item.name
  try {
    const out = await invoke<string>('devcache_clean', { name: item.name })
    output.value = (output.value ? output.value + '\n' : '') + out
    toasts.success(t('cache.cleanDone', { name: item.name }))
    await scan()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    cleanBusy.value = ''
  }
}

async function cleanAll() {
  if (!cleanable.value.length) return
  if (!(await confirmDialog(t('cache.cleanAllConfirm')))) return
  const lines: string[] = []
  for (const i of cleanable.value) {
    cleanBusy.value = i.name
    try {
      lines.push(await invoke<string>('devcache_clean', { name: i.name }))
    } catch (e) {
      lines.push(`✕ ${i.name}: ${errText(e)}`)
    }
  }
  cleanBusy.value = ''
  output.value = lines.join('\n')
  toasts.success(t('cache.allDone'))
  await scan()
}

onMounted(scan)
</script>

<template>
  <div class="card">
    <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 10px">
      <button class="btn sm" :disabled="busy" @click="scan">
        <span v-if="busy" class="spin"></span>
        {{ t('cache.rescan') }}
      </button>
      <button class="btn sm primary" :disabled="busy || !cleanable.length || !!cleanBusy" @click="cleanAll">
        {{ t('cache.cleanAll') }} ({{ cleanable.length }})
      </button>
      <span class="muted" style="font-size: 11.5px">{{ t('cache.total') }}: <b>{{ totalMb }}</b> MB</span>
    </div>
    <div v-for="i in items" :key="i.name" class="path-row" style="padding: 8px 12px">
      <span class="mono" style="font-size: 12.5px; font-weight: 600">{{ i.name }}</span>
      <span class="mono muted" style="font-size: 11px">{{ i.path }}</span>
      <span style="margin-left: auto"></span>
      <span v-if="!i.exists" class="muted" style="font-size: 11px">{{ t('cache.missing') }}</span>
      <span v-else class="mono" style="font-size: 12px; font-weight: 600">{{ i.size_mb }} MB</span>
      <button v-if="i.exists" class="btn sm" :disabled="!!cleanBusy" @click="cleanOne(i)">
        <span v-if="cleanBusy === i.name" class="spin"></span>
        {{ t('cache.clean') }}
      </button>
    </div>
    <div v-if="output" class="muted" style="font-size: 11.5px; margin: 10px 0 4px">{{ t('cache.output') }}</div>
    <div v-if="output" class="log-box mono" style="max-height: 160px; white-space: pre-wrap">{{ output }}</div>
  </div>
</template>
