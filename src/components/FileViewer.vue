<script setup lang="ts">
// 通用文件查看器：文件内容 / 目录列表，支持复制与在编辑器中打开
// 日志类内容做错误行着色（ERROR/FATAL 红、WARN 黄），行数超限退回纯文本保证性能
import { computed, ref, watch, onBeforeUnmount } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'
import type { ReadResult } from '../types'

const props = defineProps<{ path: string }>()
const emit = defineEmits<{ close: [] }>()
const toast = useToastStore()

const loading = ref(false)
const result = ref<ReadResult | null>(null)
const error = ref('')

const ERR_RE = /\b(error|fatal|panic|failed|failure|exception|critical|emerg)\b/i
const WARN_RE = /\b(warn|warning|deprecat\w*)\b/i

const contentLines = computed(() => (result.value && !result.value.isDir ? (result.value.content ?? '').split('\n') : []))
const highlightable = computed(() => contentLines.value.length > 0 && contentLines.value.length <= 5000)
function lineClass(line: string): string {
  if (ERR_RE.test(line)) return 'log-err'
  if (WARN_RE.test(line)) return 'log-warn'
  return ''
}

// ---- 日志实时跟随（E 批）：2s tail 轮询 + 关键字过滤 + 自动滚动 ----
const following = ref(false)
const followFilter = ref('')
const logBox = ref<HTMLElement | null>(null)
let followTimer: number | undefined
const followable = computed(() => !!result.value && !result.value.isDir && /\.(log|txt|out|err)$/i.test(props.path))
const filteredLines = computed(() => {
  const f = followFilter.value.trim().toLowerCase()
  if (!f) return contentLines.value
  return contentLines.value.filter((l) => l.toLowerCase().includes(f))
})
async function pollTail() {
  try {
    const text = await invoke<string>('tail_file', { path: props.path, lines: 300 })
    result.value = { isDir: false, content: text, truncated: false } as ReadResult
    await new Promise((r) => setTimeout(r, 0))
    if (logBox.value) logBox.value.scrollTop = logBox.value.scrollHeight
  } catch {
    /* 文件可能被轮转，跟随继续 */
  }
}
function toggleFollow() {
  following.value = !following.value
  if (following.value) {
    followTimer = window.setInterval(pollTail, 2000)
    pollTail()
  } else if (followTimer) {
    window.clearInterval(followTimer)
    followTimer = undefined
  }
}
onBeforeUnmount(() => {
  if (followTimer) window.clearInterval(followTimer)
})

async function load(path: string) {
  loading.value = true
  error.value = ''
  result.value = null
  try {
    result.value = await invoke<ReadResult>('read_path', { path })
  } catch (e) {
    error.value = String(e)
  } finally {
    loading.value = false
  }
}

watch(() => props.path, load, { immediate: true })

async function copy() {
  if (result.value?.content != null) {
    try {
      await navigator.clipboard.writeText(result.value.content)
      toast.success(t('common.copied'))
    } catch {
      await invoke('copy_text', { text: result.value.content })
      toast.success(t('common.copied'))
    }
  }
}

function openEditor() {
  invoke('open_text', { path: props.path }).catch((e) => toast.error(String(e)))
}
function reveal() {
  invoke('reveal_path', { path: props.path }).catch((e) => toast.error(String(e)))
}
</script>

<template>
  <div v-if="contentLines.length" style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 8px">
    <button v-if="followable" class="btn sm" :class="{ primary: following }" @click="toggleFollow">
      {{ following ? '⏸ ' + t('common.pause') : '▶ ' + t('files.follow') }}
    </button>
    <button
      class="btn sm"
      :class="{ primary: followFilter.trim().toLowerCase() === 'error' }"
      :title="t('files.quickErr')"
      @click="followFilter = followFilter.trim().toLowerCase() === 'error' ? '' : 'error'"
    >⚡ ERROR</button>
    <input
      v-model="followFilter"
      class="input mono"
      style="flex: 1; min-width: 160px; font-size: 11.5px; padding: 4px 10px"
      :placeholder="t('files.followFilter')"
    />
    <span v-if="following" class="tag ok" style="font-size: 10px">LIVE</span>
    <span v-if="followFilter.trim() && !followable" class="tag mono" style="font-size: 10px">{{ filteredLines.length }}/{{ contentLines.length }}</span>
    <span v-if="followFilter.trim()" class="tag mono" style="font-size: 10px">{{ filteredLines.length }}/{{ contentLines.length }}</span>
    <button class="btn sm" :title="t('files.jumpBottom')" @click="logBox && (logBox.scrollTop = logBox.scrollHeight)">⤓</button>
  </div>
  <div ref="logBox" class="log-box" style="max-height: 52vh; min-height: 200px">
    <template v-if="loading"><span class="spin"></span> {{ t('common.loading') }}</template>
    <template v-else-if="error"><span style="color: var(--err)">{{ error }}</span></template>
    <template v-else-if="result">
      <template v-if="result.isDir && result.entries">
        <div v-if="!result.entries.length" class="empty">{{ t('common.none') }}</div>
        <div v-for="e in result.entries" :key="e.path">
          <span v-if="e.isDir">📁</span><span v-else>📄</span>
          {{ e.path.split('/').pop() }}{{ e.isDir ? '/' : '' }}
        </div>
      </template>
      <template v-else-if="highlightable">
        <div v-for="(ln, i) in (followFilter.trim() ? filteredLines : contentLines)" :key="i" :class="lineClass(ln)">{{ ln }}</div>
      </template>
      <template v-else>{{ result.content }}</template>
      <div v-if="result.truncated" class="muted" style="margin-top: 8px">… (2MB max)</div>
    </template>
  </div>
  <div class="btn-group" style="margin-top: 12px">
    <button class="btn sm" @click="copy">{{ t('common.copy') }}</button>
    <button class="btn sm" @click="openEditor">{{ t('svc.openEditor') }}</button>
    <button class="btn sm" @click="reveal">{{ t('svc.reveal') }}</button>
  </div>
</template>
