<script setup lang="ts">
// 静态目录分享：零依赖 Rust HTTP server，局域网 URL 一键启停（只读）
import { onMounted, ref } from 'vue'
import { invoke } from '../../api/client'
import { pickDirectory } from '../../api/dialog'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import { useSettingsStore } from '../../stores/settings'
import { errText } from '../../utils'
import { t } from '../../i18n'
import QRCode from 'qrcode'

const toasts = useToastStore()
const { copy } = useCopy()
const settings = useSettingsStore()

const dir = ref('')
const port = ref(8765)
const running = ref(false)
const runningPort = ref(0)
const urls = ref<string[]>([])
const busy = ref(false)
const qrDataUrl = ref('')
async function showQr(u: string) {
  try {
    qrDataUrl.value = await QRCode.toDataURL(u, { width: 220, margin: 1 })
  } catch {
    qrDataUrl.value = ''
  }
}

async function refresh() {
  // 无运行中分享时回填上次目录
  if (!dir.value && settings.settings.shareDir) dir.value = settings.settings.shareDir
  try {
    const st = await invoke<{ running: boolean; port?: number; dir?: string }>('http_share_status')
    running.value = st.running
    runningPort.value = st.port ?? 0
    if (st.running) {
      dir.value = st.dir ?? ''
      urls.value = await lanUrls(st.port ?? 0)
    }
  } catch {
    /* mock 模式静默 */
  }
}

async function lanUrls(port: number): Promise<string[]> {
  try {
    return await invoke<string[]>('lan_urls', { port })
  } catch {
    return [`http://127.0.0.1:${port}/`]
  }
}

async function chooseDir() {
  const d = await pickDirectory()
  if (d) dir.value = d
}

async function start() {
  busy.value = true
  try {
    const base = await invoke<string>('http_share_start', { dir: dir.value, port: port.value })
    settings.save({ shareDir: dir.value })
    toasts.success(t('tools.shareStarted') + ' ' + base)
    await refresh()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

async function stop() {
  busy.value = true
  try {
    await invoke('http_share_stop')
    running.value = false
    urls.value = []
    toasts.success(t('tools.shareStopped'))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

onMounted(refresh)
</script>

<template>
  <div class="card" style="grid-column: 1 / -1">
    <h3>{{ t('tools.share') }}</h3>
    <p class="muted" style="font-size: 12px; margin-bottom: 10px">{{ t('tools.shareHint') }}</p>
    <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 12px">
      <button class="btn sm primary" @click="chooseDir">{{ t('tools.sharePickDir') }}</button>
      <span class="mono muted" style="font-size: 12px; word-break: break-all; flex: 1; min-width: 200px">
        {{ dir || '—' }}
      </span>
      <input v-model.number="port" type="number" min="1024" max="65535" class="input mono" style="width: 100px" />
      <button v-if="!running" class="btn sm primary" :disabled="busy || !dir" @click="start">
        <span v-if="busy" class="spin"></span>
        {{ t('tools.shareStart') }}
      </button>
      <button v-else class="btn sm danger" :disabled="busy" @click="stop">
        <span v-if="busy" class="spin"></span>
        {{ t('tools.shareStop') }}
      </button>
    </div>

    <template v-if="running">
      <div class="tag ok" style="margin-bottom: 8px">
        🟢 {{ t('tools.shareRunning') }} :{{ runningPort }}
      </div>
      <div v-if="qrDataUrl" style="text-align: center; margin-bottom: 10px">
        <img :src="qrDataUrl" alt="QR" style="width: 200px; height: 200px; border-radius: 10px; border: 1px solid var(--border-soft); background: #fff; padding: 6px" />
      </div>
      <div v-for="u in urls" :key="u" class="path-row" style="padding: 8px 12px">
        <span class="mono" style="font-size: 12px; flex: 1; word-break: break-all">{{ u }}</span>
        <button class="btn sm" @click="copy(u)">{{ t('common.copy') }}</button>
        <button class="btn sm" @click="showQr(u)">{{ t('tools.shareQr') }}</button>
        <button class="btn sm" @click="invoke('open_url', { url: u }).catch((e) => toasts.error(String(e)))">
          {{ t('common.open') }}
        </button>
      </div>
    </template>
  </div>
</template>
