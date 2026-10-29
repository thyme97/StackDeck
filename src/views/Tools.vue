<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'
import type { DnsResult, PingResult } from '../types'

const toasts = useToastStore()

// ===== JSON =====
const jsonIn = ref('')
const jsonOut = ref('')
function jsonFmt() {
  try {
    jsonOut.value = JSON.stringify(JSON.parse(jsonIn.value), null, 2)
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  }
}
function jsonMin() {
  try {
    jsonOut.value = JSON.stringify(JSON.parse(jsonIn.value))
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  }
}
function jsonValidate() {
  try {
    JSON.parse(jsonIn.value)
    toasts.success(t('tools.jsonOk'))
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  }
}

// ===== 时间戳 =====
const tsIn = ref<string>(String(Math.floor(Date.now() / 1000)))
const tsOut = ref('')
const tsMs = ref(false)
function tsToDate() {
  const n = Number(tsIn.value)
  if (!Number.isFinite(n)) return toasts.error('Invalid timestamp')
  const ms = tsMs.value ? n : n * 1000
  tsOut.value = new Date(ms).toLocaleString()
}
function dateToTs() {
  const d = new Date(tsIn.value)
  if (Number.isNaN(d.getTime())) return toasts.error('Invalid date')
  tsOut.value = tsMs.value ? String(d.getTime()) : String(Math.floor(d.getTime() / 1000))
}
function tsNow() {
  tsIn.value = tsMs.value
    ? String(Date.now())
    : String(Math.floor(Date.now() / 1000))
}

// ===== UUID =====
const uuids = ref<string[]>([])
function genUuid(n: number) {
  uuids.value = Array.from({ length: n }, () =>
    typeof crypto !== 'undefined' && 'randomUUID' in crypto
      ? crypto.randomUUID()
      : 'xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx'.replace(/[xy]/g, (c) => {
          const r = (Math.random() * 16) | 0
          return (c === 'x' ? r : (r & 0x3) | 0x8).toString(16)
        })
  )
}

// ===== Base64 =====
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
    const bin = atob(b64In.value.trim())
    b64Out.value = new TextDecoder().decode(Uint8Array.from(bin, (c) => c.charCodeAt(0)))
  } catch (e) {
    toasts.error(String(e))
  }
}

// ===== URL =====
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

// ===== 正则 =====
const rePattern = ref('')
const reFlags = ref('g')
const reText = ref('')
const reMatches = ref<string[]>([])
function reTest() {
  reMatches.value = []
  if (!rePattern.value) return
  try {
    const re = new RegExp(rePattern.value, reFlags.value.includes('g') ? reFlags.value : reFlags.value + 'g')
    reMatches.value = reText.value.match(re) ?? []
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  }
}

// ===== 网络工具 =====
const pingHost = ref('127.0.0.1')
const pingResult = ref<PingResult | null>(null)
const pingBusy = ref(false)
const dnsDomain = ref('example.com')
const dnsResult = ref<DnsResult | null>(null)
const dnsBusy = ref(false)

async function runPing() {
  if (!pingHost.value.trim()) return
  pingBusy.value = true
  pingResult.value = null
  try {
    pingResult.value = await invoke<PingResult>('ping_host', { host: pingHost.value })
  } catch (e) {
    toasts.error(String(e))
  } finally {
    pingBusy.value = false
  }
}

async function runDns() {
  if (!dnsDomain.value.trim()) return
  dnsBusy.value = true
  dnsResult.value = null
  try {
    dnsResult.value = await invoke<DnsResult>('dns_lookup', { domain: dnsDomain.value })
  } catch (e) {
    toasts.error(String(e))
  } finally {
    dnsBusy.value = false
  }
}

// ===== 颜色转换 =====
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
  const hex =
    '#' + parts.map((n) => n.toString(16).padStart(2, '0')).join('')
  colorHex.value = hex
  updatePreview(hex)
}

async function copyOut(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    toasts.success(t('tools.copied'))
  } catch {
    await invoke('copy_text', { text })
    toasts.success(t('tools.copied'))
  }
}

onMounted(() => {
  genUuid(1)
  tsToDate()
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.tools') }}</h1>
  </div>

  <div class="grid-2" style="align-items: start">
    <!-- JSON -->
    <div class="card">
      <h3>{{ t('tools.json') }}</h3>
      <textarea class="input" rows="5" v-model="jsonIn" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="jsonFmt">{{ t('tools.jsonFormat') }}</button>
        <button class="btn sm" @click="jsonMin">{{ t('tools.jsonMinify') }}</button>
        <button class="btn sm" @click="jsonValidate">{{ t('tools.jsonValidate') }}</button>
        <button v-if="jsonOut" class="btn sm" @click="copyOut(jsonOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="jsonOut" class="log-box" style="max-height: 200px">{{ jsonOut }}</pre>
    </div>

    <!-- 时间戳 -->
    <div class="card">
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
        <button v-if="tsOut" class="btn sm" @click="copyOut(tsOut)">{{ t('common.copy') }}</button>
      </div>
      <div class="log-box" style="padding: 10px">{{ tsOut || '—' }}</div>
    </div>

    <!-- UUID -->
    <div class="card">
      <h3>{{ t('tools.uuid') }}</h3>
      <div class="btn-group" style="margin-bottom: 10px">
        <button class="btn sm primary" @click="genUuid(1)">{{ t('tools.uuidGen') }}</button>
        <button class="btn sm" @click="genUuid(10)">{{ t('tools.uuidGen10') }}</button>
        <button v-if="uuids.length" class="btn sm" @click="copyOut(uuids.join('\n'))">{{ t('common.copy') }}</button>
      </div>
      <div class="log-box" style="max-height: 160px">
        <div v-for="u in uuids" :key="u" class="mono">{{ u }}</div>
      </div>
    </div>

    <!-- Base64 -->
    <div class="card">
      <h3>{{ t('tools.base64') }}</h3>
      <textarea class="input" rows="3" v-model="b64In" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="b64Encode">{{ t('tools.encode') }}</button>
        <button class="btn sm" @click="b64Decode">{{ t('tools.decode') }}</button>
        <button v-if="b64Out" class="btn sm" @click="copyOut(b64Out)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="b64Out" class="log-box" style="max-height: 120px">{{ b64Out }}</pre>
    </div>

    <!-- URL -->
    <div class="card">
      <h3>{{ t('tools.url') }}</h3>
      <textarea class="input" rows="3" v-model="urlIn" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="urlEncode">{{ t('tools.encode') }}</button>
        <button class="btn sm" @click="urlDecode">{{ t('tools.decode') }}</button>
        <button v-if="urlOut" class="btn sm" @click="copyOut(urlOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="urlOut" class="log-box" style="max-height: 120px">{{ urlOut }}</pre>
    </div>

    <!-- Ping -->
    <div class="card">
      <h3>{{ t('tools.ping') }}</h3>
      <div style="display: flex; gap: 8px">
        <input class="input mono" v-model="pingHost" :placeholder="t('tools.pingHost')" style="flex: 1" @keyup.enter="runPing" />
        <button class="btn sm primary" :disabled="pingBusy" @click="runPing">
          <span v-if="pingBusy" class="spin"></span>
          {{ t('tools.pingRun') }}
        </button>
      </div>
      <div v-if="pingResult" style="margin-top: 10px">
        <span class="tag" :class="pingResult.ok ? 'ok' : 'err'">{{ pingResult.summary }}</span>
        <pre v-if="pingResult.output" class="log-box" style="max-height: 120px; margin-top: 8px">{{ pingResult.output }}</pre>
      </div>
    </div>

    <!-- DNS -->
    <div class="card">
      <h3>{{ t('tools.dns') }}</h3>
      <div style="display: flex; gap: 8px">
        <input class="input mono" v-model="dnsDomain" :placeholder="t('tools.domain')" style="flex: 1" @keyup.enter="runDns" />
        <button class="btn sm primary" :disabled="dnsBusy" @click="runDns">
          <span v-if="dnsBusy" class="spin"></span>
          {{ t('tools.dnsRun') }}
        </button>
      </div>
      <div v-if="dnsResult" style="margin-top: 10px">
        <div v-if="!dnsResult.records.length" class="muted" style="font-size: 12px">{{ dnsResult.error ?? t('tools.dnsEmpty') }}</div>
        <div v-for="(r, i) in dnsResult.records" :key="i" class="mono" style="font-size: 12px; padding: 2px 0">🔎 {{ r }}</div>
        <button v-if="dnsResult.records.length" class="btn sm" style="margin-top: 6px" @click="copyOut(dnsResult.records.join('\n'))">
          {{ t('common.copy') }}
        </button>
      </div>
    </div>

    <!-- 颜色转换 -->
    <div class="card">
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
        <button class="btn sm" @click="copyOut(colorHex)">{{ t('common.copy') }}</button>
      </div>
    </div>

    <!-- 正则 -->
    <div class="card">
      <h3>{{ t('tools.regex') }}</h3>
      <div style="display: flex; gap: 8px">
        <input class="input mono" v-model="rePattern" :placeholder="t('tools.regexPattern')" style="flex: 1" />
        <input class="input mono" v-model="reFlags" style="width: 60px" placeholder="g" />
      </div>
      <textarea class="input" rows="3" v-model="reText" :placeholder="t('tools.regexText')" style="margin-top: 8px" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="reTest">{{ t('tools.regexRun') }}</button>
        <button v-if="reMatches.length" class="btn sm" @click="copyOut(reMatches.join('\n'))">{{ t('common.copy') }}</button>
        <span v-if="reMatches.length" class="tag ok">{{ t('tools.regexMatches', { n: reMatches.length }) }}</span>
      </div>
      <pre v-if="reMatches.length" class="log-box" style="max-height: 140px">{{ reMatches.join('\n') }}</pre>
    </div>
  </div>
</template>
