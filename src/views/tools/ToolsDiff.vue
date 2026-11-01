<script setup lang="ts">
// 文本 Diff（DevToys）：行级 LCS 统一视图，增删着色 + 统计
import { ref, onMounted } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'

const toasts = useToastStore()

type DiffTag = 'same' | 'add' | 'del'
interface DiffLine {
  tag: DiffTag
  text: string
}
interface DiffStats {
  added: number
  removed: number
  same: number
}

const left = ref('')
const right = ref('')
const lines = ref<DiffLine[]>([])
const stats = ref<DiffStats | null>(null)
const busy = ref(false)

// F25：从服务配置一键送入的预填
const presetNote = ref('')
onMounted(() => {
  const l = sessionStorage.getItem('diffPresetL')
  const r = sessionStorage.getItem('diffPresetR')
  if (l !== null) left.value = l
  if (r !== null) right.value = r
  if (l !== null || r !== null) {
    const nameL = sessionStorage.getItem('diffPresetNameL')
    const nameR = sessionStorage.getItem('diffPresetNameR')
    if (nameL || nameR) presetNote.value = `${nameL || 'L'} ⇄ ${nameR || 'R'}`
    sessionStorage.removeItem('diffPresetL')
    sessionStorage.removeItem('diffPresetR')
    sessionStorage.removeItem('diffPresetNameL')
    sessionStorage.removeItem('diffPresetNameR')
  }
})


async function runDiff() {
  busy.value = true
  lines.value = []
  stats.value = null
  try {
    const [l, s] = await invoke<[DiffLine[], DiffStats]>('text_diff', { a: left.value, b: right.value })
    lines.value = l
    stats.value = s
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

function tagMark(tag: DiffTag): string {
  return tag === 'add' ? '+' : tag === 'del' ? '−' : ' '
}
</script>

<template>
  <div class="card" style="grid-column: 1 / -1">
    <h3>{{ t('tools.diff') }}</h3>
    <div v-if="presetNote" class="muted" style="font-size: 11px; margin-bottom: 6px">{{ presetNote }}</div>
    <div class="grid-2" style="align-items: start; margin-bottom: 10px">
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.diffOriginal') }}</div>
        <textarea v-model="left" class="input mono" rows="8" style="font-size: 12px" />
      </div>
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.diffModified') }}</div>
        <textarea v-model="right" class="input mono" rows="8" style="font-size: 12px" />
      </div>
    </div>
    <div style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap">
      <button class="btn sm primary" :disabled="busy || (!left.trim() && !right.trim())" @click="runDiff">
        <span v-if="busy" class="spin"></span>
        {{ t('tools.diffRun') }}
      </button>
      <span v-if="stats" style="display: flex; gap: 6px">
        <span class="tag ok" style="font-size: 11px">+{{ stats.added }}</span>
        <span class="tag err" style="font-size: 11px">−{{ stats.removed }}</span>
        <span class="tag" style="font-size: 11px">{{ t('tools.diffSame').replace('{n}', String(stats.same)) }}</span>
      </span>
    </div>

    <div v-if="lines.length" class="log-box mono" style="max-height: 360px; margin-top: 12px; font-size: 11.5px">
      <div
        v-for="(l, i) in lines"
        :key="i"
        :style="{
          color: l.tag === 'add' ? 'var(--ok)' : l.tag === 'del' ? 'var(--err)' : 'var(--text-2)',
          background: l.tag === 'add' ? 'rgba(52, 211, 153, 0.08)' : l.tag === 'del' ? 'rgba(248, 113, 113, 0.08)' : 'transparent',
          padding: '0 6px',
          whiteSpace: 'pre-wrap',
          wordBreak: 'break-all'
        }"
      >{{ tagMark(l.tag) }} {{ l.text }}</div>
    </div>
  </div>
</template>
