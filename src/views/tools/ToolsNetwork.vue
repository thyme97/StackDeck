<script setup lang="ts">
// 网络：Ping / DNS
import { ref } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import type { DnsResult, PingResult } from '../../types'
import { t } from '../../i18n'

const toasts = useToastStore()
const { copy } = useCopy()

const pingHost = ref('127.0.0.1')
const pingResult = ref<PingResult | null>(null)
const pingBusy = ref(false)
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

const dnsDomain = ref('example.com')
const dnsResult = ref<DnsResult | null>(null)
const dnsBusy = ref(false)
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

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
const pick = (k: string) => !props.sub || props.sub === k
</script>

<template>
  <div class="grid-2" style="align-items: start">
    <div v-if="pick('ping')" class="card">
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

    <div v-if="pick('dns')" class="card">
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
        <button v-if="dnsResult.records.length" class="btn sm" style="margin-top: 6px" @click="copy(dnsResult.records.join('\n'))">
          {{ t('common.copy') }}
        </button>
      </div>
    </div>
  </div>
</template>
