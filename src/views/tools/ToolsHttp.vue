<script setup lang="ts">
// HTTP 请求测试器（DevToys / Postman-lite）：curl 子进程零依赖。
// 头注入由后端校验拒绝（CR/LF）；body 走 stdin 不进命令行。
import { ref } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'
import { loadHttpHistory, pushHttpHistory, type HttpHistoryItem } from '../../composables/httpHistory'

const toasts = useToastStore()

interface HttpResult {
  status: number
  latencyMs: number
  headers: [string, string][]
  body: string
  truncated: boolean
}

const METHODS = ['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'] as const

const method = ref<'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE' | 'HEAD' | 'OPTIONS'>('GET')
const url = ref('http://127.0.0.1:8080/')
const headersText = ref('Content-Type: application/json')
const bodyText = ref('')
const timeout = ref(10)
const result = ref<HttpResult | null>(null)
const busy = ref(false)
const history = ref<HttpHistoryItem[]>(loadHttpHistory())

const hasBody = () => ['POST', 'PUT', 'PATCH', 'DELETE'].includes(method.value)

function parseHeaders(): [string, string][] {
  return headersText.value
    .split('\n')
    .map((l) => l.trim())
    .filter(Boolean)
    .map((l) => {
      const idx = l.indexOf(':')
      return idx > 0 ? ([l.slice(0, idx).trim(), l.slice(idx + 1).trim()] as [string, string]) : null
    })
    .filter((x): x is [string, string] => x !== null)
}

async function send() {
  busy.value = true
  result.value = null
  try {
    result.value = await invoke<HttpResult>('http_request', {
      method: method.value,
      url: url.value.trim(),
      headers: parseHeaders(),
      body: hasBody() && bodyText.value ? bodyText.value : null,
      timeoutSecs: timeout.value
    })
    pushHttpHistory(method.value, url.value.trim(), result.value?.status ?? 0)
    history.value = loadHttpHistory()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

function statusClass(s: number): string {
  if (s >= 200 && s < 300) return 'ok'
  if (s >= 300 && s < 400) return 'warn'
  return 'err'
}
</script>

<template>
  <div class="card" style="grid-column: 1 / -1">
    <h3>{{ t('tools.http') }}</h3>
    <!-- 请求历史（F16） -->
    <div v-if="history.length" style="margin-bottom: 10px; display: flex; gap: 6px; flex-wrap: wrap">
      <button
        v-for="(h, i) in history.slice(0, 8)"
        :key="i"
        class="btn sm mono"
        style="font-size: 10px"
        :title="h.method + ' ' + h.url"
        @click="method = h.method as typeof method; url = h.url"
      >
        <span class="tag" :class="statusClass(h.status)" style="font-size: 9px; padding: 0 4px">{{ h.status }}</span>
        {{ h.url.length > 40 ? h.url.slice(0, 40) + '…' : h.url }}
      </button>
    </div>

    <!-- 请求行 -->
    <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 10px">
      <select v-model="method" class="input mono" style="width: 110px">
        <option v-for="m in METHODS" :key="m" :value="m">{{ m }}</option>
      </select>
      <input v-model="url" class="input mono" style="flex: 1; min-width: 260px" placeholder="https://…" @keyup.enter="send" />
      <input v-model.number="timeout" type="number" min="1" max="60" class="input mono" style="width: 70px" title="timeout" />
      <button class="btn sm primary" :disabled="busy || !url.trim()" @click="send">
        <span v-if="busy" class="spin"></span>
        {{ t('tools.httpSend') }}
      </button>
    </div>

    <div class="grid-2" style="align-items: start">
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.httpHeaders') }}（Name: Value / 每行一条）</div>
        <textarea v-model="headersText" class="input mono" rows="5" style="font-size: 12px" />
        <template v-if="hasBody()">
          <div class="muted" style="font-size: 11px; margin: 8px 0 4px">{{ t('tools.httpBody') }}</div>
          <textarea v-model="bodyText" class="input mono" rows="5" style="font-size: 12px" placeholder='{"key": "value"}' />
        </template>
      </div>

      <div v-if="result">
        <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 8px">
          <span class="tag" :class="statusClass(result.status)" style="font-size: 13px; font-weight: 700">
            {{ result.status }}
          </span>
          <span class="muted mono" style="font-size: 11.5px">{{ result.latencyMs }} ms</span>
          <span v-if="result.truncated" class="tag warn" style="font-size: 10.5px">{{ t('tools.httpTruncated') }}</span>
        </div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.httpRespHeaders') }}</div>
        <div class="log-box mono" style="max-height: 110px; font-size: 11px">
          <div v-for="(h, i) in result.headers" :key="i" style="word-break: break-all">
            <b>{{ h[0] }}</b>: {{ h[1] }}
          </div>
        </div>
        <div class="muted" style="font-size: 11px; margin: 8px 0 4px">{{ t('tools.httpRespBody') }}</div>
        <pre class="log-box mono" style="max-height: 240px; white-space: pre-wrap; word-break: break-all; user-select: text">{{ result.body }}</pre>
      </div>
      <div v-else-if="!busy" class="muted" style="font-size: 12px; align-self: center; text-align: center">
        {{ t('tools.httpHint') }}
      </div>
    </div>
  </div>
</template>
