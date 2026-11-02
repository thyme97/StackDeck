<script setup lang="ts">
// JSON → TypeScript 接口生成（H16）：纯前端零依赖，粘贴 JSON 即出 interface
import { computed, ref } from 'vue'
import { useCopy } from '../../composables/useCopy'
import { t } from '../../i18n'
import { jsonToTs } from '../../utils/json2ts'

const { copy } = useCopy()

const input = ref('')
const rootName = ref('Root')

const result = computed(() => jsonToTs(rootName.value, input.value))
const hasOut = computed(() => !input.value.trim() === false && result.value.error === '' && result.value.code.length > 0)
</script>

<template>
  <div class="card">
    <h3>{{ t('tools.json2ts') }}</h3>
    <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.desc.json2ts') }}</div>
    <div style="display: flex; gap: 8px; margin-bottom: 8px; align-items: center">
      <span class="muted" style="font-size: 11.5px">{{ t('jts.root') }}</span>
      <input class="input mono" v-model="rootName" style="width: 160px" />
      <span style="flex: 1"></span>
      <button v-if="hasOut" class="btn sm" @click="copy(result.code)">📋 {{ t('common.copy') }}</button>
    </div>
    <div style="display: grid; grid-template-columns: 1fr 1fr; gap: 10px">
      <textarea
        v-model="input"
        class="input mono"
        :placeholder="t('jts.inPh')"
        style="height: 46vh; resize: vertical; white-space: pre"
        spellcheck="false"
      ></textarea>
      <div class="mono" style="height: 46vh; overflow: auto; border: 1px solid var(--line); border-radius: 8px; background: var(--bg-1); padding: 10px 12px; font-size: 12px; white-space: pre">
        <span v-if="result.error" style="color: var(--err)">{{ result.error }}</span>
        <template v-else>{{ result.code || t('jts.waiting') }}</template>
      </div>
    </div>
  </div>
</template>
