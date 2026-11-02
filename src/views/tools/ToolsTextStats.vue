<script setup lang="ts">
// 文本统计（J2 → 修活原注册表死链）：字符/词/行/字节 + 最长行 + 词频 Top5 + 去重，纯前端零依赖
// i18n 键沿用原 tools.st* 系列（单一来源，不新增键）
import { computed, ref } from 'vue'
import { useCopy } from '../../composables/useCopy'
import { t } from '../../i18n'

const { copy } = useCopy()

const input = ref('')

const stats = computed(() => {
  const s = input.value
  const lines = s ? s.split('\n') : []
  const nonEmpty = lines.filter((l) => l.trim()).length
  const longest = lines.reduce((acc, l) => Math.max(acc, l.length), 0)
  const words = s.trim() ? s.trim().split(/\s+/) : []
  const freq = new Map<string, number>()
  for (const w of words) {
    const k = w.toLowerCase().replace(/[^\p{L}\p{N}_-]/gu, '')
    if (k) freq.set(k, (freq.get(k) ?? 0) + 1)
  }
  const top = [...freq.entries()].sort((a, b) => b[1] - a[1]).slice(0, 5)
  return {
    chars: s.length,
    words: words.length,
    lines: lines.length,
    nonEmpty,
    longest,
    bytes: new TextEncoder().encode(s).length,
    top,
    uniq: [...new Set(words)].join(' ')
  }
})
</script>

<template>
  <div class="card">
    <h3>{{ t('tools.textStats') }}</h3>
    <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.desc.textStats') }}</div>
    <textarea
      v-model="input"
      class="input mono"
      :placeholder="t('tools.stPh')"
      style="height: 26vh; resize: vertical; margin-bottom: 10px"
      spellcheck="false"
    ></textarea>
    <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 10px">
      <span class="tag mono" style="font-size: 12px; padding: 5px 12px">{{ t('tools.stChars') }} <b>{{ stats.chars }}</b></span>
      <span class="tag mono" style="font-size: 12px; padding: 5px 12px">{{ t('tools.stWords') }} <b>{{ stats.words }}</b></span>
      <span class="tag mono" style="font-size: 12px; padding: 5px 12px">{{ t('tools.stLines') }} <b>{{ stats.lines }}</b></span>
      <span class="tag mono" style="font-size: 12px; padding: 5px 12px">{{ t('tools.stNonEmpty') }} <b>{{ stats.nonEmpty }}</b></span>
      <span class="tag mono" style="font-size: 12px; padding: 5px 12px">{{ t('tools.stLongest') }} <b>{{ stats.longest }}</b></span>
      <span class="tag mono" style="font-size: 12px; padding: 5px 12px">{{ t('tools.stBytes') }} <b>{{ stats.bytes }}</b></span>
    </div>
    <template v-if="input.trim()">
      <div class="muted" style="font-size: 11.5px; margin-bottom: 4px">{{ t('tools.stTop') }}</div>
      <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 10px">
        <span v-for="[w, n] in stats.top" :key="w" class="tag mono" style="font-size: 11.5px">{{ w }} ×{{ n }}</span>
        <span v-if="!stats.top.length" class="muted" style="font-size: 11.5px">—</span>
      </div>
      <div style="display: flex; gap: 8px; align-items: center">
        <span class="muted" style="font-size: 11.5px">{{ t('tools.stUniq') }}</span>
        <span class="mono" style="flex: 1; font-size: 11.5px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{{ stats.uniq.slice(0, 120) }}{{ stats.uniq.length > 120 ? '…' : '' }}</span>
        <button class="btn sm" @click="copy(stats.uniq)">{{ t('common.copy') }}</button>
      </div>
    </template>
  </div>
</template>
