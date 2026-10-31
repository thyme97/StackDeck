<script setup lang="ts">
// .env 编辑器（Laravel Herd 思路）：KV 表格改值、敏感键掩码、保留注释与顺序、自动备份。
// 保存把 (key→value) 更新与新增行交给后端纯函数应用——注释/空行/原始顺序不动。
import { computed, ref } from 'vue'
import { invoke } from '../../api/client'
import { pickFile } from '../../api/dialog'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'

const toasts = useToastStore()

interface EnvEntry {
  kind: 'entry' | 'comment' | 'blank'
  key: string
  value: string
  comment: string | null
  secret: boolean
}

const envPath = ref('')
const pathInput = ref('')
const entries = ref<EnvEntry[]>([])
const edits = ref<Record<string, string>>({})
const newKey = ref('')
const newValue = ref('')
const revealed = ref<Set<string>>(new Set())
const busy = ref(false)

const dirtyCount = computed(() => Object.keys(edits.value).length)
const hasNew = computed(() => newKey.value.trim() !== '' && !entries.value.some((e) => e.key === newKey.value.trim()))

async function loadPath(path: string) {
  busy.value = true
  try {
    const r = await invoke<{ content: string }>('read_path', { path })
    envPath.value = path
    entries.value = await invoke<EnvEntry[]>('env_parse_text', { content: r.content })
    edits.value = {}
    revealed.value = new Set()
    newKey.value = ''
    newValue.value = ''
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

async function chooseFile() {
  const p = await pickFile()
  if (p) await loadPath(p)
}

// 拖入 .env 文件
function onDrop(e: DragEvent) {
  const f = e.dataTransfer?.files?.[0]
  if (!f) return
  e.preventDefault()
  const path = (f as unknown as { path?: string }).path
  if (path) {
    loadPath(path).catch(() => {})
    toasts.success(t('tools.dropped') + ': ' + f.name)
  }
}

function editValue(e: EnvEntry, val: string) {
  if (val === e.value) delete edits.value[e.key]
  else edits.value[e.key] = val
}

function toggleReveal(key: string) {
  const s = new Set(revealed.value)
  if (s.has(key)) s.delete(key)
  else s.add(key)
  revealed.value = s
}

function displayValue(e: EnvEntry): string {
  const cur = edits.value[e.key] ?? e.value
  if (e.secret && !revealed.value.has(e.key)) return '••••••••'
  return cur
}

async function save() {
  if (!envPath.value || (dirtyCount.value === 0 && !hasNew.value)) return
  busy.value = true
  try {
    const updates = Object.entries(edits.value).map(([k, v]) => [k, v] as [string, string])
    const append = hasNew.value ? [[newKey.value.trim(), newValue.value] as [string, string]] : []
    await invoke('env_file_save', { path: envPath.value, updates, append })
    toasts.success(t('tools.dotenvSaved'))
    await loadPath(envPath.value)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="card dropzone" @dragover.prevent @drop="onDrop">
    <div style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-bottom: 4px">
      <h3 style="margin: 0">{{ t('tools.dotenv') }}</h3>
      <span class="chip-missing" style="flex-shrink: 0">💾 {{ t('tools.dotenvBackupHint') }}</span>
    </div>
    <div style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-bottom: 12px">
      <button class="btn sm primary" @click="chooseFile">{{ t('tools.selectFile') }}</button>
      <input
        v-model="pathInput"
        class="input mono"
        style="flex: 1; min-width: 220px; font-size: 12px"
        placeholder=".env"
        @keyup.enter="loadPath(pathInput.trim() || pathInput)"
      />
      <button class="btn sm" :disabled="!pathInput.trim()" @click="loadPath(pathInput.trim())">
        {{ t('common.open') }}
      </button>
    </div>

    <template v-if="envPath && entries.length">
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px; flex-wrap: wrap">
        <span class="muted" style="font-size: 12px">{{ envPath }}</span>
        <span style="margin-left: auto"></span>
        <span v-if="dirtyCount" class="tag warn" style="font-size: 11px">
          {{ t('tools.dotenvDirty').replace('{n}', String(dirtyCount)) }}
        </span>
        <button
          class="btn sm primary"
          :disabled="busy || (dirtyCount === 0 && !hasNew)"
          @click="save"
        >
          <span v-if="busy" class="spin"></span>
          {{ t('tools.dotenvSave') }}
        </button>
      </div>

      <div class="log-box" style="max-height: 420px; padding: 6px 10px">
        <template v-for="(e, i) in entries" :key="i">
          <div v-if="e.kind === 'entry'" style="display: flex; gap: 8px; align-items: center; padding: 3px 0">
            <span class="mono" style="font-size: 12px; min-width: 150px; max-width: 220px; overflow: hidden; text-overflow: ellipsis" :title="e.key">
              {{ e.key }}<span v-if="e.secret" title="secret" style="color: var(--accent)"> 🔒</span>
            </span>
            <input
              v-if="!e.secret || revealed.has(e.key)"
              class="input mono"
              style="flex: 1; font-size: 12px; padding: 4px 8px"
              :value="edits[e.key] ?? e.value"
              @input="editValue(e, ($event.target as HTMLInputElement).value)"
            />
            <input
              v-else
              class="input mono"
              style="flex: 1; font-size: 12px; padding: 4px 8px; letter-spacing: 2px"
              :value="displayValue(e)"
              disabled
            />
            <button v-if="e.secret" class="btn sm" style="flex-shrink: 0" @click="toggleReveal(e.key)">
              {{ revealed.has(e.key) ? '🙈' : '👁' }}
            </button>
            <span v-if="e.comment" class="mono muted" style="font-size: 11px; flex-shrink: 0; max-width: 160px; overflow: hidden; text-overflow: ellipsis" :title="e.comment">
              {{ e.comment }}
            </span>
          </div>
          <div v-else-if="e.kind === 'comment'" class="mono muted" style="font-size: 11.5px; padding: 2px 0; user-select: text">
            {{ e.value }}
          </div>
        </template>
      </div>

      <!-- 新增键 -->
      <div style="display: flex; gap: 8px; align-items: center; margin-top: 10px">
        <input v-model="newKey" class="input mono" style="width: 170px; font-size: 12px" :placeholder="t('tools.dotenvNewKey')" />
        <input v-model="newValue" class="input mono" style="flex: 1; font-size: 12px" :placeholder="t('tools.dotenvNewValue')" />
        <button class="btn sm" :disabled="!hasNew" @click="save">{{ t('tools.dotenvAdd') }}</button>
      </div>
    </template>
  </div>
</template>
