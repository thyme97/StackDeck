<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'

const toasts = useToastStore()
const content = ref('')
const loading = ref(false)
const saving = ref(false)
const loadedEmpty = ref(false)

// 语义预览：对每条 cron 表达式调用后端描述器
const previews = ref<{ expr: string; desc: string }[]>([])
let previewTimer: number | undefined

function schedulePreview() {
  if (previewTimer) window.clearTimeout(previewTimer)
  previewTimer = window.setTimeout(runPreview, 400)
}

async function runPreview() {
  const exprs = content.value
    .split('\n')
    .map((l) => l.trim())
    .filter((l) => l && !l.startsWith('#'))
    .map((l) => l.split('#')[0].trim())
    .filter(Boolean)
  if (!exprs.length) {
    previews.value = []
    return
  }
  try {
    const descs = await invoke<string[]>('describe_cron', { exprs })
    previews.value = exprs.map((expr, i) => ({ expr, desc: descs[i] ?? '' }))
  } catch {
    previews.value = []
  }
}

const previewList = computed(() => previews.value)

async function load() {
  loading.value = true
  try {
    content.value = await invoke<string>('get_crontab')
    loadedEmpty.value = content.value.trim() === ''
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    loading.value = false
  }
}

async function save() {
  saving.value = true
  try {
    await invoke('save_crontab', { content: content.value })
    toasts.success(t('crontab.saved'))
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    saving.value = false
  }
}

const examples = [
  { expr: '* * * * *', key: 'crontab.ex1' },
  { expr: '0 * * * *', key: 'crontab.ex2' },
  { expr: '0 2 * * *', key: 'crontab.ex3' },
  { expr: '0 9 * * 1', key: 'crontab.ex4' },
  { expr: '0 0 1 * *', key: 'crontab.ex5' }
]

function insert(expr: string) {
  content.value += (content.value.endsWith('\n') || content.value === '' ? '' : '\n') + `${expr} # `
}

onMounted(() => {
  load()
  schedulePreview()
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.crontab') }}</h1>
    <span class="muted" style="font-size: 12px">{{ t('crontab.hint') }}</span>
    <span class="spacer"></span>
    <button class="btn sm" :disabled="loading" @click="load">
      <span v-if="loading" class="spin"></span>
      {{ t('common.refresh') }}
    </button>
    <button class="btn primary sm" :disabled="saving" @click="save">
      <span v-if="saving" class="spin"></span>
      {{ t('common.save') }}
    </button>
  </div>

  <div class="grid-2" style="align-items: start; grid-template-columns: 2fr 1fr">
    <div class="card">
      <div v-if="loadedEmpty" class="muted" style="font-size: 12px; margin-bottom: 8px">
        {{ t('crontab.empty') }}
      </div>
      <textarea class="input" rows="16" v-model="content" spellcheck="false" @input="schedulePreview"></textarea>

      <div v-if="previewList.length" style="margin-top: 12px">
        <div class="muted" style="font-size: 11.5px; margin-bottom: 6px">{{ t('crontab.preview') }}</div>
        <div v-for="(p, i) in previewList" :key="i" class="path-row" style="padding: 5px 10px">
          <span class="mono" style="font-size: 11.5px; flex: none">{{ p.expr }}</span>
          <span style="flex: 1"></span>
          <span class="tag info" style="font-size: 10.5px">{{ p.desc || '—' }}</span>
        </div>
      </div>
    </div>

    <div class="card">
      <h3>{{ t('crontab.examples') }}</h3>
      <div
        v-for="ex in examples"
        :key="ex.expr"
        class="path-row"
        style="cursor: pointer"
        @click="insert(ex.expr)"
      >
        <span class="mono" style="font-size: 12px; flex: 1">{{ ex.expr }}</span>
        <span class="muted" style="font-size: 11.5px">{{ t(ex.key) }}</span>
      </div>
      <p class="muted" style="font-size: 11.5px; margin-top: 10px">
        分　钟　小时　日　月　星期
      </p>
    </div>
  </div>
</template>
