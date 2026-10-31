<script setup lang="ts">
// JSON ⇄ YAML / TOML 互转（DevToys 收官）：serde_json::Value 中转，null 键在 TOML 目标被剔除
import { ref } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import { errText } from '../../utils'
import { t } from '../../i18n'

const toasts = useToastStore()
const { copy } = useCopy()

const from = ref<'json' | 'yaml' | 'toml'>('json')
const input = ref('')
const output = ref('')
const busy = ref(false)

const TO_TARGETS: Record<string, { value: string; label: string }[]> = {
  json: [
    { value: 'yaml', label: 'YAML' },
    { value: 'toml', label: 'TOML' },
    { value: 'json-min', label: 'JSON（压缩）' }
  ],
  yaml: [
    { value: 'json', label: 'JSON' },
    { value: 'toml', label: 'TOML' }
  ],
  toml: [
    { value: 'json', label: 'JSON' },
    { value: 'yaml', label: 'YAML' }
  ]
}

async function run(to: string) {
  if (!input.value.trim()) return
  busy.value = true
  try {
    output.value = await invoke<string>('convert_format', { from: from.value, to, text: input.value })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

function swap() {
  // 把结果区换到输入侧（目标格式推断）
  if (!output.value.trim()) return
  input.value = output.value
  output.value = ''
  if (from.value === 'json') from.value = 'yaml'
  else if (from.value === 'yaml') from.value = 'toml'
  else from.value = 'json'
}
</script>

<template>
  <div class="card" style="grid-column: 1 / -1">
    <h3>{{ t('tools.jsonYaml') }}</h3>
    <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 10px">
      <span class="muted" style="font-size: 12px">{{ t('tools.jyFrom') }}</span>
      <select v-model="from" class="input" style="width: 110px">
        <option value="json">JSON</option>
        <option value="yaml">YAML</option>
        <option value="toml">TOML</option>
      </select>
      <button
        v-for="tgt in TO_TARGETS[from]"
        :key="tgt.value"
        class="btn sm primary"
        :disabled="busy || !input.trim()"
        @click="run(tgt.value)"
      >
        <span v-if="busy" class="spin"></span>
        → {{ tgt.label }}
      </button>
      <span style="flex: 1"></span>
      <button class="btn sm" :disabled="!output.trim()" @click="swap">{{ t('tools.jySwap') }}</button>
    </div>
    <div class="grid-2" style="align-items: start">
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.input') }}</div>
        <textarea v-model="input" class="input mono" rows="12" style="font-size: 12px" spellcheck="false" />
      </div>
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.output') }}</div>
        <pre v-if="output" class="log-box mono" style="min-height: 260px; max-height: 320px; white-space: pre-wrap; word-break: break-all; user-select: text">{{ output }}</pre>
        <div v-else class="empty" style="min-height: 260px; display: flex; align-items: center; justify-content: center">{{ t('tools.jyHint') }}</div>
        <button v-if="output" class="btn sm" style="margin-top: 8px" @click="copy(output)">{{ t('common.copy') }}</button>
      </div>
    </div>
  </div>
</template>
