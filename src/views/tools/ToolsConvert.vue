<script setup lang="ts">
// 转换：时间戳 / 进制 / 颜色
import { onMounted, ref, computed } from 'vue'
import { invoke } from '../../api/client'
import { errText } from '../../utils'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import { t } from '../../i18n'

const toasts = useToastStore()
const { copy } = useCopy()

// 时间戳（自动判别：10 位=秒，13 位=毫秒；开关可强制指定）
const tsIn = ref<string>(String(Math.floor(Date.now() / 1000)))
const tsOut = ref('')
const tsAuto = ref(true)
const tsMs = ref(false)
// 判定输入按毫秒还是秒解析：>1e11 一律视为毫秒
function tsIsMs(n: number): boolean {
  if (!tsAuto.value) return tsMs.value
  return Math.abs(n) > 1e11
}
function tsToDate() {
  const n = Number(tsIn.value)
  if (!Number.isFinite(n)) return toasts.error('Invalid timestamp')
  tsOut.value = new Date(tsIsMs(n) ? n : n * 1000).toLocaleString()
}
function dateToTs() {
  const d = new Date(tsIn.value)
  if (Number.isNaN(d.getTime())) return toasts.error('Invalid date')
  const n = d.getTime()
  // 输出跟随判定模式：自动时按输入长度习惯（13 位毫秒 / 10 位秒）
  const useMs = tsAuto.value ? tsIn.value.replace(/\D/g, '').length >= 13 : tsMs.value
  tsOut.value = useMs ? String(n) : String(Math.floor(n / 1000))
}
function tsNow() {
  const useMs = tsAuto.value ? tsIn.value.replace(/\D/g, '').length >= 13 : tsMs.value
  tsIn.value = useMs ? String(Date.now()) : String(Math.floor(Date.now() / 1000))
}

// 进制转换（BigInt）
// cron 表达式解析（F1）
const cronIn = ref('*/15 9-17 * * 1-5')
const cronDesc = ref('')
const cronTimes = ref<number[]>([])
const cronRunning = ref(false)

async function cronParse() {
  cronRunning.value = true
  try {
    cronDesc.value = await invoke<string>('cron_describe_expr', { expr: cronIn.value })
    const ts = await invoke<number[]>('cron_next_times', { expr: cronIn.value, count: 5 })
    cronTimes.value = ts
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    cronRunning.value = false
  }
}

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

// 颜色（HEX / RGB / HSL 三向）
const colorHex = ref('#4f8cff')
const colorRgb = ref('79, 140, 255')
const colorHsl = ref('219, 100%, 65%')
const colorPreview = ref('#4f8cff')

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  r /= 255; g /= 255; b /= 255
  const max = Math.max(r, g, b), min = Math.min(r, g, b)
  const l = (max + min) / 2
  if (max === min) return [0, 0, Math.round(l * 100)]
  const d = max - min
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min)
  let h = 0
  if (max === r) h = ((g - b) / d + (g < b ? 6 : 0)) / 6
  else if (max === g) h = ((b - r) / d + 2) / 6
  else h = ((r - g) / d + 4) / 6
  return [Math.round(h * 360), Math.round(s * 100), Math.round(l * 100)]
}
function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  h = ((h % 360) + 360) % 360 / 360; s /= 100; l /= 100
  if (s === 0) { const v = Math.round(l * 255); return [v, v, v] }
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s
  const p = 2 * l - q
  const hue = (t: number) => {
    if (t < 0) t += 1
    if (t > 1) t -= 1
    if (t < 1 / 6) return p + (q - p) * 6 * t
    if (t < 1 / 2) return q
    if (t < 2 / 3) return p + (q - p) * (2 / 3 - t) * 6
    return p
  }
  return [Math.round(hue(h + 1 / 3) * 255), Math.round(hue(h) * 255), Math.round(hue(h - 1 / 3) * 255)]
}
function updatePreview(hex: string) {
  if (/^#[0-9a-fA-F]{6}$/.test(hex)) colorPreview.value = hex
}
function hexToRgb() {
  const h = colorHex.value.trim().replace(/^#/, '')
  if (!/^[0-9a-fA-F]{6}$/.test(h)) return toasts.error('Invalid HEX')
  const n = parseInt(h, 16)
  const r = (n >> 16) & 255, g = (n >> 8) & 255, b = n & 255
  colorRgb.value = `${r}, ${g}, ${b}`
  const [hh, ss, ll] = rgbToHsl(r, g, b)
  colorHsl.value = `${hh}, ${ss}%, ${ll}%`
  updatePreview('#' + h)
}
function rgbToHex() {
  const parts = colorRgb.value.split(',').map((x) => parseInt(x.trim(), 10))
  if (parts.length !== 3 || parts.some((n) => Number.isNaN(n) || n < 0 || n > 255)) {
    return toasts.error('Invalid RGB')
  }
  const [r, g, b] = parts
  const hex = '#' + [r, g, b].map((n) => n.toString(16).padStart(2, '0')).join('')
  const [hh, ss, ll] = rgbToHsl(r, g, b)
  colorHsl.value = `${hh}, ${ss}%, ${ll}%`
  colorHex.value = hex
  updatePreview(hex)
}
function hslToHexStr() {
  const parts = colorHsl.value.split(',').map((x) => parseFloat(x.trim()))
  if (parts.length !== 3 || parts.some((n) => Number.isNaN(n))) return toasts.error('Invalid HSL')
  const [r, g, b] = hslToRgb(parts[0], parts[1], parts[2])
  if ([r, g, b].some((n) => n < 0 || n > 255)) return toasts.error('Invalid HSL')
  colorRgb.value = `${r}, ${g}, ${b}`
  const hex = '#' + [r, g, b].map((n) => n.toString(16).padStart(2, '0')).join('')
  colorHex.value = hex
  updatePreview(hex)
}

onMounted(() => {
  tsToDate()
})

// ---- 命名风格转换器：拆词 → 六种形态一键生成 ----
const caseIn = ref('user_account_name')
function splitWords(input: string): string[] {
  return input
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1 $2')
    .split(/[^A-Za-z0-9]+/)
    .filter(Boolean)
}
const caseWords = computed(() => splitWords(caseIn.value).map((w) => w.toLowerCase()))
const cap = (w: string) => w.charAt(0).toUpperCase() + w.slice(1)
const caseRows = computed(() => {
  const w = caseWords.value
  if (!w.length) return []
  return [
    { key: 'camel', label: t('tools.caseCamel'), value: w.map((x, i) => (i ? cap(x) : x)).join('') },
    { key: 'pascal', label: t('tools.casePascal'), value: w.map(cap).join('') },
    { key: 'snake', label: t('tools.caseSnake'), value: w.join('_') },
    { key: 'kebab', label: t('tools.caseKebab'), value: w.join('-') },
    { key: 'constant', label: t('tools.caseConstant'), value: w.join('_').toUpperCase() },
    { key: 'title', label: t('tools.caseTitle'), value: w.map(cap).join(' ') }
  ]
})
const copiedKey = ref('')
async function copyCase(key: string, value: string) {
  await copy(value)
  copiedKey.value = key
  setTimeout(() => (copiedKey.value = ''), 1500)
}

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
const pick = (k: string) => !props.sub || props.sub === k
</script>

<template>
  <div class="grid-2" style="align-items: start">
    <!-- 时间戳 -->
    <!-- cron 表达式解析（F1） -->
    <div v-if="pick('cron')" class="card">
      <h3>{{ t('tools.cron') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.desc.cron') }}</div>
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input class="input mono" v-model="cronIn" :placeholder="t('tools.cronPh')" style="flex: 1" @keyup.enter="cronParse" />
        <button class="btn sm primary" :disabled="cronRunning || !cronIn.trim()" @click="cronParse">{{ t('tools.regexRun') }}</button>
      </div>
      <template v-if="cronDesc">
        <div class="log-box mono" style="padding: 10px; margin-bottom: 8px; font-size: 13px">{{ cronDesc }}</div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.cronNext') }}</div>
        <div class="log-box mono" style="padding: 10px">
          <div v-for="(ts, i) in cronTimes" :key="i" style="padding: 1px 0">
            {{ new Date(ts * 1000).toLocaleString() }}
            <span class="muted" style="font-size: 10px">({{ ts }})</span>
          </div>
        </div>
      </template>
    </div>

    <div v-if="pick('timestamp')" class="card">
      <h3>{{ t('tools.timestamp') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
        <input class="input mono" v-model="tsIn" style="flex: 1; min-width: 180px" />
        <label style="font-size: 12px; display: flex; gap: 5px; align-items: center" :title="t('tools.tsAutoHint')">
          <input type="checkbox" v-model="tsAuto" /> {{ t('tools.tsAuto') }}
        </label>
        <label v-if="!tsAuto" style="font-size: 12px; display: flex; gap: 5px; align-items: center">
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
          <input class="input mono" v-model="colorRgb" :placeholder="t('tools.colorRgb')" style="width: 100%; margin-bottom: 6px" @keyup.enter="rgbToHex" />
          <input class="input mono" v-model="colorHsl" :placeholder="t('tools.colorHsl')" style="width: 100%" @keyup.enter="hslToHexStr" />
        </div>
      </div>
      <div class="btn-group" style="flex-wrap: wrap">
        <button class="btn sm primary" @click="hexToRgb">{{ t('tools.colorToRgb') }}</button>
        <button class="btn sm" @click="rgbToHex">{{ t('tools.colorToHex') }}</button>
        <button class="btn sm" @click="hslToHexStr">{{ t('tools.colorFromHsl') }}</button>
        <button class="btn sm" @click="copy(colorHex)">{{ t('common.copy') }}</button>
      </div>
    </div>
  </div>
    <!-- 命名风格 -->
    <div v-if="pick('case')" class="card">
      <h3>{{ t('tools.case') }}</h3>
      <input
        class="input mono"
        v-model="caseIn"
        :placeholder="t('tools.casePh')"
        style="width: 100%; margin-bottom: 10px"
      />
      <div v-for="r in caseRows" :key="r.key" style="display: flex; align-items: center; gap: 8px; padding: 5px 0">
        <span class="muted" style="width: 92px; flex: none; font-size: 11.5px">{{ r.label }}</span>
        <span class="mono" style="flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{{ r.value }}</span>
        <button class="btn sm" style="flex: none" @click="copyCase(r.key, r.value)">
          {{ copiedKey === r.key ? '✓' : t('common.copy') }}
        </button>
      </div>
    </div>

    <!-- JSON ⇄ YAML/TOML -->
</template>
