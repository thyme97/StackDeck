<script setup lang="ts">
// 配置在线编辑器（F32）：读取 → textarea 编辑 → 保存前自动 .stackdeck.bak 备份 → write_file
import { onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'
import { confirmDialog } from '../composables/confirm'

const toasts = useToastStore()

const props = defineProps<{ path: string }>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'saved'): void }>()

const content = ref('')
const original = ref('')
const loading = ref(false)
const saving = ref(false)
const tooBig = ref(false)

function isDirty(): boolean {
  return content.value !== original.value
}

async function load() {
  loading.value = true
  try {
    const r = await invoke<{ content?: string; isDir?: boolean }>('read_path', { path: props.path })
    content.value = r.content ?? ''
    original.value = content.value
    tooBig.value = content.value.length > 500_000
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

async function save() {
  if (!isDirty()) return
  if (!(await confirmDialog(t('edit.saveConfirm', { path: props.path.split('/').pop() ?? props.path })))) return
  saving.value = true
  try {
    const backup = await invoke<string>('backup_file', { path: props.path })
    await invoke('write_file', { path: props.path, content: content.value })
    original.value = content.value
    toasts.success(t('edit.saved', { backup: backup.split('/').pop() ?? backup }))
    emit('saved')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    saving.value = false
  }
}

onMounted(load)
</script>

<template>
  <div class="ef-body">
    <div class="muted" style="font-size: 11px; margin-bottom: 8px">
      {{ t('edit.hint') }}
      <span v-if="isDirty()" class="tag warn" style="font-size: 10px; margin-left: 6px">{{ t('edit.unsaved') }}</span>
    </div>
    <textarea
      v-model="content"
      class="input mono"
      :disabled="loading || tooBig"
      :style="`width: 100%; height: 46vh; font-size: 12px; resize: vertical; ${tooBig ? 'opacity: 0.5' : ''}`"
      spellcheck="false"
    ></textarea>
    <div style="display: flex; gap: 8px; margin-top: 10px; align-items: center">
      <span class="muted mono" style="font-size: 11px; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{{ path }}</span>
      <button class="btn sm danger" :disabled="!isDirty() || saving" @click="content = original">
        {{ t('edit.revert') }}
      </button>
      <button class="btn sm primary" :disabled="!isDirty() || saving || tooBig" @click="save">
        <span v-if="saving" class="spin"></span>
        {{ t('edit.save') }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.ef-body {
  display: flex;
  flex-direction: column;
}
textarea {
  line-height: 1.5;
  white-space: pre;
  overflow: auto;
  tab-size: 4;
}
</style>
