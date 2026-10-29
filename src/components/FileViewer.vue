<script setup lang="ts">
// 通用文件查看器：文件内容 / 目录列表，支持复制与在编辑器中打开
import { ref, watch } from 'vue'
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
  <div class="log-box" style="max-height: 52vh; min-height: 200px">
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
