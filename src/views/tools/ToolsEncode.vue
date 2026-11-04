<script setup lang="ts">
// 编码转换：Base64 / Hex / URL / JSON 转义
import { ref, computed, watch } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import { t } from '../../i18n'

const toasts = useToastStore()
const { copy } = useCopy()

const b64In = ref('')
const b64Out = ref('')
function b64Encode() {
  try {
    b64Out.value = btoa(String.fromCharCode(...new TextEncoder().encode(b64In.value)))
  } catch (e) {
    toasts.error(String(e))
  }
}
function b64Decode() {
  try {
    let raw = b64In.value.trim()
    // data URI 自动识别：data:<mime>;base64,<data> → 剥前缀并标注类型
    let mime = ''
    const m = raw.match(/^data:([^;,]+);base64,\s*/i)
    if (m) {
      mime = m[1]
      raw = raw.slice(m[0].length)
    }
    const bin = atob(raw)
    const text = new TextDecoder().decode(Uint8Array.from(bin, (c) => c.charCodeAt(0)))
    b64Out.value = mime ? `[${mime}] ${text}` : text
  } catch (e) {
    toasts.error(String(e))
  }
}

const hexIn = ref('')
const hexOut = ref('')
function hexEncode() {
  hexOut.value = [...new TextEncoder().encode(hexIn.value)]
    .map((b) => b.toString(16).padStart(2, '0'))
    .join('')
}
function hexDecode() {
  const h = hexIn.value.trim().replace(/\s+/g, '')
  if (!/^[0-9a-fA-F]*$/.test(h) || h.length % 2) return toasts.error('Invalid hex')
  const bytes = new Uint8Array((h.match(/.{2}/g) ?? []).map((x) => parseInt(x, 16)))
  hexOut.value = new TextDecoder().decode(bytes)
}

const urlIn = ref('')
const urlOut = ref('')
function urlEncode() {
  urlOut.value = encodeURIComponent(urlIn.value)
}
function urlDecode() {
  try {
    urlOut.value = decodeURIComponent(urlIn.value)
  } catch (e) {
    toasts.error(String(e))
  }
}

const escIn = ref('')
const escOut = ref('')
function escString() {
  escOut.value = JSON.stringify(escIn.value).slice(1, -1)
}
function unescString() {
  try {
    escOut.value = JSON.parse(`"${escIn.value.replace(/(^|[^\\])"/g, '$1\\"')}"`)
  } catch (e) {
    toasts.error(String(e))
  }
}

// JSON 格式化 / 压缩 / 校验
const jsonIn = ref('')
const jsonOut = ref('')
const jsonOk = ref<boolean | null>(null)
function jsonFormat() {
  try {
    const v = JSON.parse(jsonIn.value)
    jsonOut.value = JSON.stringify(v, null, 2)
    jsonOk.value = true
  } catch (e) {
    jsonOk.value = false
    jsonOut.value = ''
    toasts.error(String(e).slice(0, 120))
  }
}
function jsonMinify() {
  try {
    const v = JSON.parse(jsonIn.value)
    jsonOut.value = JSON.stringify(v)
    jsonOk.value = true
  } catch (e) {
    jsonOk.value = false
    jsonOut.value = ''
    toasts.error(String(e).slice(0, 120))
  }
}
function jsonValidate() {
  try {
    const v = JSON.parse(jsonIn.value)
    jsonOk.value = true
    toasts.success(`✓ ${Array.isArray(v) ? 'array[' + v.length + ']' : typeof v}`)
    jsonOut.value = ''
  } catch (e) {
    jsonOk.value = false
    jsonOut.value = ''
    toasts.error(String(e).slice(0, 160))
  }
}

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
// F7/F8/F9：注册表并为功能组，组内子导航（同加密面板模式）
const SECTIONS = [{ k: 'codec', label: () => t('tools.codec'), tabs: [{ k: 'base64', i: 'tools.base64' }, { k: 'hex', i: 'tools.hex' }, { k: 'url', i: 'tools.url' }] }, { k: 'jsonTools', label: () => t('tools.jsonTools'), tabs: [{ k: 'jsonEscape', i: 'tools.jsonEscape' }, { k: 'json', i: 'tools.jsonFmt' }] }]
const KEY_TO_SECTION: Record<string, string> = { base64: 'codec', codec: 'codec', hex: 'codec', url: 'codec', jsonEscape: 'jsonTools', json: 'jsonTools', jsonTools: 'jsonTools' }
const section = ref(KEY_TO_SECTION[props.sub ?? SECTIONS[0].k] ?? SECTIONS[0].k)
const curTabs = computed(() => SECTIONS.find((s) => s.k === section.value)?.tabs ?? [])
const cardTab = ref(curTabs.value.some((x) => x.k === props.sub) ? (props.sub as string) : curTabs.value[0]?.k ?? '')
watch(
  () => props.sub,
  (sub) => {
    if (sub && KEY_TO_SECTION[sub]) {
      section.value = KEY_TO_SECTION[sub]
      if (curTabs.value.some((x) => x.k === sub)) cardTab.value = sub
    }
    if (!curTabs.value.some((x) => x.k === cardTab.value)) cardTab.value = curTabs.value[0]?.k ?? ''
  }
)
watch(section, () => {
  if (!curTabs.value.some((x) => x.k === cardTab.value)) cardTab.value = curTabs.value[0]?.k ?? ''
})
const pick = (k: string) => section.value === KEY_TO_SECTION[k] && (curTabs.value.length === 0 || cardTab.value === k)
</script>

<template>
  <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px">
    <button v-for="g in SECTIONS" :key="g.k" class="btn sm" :class="section === g.k ? 'primary' : ''" @click="section = g.k">
      {{ g.label() }}
    </button>
  </div>
  <div v-if="curTabs.length" style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px">
    <button v-for="tb in curTabs" :key="tb.k" class="btn sm" :class="cardTab === tb.k ? 'primary' : ''" @click="cardTab = tb.k">{{ t(tb.i) }}</button>
  </div>
  <div class="grid-2" style="align-items: start">
    <!-- Base64 -->
    <div v-if="pick('base64')" class="card">
      <h3>{{ t('tools.base64') }}</h3>
      <textarea class="input" rows="3" v-model="b64In" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="b64Encode">{{ t('tools.encode') }}</button>
        <button class="btn sm" @click="b64Decode">{{ t('tools.decode') }}</button>
        <button v-if="b64Out" class="btn sm" @click="copy(b64Out)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="b64Out" class="log-box" style="max-height: 120px">{{ b64Out }}</pre>
    </div>

    <!-- Hex -->
    <div v-if="pick('hex')" class="card">
      <h3>{{ t('tools.hex') }}</h3>
      <p class="muted" style="font-size: 11.5px; margin-bottom: 6px">{{ t('tools.hexHint') }}</p>
      <textarea class="input mono" rows="3" v-model="hexIn" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="hexEncode">{{ t('tools.encode') }}</button>
        <button class="btn sm" @click="hexDecode">{{ t('tools.decode') }}</button>
        <button v-if="hexOut" class="btn sm" @click="copy(hexOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="hexOut" class="log-box" style="max-height: 120px">{{ hexOut }}</pre>
    </div>

    <!-- URL -->
    <div v-if="pick('url')" class="card">
      <h3>{{ t('tools.url') }}</h3>
      <textarea class="input" rows="3" v-model="urlIn" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="urlEncode">{{ t('tools.encode') }}</button>
        <button class="btn sm" @click="urlDecode">{{ t('tools.decode') }}</button>
        <button v-if="urlOut" class="btn sm" @click="copy(urlOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="urlOut" class="log-box" style="max-height: 120px">{{ urlOut }}</pre>
    </div>

    <!-- JSON 转义 -->
    <div v-if="pick('jsonEscape')" class="card">
      <h3>{{ t('tools.jsonEscape') }}</h3>
      <textarea class="input mono" rows="3" v-model="escIn" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="escString">{{ t('tools.jsonEscString') }}</button>
        <button class="btn sm" @click="unescString">{{ t('tools.jsonUnescString') }}</button>
        <button v-if="escOut" class="btn sm" @click="copy(escOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="escOut" class="log-box" style="max-height: 120px">{{ escOut }}</pre>
    </div>

    <!-- JSON 格式化 -->
    <div v-if="pick('json')" class="card">
      <h3>{{ t('tools.jsonFmt') }}</h3>
      <textarea class="input mono" rows="5" v-model="jsonIn" :placeholder="'{ &quot;hello&quot;: &quot;world&quot; }'" />
      <div class="btn-group" style="margin: 10px 0; flex-wrap: wrap">
        <button class="btn sm primary" @click="jsonFormat">{{ t('tools.jsonPretty') }}</button>
        <button class="btn sm" @click="jsonMinify">{{ t('tools.jsonMinify') }}</button>
        <button class="btn sm" @click="jsonValidate">{{ t('tools.jsonValidate') }}</button>
        <button v-if="jsonOut" class="btn sm" @click="copy(jsonOut)">{{ t('common.copy') }}</button>
      </div>
      <div v-if="jsonOk !== null" style="margin-bottom: 8px">
        <span class="tag" :class="jsonOk ? 'ok' : 'err'">{{ jsonOk ? '✓' : '✕' }} JSON</span>
      </div>
      <pre v-if="jsonOut" class="log-box" style="max-height: 260px">{{ jsonOut }}</pre>
    </div>
  </div>
</template>
