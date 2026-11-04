<script setup lang="ts">
// 剪贴板历史（F2，Maccy 精简版）：后端 1s 采样，本地存储仅在本机
import { onMounted, ref } from 'vue'
import { confirmDialog } from '../../composables/confirm'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'
import { saveFileDialog } from '../../api/dialog'
import { useCopy } from '../../composables/useCopy'

const toasts = useToastStore()
const { copy } = useCopy()

interface ClipItem {
  text: string
  ts: number
}

const items = ref<ClipItem[]>([])
const enabled = ref(true)
const loading = ref(false)

async function load() {
  loading.value = true
  try {
    items.value = await invoke<ClipItem[]>('clipboard_list')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

async function toggle() {
  try {
    const s = await invoke<Record<string, unknown>>('get_settings')
    await invoke('save_settings', { settings: { ...s, clipboardWatch: enabled.value } })
    toasts.success(enabled.value ? t('clip.enabled') : t('clip.disabled'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

// F26：历史导出（JSON / 纯文本）
async function exportClip(fmt: 'json' | 'text') {
  const exportItems: { pinned: boolean; text: string; ts?: number }[] = [
    ...clipPins.value.map((t) => ({ pinned: true, text: t })),
    ...items.value.map((it) => ({ pinned: false, text: it.text, ts: it.ts }))
  ]
  if (!exportItems.length) {
    toasts.error(t('clip.empty'))
    return
  }
  const content =
    fmt === 'json'
      ? JSON.stringify(exportItems, null, 2)
      : exportItems.map((it) => (it.pinned ? '[📌] ' : '') + it.text.replace(/\n/g, '\n    ')).join('\n---\n')
  const name = `stackdeck-clipboard-${new Date().toISOString().slice(0, 10)}.${fmt}`
  const target = await saveFileDialog(name, [{ name: fmt.toUpperCase(), extensions: [fmt] }])
  if (!target) {
    toasts.success(t('clip.exportMock'))
    return
  }
  try {
    await invoke('write_file', { path: target, content })
    toasts.success(t('clip.exported', { path: target }))
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function clearAll() {
  if (!await confirmDialog(t('clip.clearConfirm'))) return
  try {
    await invoke('clipboard_clear')
    items.value = []
    toasts.success(t('clip.cleared'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

// F13：搜索 + 收藏置顶（pins 独立 localStorage，不受历史 cap 影响）
const clipQuery = ref('')
const clipPins = ref<string[]>(JSON.parse(localStorage.getItem('clipPins') ?? '[]'))

function savePins() {
  localStorage.setItem('clipPins', JSON.stringify(clipPins.value.slice(0, 10)))
}

function togglePin(text: string) {
  const i = clipPins.value.indexOf(text)
  if (i >= 0) clipPins.value.splice(i, 1)
  else clipPins.value.unshift(text)
  clipPins.value = clipPins.value.slice(0, 10)
  savePins()
}

const isPinned = (text: string) => clipPins.value.includes(text)
const matchQuery = (text: string) =>
  !clipQuery.value || text.toLowerCase().includes(clipQuery.value.toLowerCase())

const preview = (text: string) => (text.length > 120 ? text.slice(0, 120) + '…' : text)
const oneLine = (text: string) => preview(text.replace(/\s+/g, ' '))

onMounted(async () => {
  await load()
  try {
    const s = await invoke<{ clipboardWatch?: boolean }>('get_settings')
    enabled.value = s.clipboardWatch ?? true
  } catch {
    /* mock 模式默认开 */
  }
})
</script>

<template>
  <div class="card">
    <h3>{{ t('clip.title') }}</h3>
    <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('clip.hint') }}</div>
    <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px; flex-wrap: wrap">
      <label style="display: flex; align-items: center; gap: 6px; font-size: 12px">
        <input type="checkbox" v-model="enabled" @change="toggle" />
        {{ t('clip.watch') }}
      </label>
      <span style="flex: 1"></span>
      <button class="btn sm" :disabled="loading" @click="load">{{ t('common.refresh') }}</button>
      <button class="btn sm danger" :disabled="!items.length" @click="clearAll">{{ t('clip.clear') }}</button>
      <button class="btn sm" :disabled="!items.length && !clipPins.length" @click="exportClip('json')">{{ t('clip.exportJson') }}</button>
      <button class="btn sm" :disabled="!items.length && !clipPins.length" @click="exportClip('text')">{{ t('clip.exportText') }}</button>
    </div>
    <input class="input" v-model="clipQuery" :placeholder="t('clip.searchPh')" style="margin-bottom: 8px; font-size: 12px" />
    <!-- 置顶收藏 -->
    <div v-if="clipPins.length" class="clip-list" style="margin-bottom: 8px">
      <div v-for="pt in clipPins.filter((p) => matchQuery(p))" :key="'p' + pt" class="clip-row" @click="copy(pt)" :title="t('common.copy')">
        <span class="tag ok" style="font-size: 9px; padding: 1px 5px; flex-shrink: 0">📌</span>
        <span class="clip-text mono">{{ oneLine(pt) }}</span>
        <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :title="t('clip.unpin')" @click.stop="togglePin(pt)">✕</button>
      </div>
    </div>
    <div v-if="items.filter((it) => matchQuery(it.text)).length" class="clip-list">
      <div v-for="(it, i) in items" :key="i" class="clip-row" @click="copy(it.text)" :title="t('common.copy')">
        <span class="clip-time mono">{{ new Date(it.ts * 1000).toLocaleTimeString() }}</span>
        <span class="clip-text mono">{{ oneLine(it.text) }}</span>
        <span v-if="it.text.includes('\n')" class="tag" style="font-size: 9px; padding: 1px 5px">ML</span>
        <button class="btn sm" style="font-size: 9px; padding: 1px 6px; opacity: 0.6" :title="t('clip.pin')" @click.stop="togglePin(it.text)">{{ isPinned(it.text) ? '📌' : '＋' }}</button>
      </div>
    </div>
    <div v-else-if="!clipPins.filter((p) => matchQuery(p)).length" class="empty" style="min-height: 120px; display: flex; align-items: center; justify-content: center">
      {{ loading ? t('common.loading') : (clipQuery ? t('clip.noMatch') : t('clip.empty')) }}
    </div>
  </div>
</template>

<style scoped>
.clip-list {
  border: 1px solid var(--line);
  border-radius: 10px;
  max-height: 380px;
  overflow-y: auto;
  background: var(--bg-1);
}
.clip-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
  cursor: copy;
  font-size: 12px;
}
.clip-row:last-child {
  border-bottom: none;
}
.clip-row:hover {
  background: var(--bg-2);
}
.clip-time {
  color: var(--text-3);
  font-size: 10px;
  flex-shrink: 0;
}
.clip-text {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
