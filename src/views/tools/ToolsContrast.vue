<script setup lang="ts">
// WCAG 对比度检查器（H23）：前景/背景色实时判定 AA/AAA，纯前端
import { computed, ref } from 'vue'
import { t } from '../../i18n'
import { wcagLevels } from '../../utils/contrast'

const fg = ref('#333333')
const bg = ref('#ffffff')

const levels = computed(() => wcagLevels(fg.value, bg.value))
const ratioText = computed(() => (levels.value ? levels.value.ratio.toFixed(2) : '—'))
const valid = computed(() => !!levels.value)

const badges = computed(() => {
  const l = levels.value
  if (!l) return []
  return [
    { label: 'AA ' + t('ct.normal'), ok: l.aaNormal },
    { label: 'AA ' + t('ct.large'), ok: l.aaLarge },
    { label: 'AAA ' + t('ct.normal'), ok: l.aaaNormal },
    { label: 'AAA ' + t('ct.large'), ok: l.aaaLarge }
  ]
})
function swap() {
  const f = fg.value
  fg.value = bg.value
  bg.value = f
}
</script>

<template>
  <div class="card">
    <h3>{{ t('tools.contrast') }}</h3>
    <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.desc.contrast') }}</div>
    <div style="display: flex; gap: 12px; align-items: center; flex-wrap: wrap; margin-bottom: 10px">
      <label style="display: flex; gap: 6px; align-items: center; font-size: 12px">
        {{ t('ct.fg') }}
        <input type="color" v-model="fg" style="width: 42px; height: 30px; border: none; background: none" />
        <input class="input mono" v-model="fg" style="width: 96px" spellcheck="false" />
      </label>
      <button class="btn sm" @click="swap">⇄</button>
      <label style="display: flex; gap: 6px; align-items: center; font-size: 12px">
        {{ t('ct.bg') }}
        <input type="color" v-model="bg" style="width: 42px; height: 30px; border: none; background: none" />
        <input class="input mono" v-model="bg" style="width: 96px" spellcheck="false" />
      </label>
      <span style="font-size: 26px; font-weight: 700; margin-left: auto" :style="valid && levels!.aaNormal ? 'color: var(--ok)' : 'color: var(--warn)'">
        {{ ratioText }}
      </span>
    </div>
    <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px">
      <template v-if="valid">
        <span v-for="b in badges" :key="b.label" class="tag" :class="b.ok ? 'ok' : ''" style="font-size: 11px">
          {{ b.ok ? '✓' : '✕' }} {{ b.label }}
        </span>
      </template>
      <span v-else class="tag warn" style="font-size: 11px">{{ t('ct.invalid') }}</span>
    </div>
    <div
      v-if="valid"
      :style="{ background: bg, color: fg, padding: '22px 18px', borderRadius: '10px', border: '1px solid var(--line)', fontSize: '16px', lineHeight: 1.6 }"
    >
      <div style="font-size: 22px; font-weight: 700; margin-bottom: 6px">{{ t('ct.sampleLarge') }}</div>
      {{ t('ct.sampleBody') }}
    </div>
  </div>
</template>
