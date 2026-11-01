<script setup lang="ts">
// 网络：Ping / DNS
import { onMounted, ref, computed } from 'vue'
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

// ---- URL 解析器：拆解 + query 表格 + 参数转 JSON + 重建 ----
const urlIn = ref('https://example.com:8443/api/users?id=42&role=admin&tag=a&tag=b#top')
interface UrlPart { key: string; value: string }
const urlParts = ref<UrlPart[]>([])
const urlQuery = ref<[string, string][]>([])
const urlErr = ref('')

function parseUrl() {
  urlErr.value = ''
  const raw = urlIn.value.trim()
  if (!raw) { urlParts.value = []; urlQuery.value = []; return }
  try {
    const u = new URL(raw)
    urlParts.value = [
      { key: t('tools.urlProtocol'), value: u.protocol.replace(/:$/, '') },
      { key: t('tools.urlHost'), value: u.hostname },
      { key: t('tools.urlPort'), value: u.port || (u.protocol === 'https:' ? '443' : u.protocol === 'http:' ? '80' : '—') },
      { key: t('tools.urlPath'), value: u.pathname },
      { key: t('tools.urlHash'), value: u.hash.replace(/^#/, '') || '—' }
    ]
    urlQuery.value = [...u.searchParams.entries()]
  } catch (e) {
    urlErr.value = String(e)
    urlParts.value = []
    urlQuery.value = []
  }
}
const urlJson = computed(() =>
  JSON.stringify(Object.fromEntries(urlQuery.value.map(([k, v]) => {
    // 同名多值 → 数组
    const dup = urlQuery.value.filter(([x]) => x === k)
    return [k, dup.length > 1 ? urlQuery.value.filter(([x]) => x === k).map(([, y]) => y) : v]
  })), null, 2)
)
const urlRebuilt = computed(() => {
  if (!urlParts.value.length) return ''
  const q = urlQuery.value
    .map(([k, v]) => `${encodeURIComponent(k)}=${encodeURIComponent(v)}`)
    .join('&')
  const p = urlParts.value
  const port = p.find((x) => x.key === t('tools.urlPort'))?.value ?? ''
  const hasPort = port && port !== '—' && !((p[0].value === 'https' && port === '443') || (p[0].value === 'http' && port === '80'))
  return `${p[0].value}://${p[1].value}${hasPort ? ':' + port : ''}${p[3].value}${q ? '?' + q : ''}${p[4].value && p[4].value !== '—' ? '#' + p[4].value : ''}`
})

// ---- IP/CIDR 计算器：IPv4 + 前缀 → 网段信息 ----
const ipIn = ref('192.168.1.130/26')
interface IpInfo { k: string; v: string }
const ipRows = ref<IpInfo[]>([])
const ipErr = ref('')
function ipToInt(ip: string): number | null {
  const parts = ip.trim().split('.')
  if (parts.length !== 4) return null
  let n = 0
  for (const p of parts) {
    const v = Number(p)
    if (!/^\d+$/.test(p) || v > 255) return null
    n = n * 256 + v
  }
  return n >>> 0
}
const intToIp = (n: number) => [24, 16, 8, 0].map((s) => (n >>> s) & 255).join('.')
function calcIp() {
  ipErr.value = ''
  ipRows.value = []
  const raw = ipIn.value.trim()
  if (!raw) return
  const [ipPart, prefixPart] = raw.split('/')
  const prefix = prefixPart === undefined ? 24 : Number(prefixPart)
  const ip = ipToInt(ipPart ?? '')
  if (ip === null || !/^^\d+$/.test(String(prefix)) || prefix < 0 || prefix > 32) {
    ipErr.value = t('tools.ipErr')
    return
  }
  const mask = prefix === 0 ? 0 : (0xffffffff << (32 - prefix)) >>> 0
  const network = (ip & mask) >>> 0
  const broadcast = (network | (~mask >>> 0)) >>> 0
  const usable = prefix >= 31 ? broadcast - network + 1 : Math.max(0, broadcast - network - 1)
  const first = prefix >= 31 ? network : network + 1
  const last = prefix >= 31 ? broadcast : broadcast - 1
  ipRows.value = [
    { k: t('tools.ipAddr'), v: `${intToIp(ip)}/${prefix}` },
    { k: t('tools.ipMask'), v: intToIp(mask) },
    { k: t('tools.ipNetwork'), v: `${intToIp(network)}/${prefix}` },
    { k: t('tools.ipBroadcast'), v: intToIp(broadcast) },
    { k: t('tools.ipRange'), v: prefix >= 31 ? intToIp(network) : `${intToIp(first)} ~ ${intToIp(last)}` },
    { k: t('tools.ipHosts'), v: usable.toLocaleString() }
  ]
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

    <!-- URL 解析器 -->
    <div v-if="pick('urlParse')" class="card">
      <h3>{{ t('tools.urlParse') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
        <input class="input mono" v-model="urlIn" style="flex: 1; min-width: 240px" @keyup.enter="parseUrl" />
        <button class="btn sm primary" @click="parseUrl">{{ t('tools.urlGo') }}</button>
      </div>
      <div v-if="urlErr" style="color: var(--err); font-size: 12px; margin-bottom: 8px">{{ urlErr }}</div>
      <template v-if="urlParts.length">
        <div class="kv" v-for="p in urlParts" :key="p.key" style="display: flex; gap: 10px; padding: 4px 0; font-size: 12.5px">
          <span class="muted" style="width: 64px; flex: none">{{ p.key }}</span>
          <span class="mono" style="word-break: break-all">{{ p.value }}</span>
        </div>
        <div v-if="urlQuery.length" style="margin-top: 10px">
          <div class="muted" style="font-size: 11.5px; margin-bottom: 4px">Query ({{ urlQuery.length }})</div>
          <div style="overflow-x: auto; border: 1px solid var(--border-soft); border-radius: 10px">
            <table class="table">
              <thead><tr><th>key</th><th>value</th></tr></thead>
              <tbody>
                <tr v-for="[k, v] in urlQuery" :key="k + v">
                  <td class="mono" style="font-size: 11.5px">{{ k }}</td>
                  <td class="mono" style="font-size: 11.5px; word-break: break-all">{{ v }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>
        <div style="margin-top: 10px">
          <div class="muted" style="font-size: 11.5px; margin-bottom: 4px">JSON</div>
          <pre class="log-box mono" style="padding: 10px; max-height: 180px; margin: 0">{{ urlJson }}</pre>
        </div>
        <div style="margin-top: 10px; display: flex; gap: 8px; align-items: center">
          <span class="muted" style="font-size: 11.5px; flex: none">{{ t('tools.urlRebuild') }}</span>
          <span class="mono" style="flex: 1; min-width: 0; font-size: 11.5px; word-break: break-all">{{ urlRebuilt }}</span>
        </div>
      </template>
    </div>

    <!-- IP/CIDR 计算器 -->
    <div v-if="pick('ipCalc')" class="card">
      <h3>{{ t('tools.ipCalc') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
        <input class="input mono" v-model="ipIn" style="flex: 1; min-width: 220px" placeholder="192.168.1.130/26" @keyup.enter="calcIp" />
        <button class="btn sm primary" @click="calcIp">{{ t('tools.ipGo') }}</button>
      </div>
      <div v-if="ipErr" style="color: var(--err); font-size: 12px; margin-bottom: 8px">{{ ipErr }}</div>
      <div class="kv" v-for="r in ipRows" :key="r.k" style="display: flex; gap: 10px; padding: 4px 0; font-size: 12.5px">
        <span class="muted" style="width: 80px; flex: none">{{ r.k }}</span>
        <span class="mono" style="word-break: break-all">{{ r.v }}</span>
      </div>
    </div>
  </div>
</template>
