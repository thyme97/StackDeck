<script setup lang="ts">
// 网络：Ping / DNS
import { onMounted, ref } from 'vue'
import { invoke } from '../../api/client'
import { errText } from '../../utils'
import { withTask } from '../../composables/tasks'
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

// 系统代理
onMounted(() => { loadProxy(); loadDns() })
interface ProxyEndpoint { enabled: boolean; host: string; port: number }
interface ProxyStatus { http: ProxyEndpoint; https: ProxyEndpoint; socks: ProxyEndpoint; bypass: string[] }
const proxySt = ref<ProxyStatus | null>(null)
const proxyServices = ref<string[]>([])
const proxyService = ref('')
const proxyHost = ref('127.0.0.1')
const proxyPort = ref(7890)
const proxyBusy = ref(false)
async function loadProxy() {
  try {
    proxySt.value = await invoke<ProxyStatus>('proxy_status')
    if (!proxyServices.value.length) {
      proxyServices.value = await invoke<string[]>('proxy_services')
      if (proxyServices.value.length && !proxyService.value) proxyService.value = proxyServices.value[0]
    }
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function proxyToggle(enable: boolean) {
  if (enable && (!proxyHost.value.trim() || !proxyPort.value)) return toasts.error(t('tools.proxyEmptyHint'))
  proxyBusy.value = true
  try {
    proxySt.value = enable
      ? await invoke<ProxyStatus>('proxy_enable', { service: proxyService.value, host: proxyHost.value, port: proxyPort.value })
      : await invoke<ProxyStatus>('proxy_disable', { service: proxyService.value })
    toasts.success(enable ? t('tools.proxyOnDone') : t('tools.proxyOffDone'))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    proxyBusy.value = false
  }
}

// DNS 通配符
interface DnsmasqStatus { installed: boolean; running: boolean; domains: string[] }
const dnsSt = ref<DnsmasqStatus | null>(null)
const dnsDomains = ref('')
const dnsmasqBusy = ref(false)
const dnsInstalling = ref(false)
async function loadDns() {
  try {
    dnsSt.value = await invoke<DnsmasqStatus>('dnsmasq_status')
    dnsDomains.value = (dnsSt.value.domains || []).map((d) => '.' + d).join('\n')
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function dnsInstall() {
  dnsInstalling.value = true
  try {
    await invoke('dnsmasq_install')
    toasts.success(t('tools.dnsInstall') + ' ✓')
    await loadDns()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    dnsInstalling.value = false
  }
}
async function dnsSave() {
  const domains = dnsDomains.value.split('\n').map((x) => x.trim()).filter(Boolean)
  dnsmasqBusy.value = true
  try {
    await withTask(t('tools.dnsSave'), async () => {
      await invoke('dns_wildcard_save', { domains })
      toasts.success(t('tools.dnsSaved'))
      await loadDns()
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    dnsmasqBusy.value = false
  }
}
async function dnsWire(tld: string) {
  try {
    const r = await invoke<string>('dns_resolver_wire', { tld })
    toasts.success(t('tools.dnsWired', { tld: r }))
  } catch (e) {
    toasts.error(errText(e))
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
    <!-- 系统代理 -->
    <div v-if="pick('proxy')" class="card">
      <h3>{{ t('tools.proxy') }}</h3>
      <div v-if="proxySt" class="mono muted" style="font-size: 11.5px; margin-bottom: 10px">
        {{ t('tools.proxyStatus') }}: HTTP {{ proxySt.http.enabled ? `✓ ${proxySt.http.host}:${proxySt.http.port}` : '—' }} · HTTPS {{ proxySt.https.enabled ? '✓' : '—' }} · SOCKS {{ proxySt.socks.enabled ? '✓' : '—' }}
      </div>
      <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 10px">
        <span class="muted" style="font-size: 12px">{{ t('tools.proxyService') }}</span>
        <select class="input" v-model="proxyService" style="width: 180px">
          <option v-for="sv in proxyServices" :key="sv" :value="sv">{{ sv }}</option>
        </select>
        <input class="input mono" v-model="proxyHost" :placeholder="t('tools.proxyHost')" style="width: 150px" />
        <input class="input mono" type="number" v-model.number="proxyPort" :placeholder="t('tools.proxyPort')" style="width: 100px" />
      </div>
      <div class="btn-group">
        <button class="btn sm primary" :disabled="proxyBusy" @click="proxyToggle(true)">{{ t('tools.proxyOn') }}</button>
        <button class="btn sm danger" :disabled="proxyBusy" @click="proxyToggle(false)">{{ t('tools.proxyOff') }}</button>
      </div>
      <p class="muted" style="font-size: 11.5px; margin-top: 8px">{{ t('tools.proxyHint') }}</p>
    </div>

    <!-- DNS 通配符 -->
    <div v-if="pick('dnsWild')" class="card">
      <h3>{{ t('tools.dnsWildTitle') }}</h3>
      <template v-if="dnsSt && dnsSt.installed">
        <div class="mono muted" style="font-size: 11.5px; margin-bottom: 8px">
          {{ dnsSt.running ? t('tools.dnsRunning') : t('tools.dnsStopped') }} · {{ t('tools.dnsDomains') }}
        </div>
        <textarea class="input mono" rows="4" v-model="dnsDomains" placeholder=".test&#10;.localhost" style="margin-bottom: 8px" />
        <div class="btn-group" style="margin-bottom: 8px; flex-wrap: wrap">
          <button class="btn sm primary" :disabled="dnsBusy" @click="dnsSave">{{ t('tools.dnsSave') }}</button>
          <button
            v-for="tld in (dnsSt.domains || [])"
            :key="tld"
            class="btn sm"
            :disabled="dnsBusy"
            :title="t('tools.dnsWireHint')"
            @click="dnsWire(tld)"
          >
            {{ t('tools.dnsWire') }} .{{ tld }}
          </button>
        </div>
        <p class="muted" style="font-size: 11.5px">{{ t('tools.dnsWireHint') }}</p>
      </template>
      <div v-else class="empty" style="padding: 14px 0">
        {{ t('tools.dnsWildNotInstalled') }}
        <div style="margin-top: 10px">
          <button class="btn sm primary" :disabled="dnsInstalling" @click="dnsInstall">
            <span v-if="dnsInstalling" class="spin"></span>{{ t('tools.dnsInstall') }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>
