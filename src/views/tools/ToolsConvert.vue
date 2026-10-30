<script setup lang="ts">
// 转换：时间戳 / 进制 / 颜色
import { onMounted, ref } from 'vue'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import { t } from '../../i18n'

const toasts = useToastStore()
const { copy } = useCopy()

// 时间戳
const tsIn = ref<string>(String(Math.floor(Date.now() / 1000)))
const tsOut = ref('')
const tsMs = ref(false)
function tsToDate() {
  const n = Number(tsIn.value)
  if (!Number.isFinite(n)) return toasts.error('Invalid timestamp')
  tsOut.value = new Date(tsMs.value ? n : n * 1000).toLocaleString()
}
function dateToTs() {
  const d = new Date(tsIn.value)
  if (Number.isNaN(d.getTime())) return toasts.error('Invalid date')
  tsOut.value = tsMs.value ? String(d.getTime()) : String(Math.floor(d.getTime() / 1000))
}
function tsNow() {
  tsIn.value = tsMs.value ? String(Date.now()) : String(Math.floor(Date.now() / 1000))
}

// 进制转换（BigInt）
const baseValue = ref('255')
const baseFrom = ref(10)
const baseTo = ref(16)
const baseOut = ref('')
function convertBase() {
  const raw = baseValue.value.trim()
  if (!raw) return
  try {
    const n = BigInt(parseIntSafe(raw, baseFrom.value))
    baseOut.value = n.toString(baseTo.value)
  } catch {
    toasts.error('Invalid number for base ' + baseFrom.value)
  }
}
function parseIntSafe(s: string, base: number): string {
  // 手动解析任意进制大整数（避免 Number 精度丢失）
  if (base < 2 || base > 36) throw new Error('bad base')
  let v = 0n
  let seen = false
  for (const ch of s.toLowerCase()) {
    if (ch === '_' || ch === ' ') continue
    const d = parseInt(ch, 36)
    if (Number.isNaN(d) || d >= base) throw new Error('bad digit')
    v = v * BigInt(base) + BigInt(d)
    seen = true
  }
  if (!seen) throw new Error('empty')
  return v.toString()
}

// 颜色
const colorHex = ref('#4f8cff')
const colorRgb = ref('79, 140, 255')
const colorPreview = ref('#4f8cff')
function updatePreview(hex: string) {
  if (/^#[0-9a-fA-F]{6}$/.test(hex)) colorPreview.value = hex
}
function hexToRgb() {
  const h = colorHex.value.trim().replace(/^#/, '')
  if (!/^[0-9a-fA-F]{6}$/.test(h)) return toasts.error('Invalid HEX')
  const n = parseInt(h, 16)
  colorRgb.value = `${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}`
  updatePreview('#' + h)
}
function rgbToHex() {
  const parts = colorRgb.value.split(',').map((s) => parseInt(s.trim(), 10))
  if (parts.length !== 3 || parts.some((n) => Number.isNaN(n) || n < 0 || n > 255)) {
    return toasts.error('Invalid RGB')
  }
  const hex = '#' + parts.map((n) => n.toString(16).padStart(2, '0')).join('')
  colorHex.value = hex
  updatePreview(hex)
}

onMounted(() => {
  tsToDate()
})

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
const pick = (k: string) => !props.sub || props.sub === k
</script>

<template>
  <div class="grid-2" style="align-items: start">
    <!-- 时间戳 -->
    <div v-if="pick('timestamp')" class="card">
      <h3>{{ t('tools.timestamp') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
        <input class="input mono" v-model="tsIn" style="flex: 1; min-width: 180px" />
        <label style="font-size: 12px; display: flex; gap: 5px; align-items: center">
          <input type="checkbox" v-model="tsMs" /> {{ t('tools.tsMs') }}
        </label>
        <button class="btn sm" @click="tsNow">{{ t('tools.tsNow') }}</button>
      </div>
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="tsToDate">{{ t('tools.tsToDate') }}</button>
        <button class="btn sm" @click="dateToTs">{{ t('tools.dateToTs') }}</button>
        <button v-if="tsOut" class="btn sm" @click="copy(tsOut)">{{ t('common.copy') }}</button>
      </div>
      <div class="log-box" style="padding: 10px">{{ tsOut || '—' }}</div>
    </div>

    <!-- 进制 -->
    <div v-if="pick('base')" class="card">
      <h3>{{ t('tools.base') }}</h3>
      <input class="input mono" v-model="baseValue" style="width: 100%; margin-bottom: 8px" />
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
        <span class="muted" style="font-size: 12px">{{ t('tools.baseFrom') }}</span>
        <input class="input mono" type="number" v-model.number="baseFrom" style="width: 70px" min="2" max="36" />
        <span class="muted" style="font-size: 12px">{{ t('tools.baseTo') }}</span>
        <input class="input mono" type="number" v-model.number="baseTo" style="width: 70px" min="2" max="36" />
        <button class="btn sm primary" @click="convertBase">{{ t('tools.generate') }}</button>
      </div>
      <div class="log-box mono" style="padding: 10px">{{ baseOut || '—' }}</div>
      <div class="btn-group" style="margin-top: 8px">
        <button v-if="baseOut" class="btn sm" @click="copy(baseOut)">{{ t('common.copy') }}</button>
      </div>
    </div>

    <!-- 颜色 -->
    <div v-if="pick('color')" class="card">
      <h3>{{ t('tools.color') }}</h3>
      <div style="display: flex; gap: 10px; align-items: center; margin-bottom: 10px">
        <div
          :style="`width: 42px; height: 42px; border-radius: 9px; border: 1px solid var(--border); background: ${colorPreview}`"
        ></div>
        <div style="flex: 1">
          <input class="input mono" v-model="colorHex" :placeholder="t('tools.colorHex')" style="width: 100%; margin-bottom: 6px" @keyup.enter="hexToRgb" />
          <input class="input mono" v-model="colorRgb" :placeholder="t('tools.colorRgb')" style="width: 100%" @keyup.enter="rgbToHex" />
        </div>
      </div>
      <div class="btn-group">
        <button class="btn sm primary" @click="hexToRgb">{{ t('tools.colorToRgb') }}</button>
        <button class="btn sm" @click="rgbToHex">{{ t('tools.colorToHex') }}</button>
        <button class="btn sm" @click="copy(colorHex)">{{ t('common.copy') }}</button>
      </div>
    </div>
  </div>
</template>
