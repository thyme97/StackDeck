<script setup lang="ts">
// 配置在线编辑器（F32）：读取 → textarea 编辑 → 保存前自动 .stackdeck.bak 备份 → write_file
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'
import { highlightConfig, langForPath } from '../utils/highlight'
import { confirmDialog } from '../composables/confirm'

const toasts = useToastStore()

const props = defineProps<{ path: string }>()
const emit = defineEmits<{ (e: 'close'): void; (e: 'saved'): void }>()

const content = ref('')
const original = ref('')
const loading = ref(false)
const saving = ref(false)
const tooBig = ref(false)


// G2：语法着色双层渲染
const lang = computed(() => langForPath(props.path))
const hlHtml = computed(() => highlightConfig(content.value, lang.value))
const taRef = ref<HTMLTextAreaElement | null>(null)
const hlRef = ref<HTMLDivElement | null>(null)
function syncScroll() {
  if (taRef.value && hlRef.value) {
    hlRef.value.scrollTop = taRef.value.scrollTop
    hlRef.value.scrollLeft = taRef.value.scrollLeft
  }
}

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
    await checkBak()
    emit('saved')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    saving.value = false
  }
}

// F33：.bak 回滚
const bakPath = () => `${props.path}.stackdeck.bak`
const bakExists = ref(false)
const bakContent = ref('')

async function checkBak() {
  try {
    const r = await invoke<{ content?: string }>('read_path', { path: bakPath() })
    bakContent.value = r.content ?? ''
    bakExists.value = true
  } catch {
    bakExists.value = false
    bakContent.value = ''
  }
}

async function restoreBak() {
  if (!(await confirmDialog(t('edit.restoreConfirm')))) return
  saving.value = true
  try {
    await invoke('write_file', { path: props.path, content: bakContent.value })
    content.value = bakContent.value
    original.value = bakContent.value
    toasts.success(t('edit.restored'))
    emit('saved')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    saving.value = false
  }
}

// F34：Cmd/Ctrl+S 保存
function onKey(e: KeyboardEvent) {
  if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') {
    e.preventDefault()
    if (isDirty() && !saving.value && !tooBig.value) void save()
  }
}
onMounted(() => {
  window.addEventListener('keydown', onKey)
})
onUnmounted(() => {
  window.removeEventListener('keydown', onKey)
})

onMounted(load)
checkBak()
</script>

<template>
  <div class="ef-body">
    <div class="muted" style="font-size: 11px; margin-bottom: 8px">
      {{ t('edit.hint') }}
      <span v-if="isDirty()" class="tag warn" style="font-size: 10px; margin-left: 6px">{{ t('edit.unsaved') }}</span>
    </div>
    <div class="ef-editor" :class="{ dim: tooBig }">
      <div
        ref="hlRef"
        class="ef-hl mono"
        aria-hidden="true"
        v-html="hlHtml"
      ></div>
      <textarea
        ref="taRef"
        v-model="content"
        class="input mono ef-input"
        :disabled="loading || tooBig"
        spellcheck="false"
        @scroll="syncScroll"
      ></textarea>
    </div>
    <div style="display: flex; gap: 8px; margin-top: 10px; align-items: center">
      <span class="muted mono" style="font-size: 11px; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{{ path }}</span>
      <button class="btn sm danger" :disabled="!isDirty() || saving" @click="content = original">
        {{ t('edit.revert') }}
      </button>
      <button v-if="bakExists" class="btn sm" :disabled="saving" :title="t('edit.restoreTitle')" @click="restoreBak">
        ⟲ {{ t('edit.restore') }}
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
.ef-editor {
  position: relative;
  height: 46vh;
  border: 1px solid var(--line);
  border-radius: 8px;
  overflow: hidden;
  background: var(--bg-1);
}
.ef-editor.dim {
  opacity: 0.5;
}
.ef-hl,
.ef-input {
  position: absolute;
  inset: 0;
  margin: 0;
  padding: 10px 12px;
  font-size: 12px;
  line-height: 1.5;
  white-space: pre;
  overflow: auto;
  tab-size: 4;
  border: none;
}
.ef-hl {
  pointer-events: none;
  color: var(--text-1);
  background: transparent;
  z-index: 1;
}
.ef-input {
  background: transparent;
  color: transparent;
  caret-color: var(--text-1);
  resize: none;
  z-index: 2;
  width: 100%;
  height: 100%;
  outline: none;
}
.hl-comment { color: var(--text-3); font-style: italic; }
.hl-kw { color: var(--accent); font-weight: 600; }
.hl-key { color: var(--accent-2, #7aa2f7); }
.hl-str { color: #2f9d56; }
.hl-num { color: #d98a1f; }
</style>
