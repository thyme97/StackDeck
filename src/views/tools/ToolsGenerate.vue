<script setup lang="ts">
// 生成器：UUID / 雪花 ID / 假数据 / 二维码
import { ref, computed, watch } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import { errText } from '../../utils'
import { pickFile } from '../../api/dialog'
import { t } from '../../i18n'
import QRCode from 'qrcode'

const toasts = useToastStore()
const { copy } = useCopy()

// UUID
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
genUuid(1)

// 雪花 ID
const swWorker = ref(1)
const swDc = ref(1)
const swIds = ref<number[]>([])
const swParseInput = ref('')
const swParsed = ref<Record<string, unknown> | null>(null)
async function genSnowflake() {
  try {
    swIds.value = await invoke<number[]>('snowflake_gen', {
      count: 10,
      workerId: swWorker.value,
      datacenterId: swDc.value
    })
    swParseInput.value = String(swIds.value[0] ?? '')
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function parseSnowflake() {
  const v = Number(swParseInput.value)
  if (!Number.isFinite(v) || v <= 0) return toasts.error('Invalid id')
  try {
    swParsed.value = await invoke<Record<string, unknown>>('snowflake_parse', { id: v })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 假数据
const fakeKind = ref('idcard')
const fakeCount = ref(10)
const fakeList = ref<string[]>([])
async function genFake() {
  try {
    fakeList.value = await invoke<string[]>('fake_data', {
      kind: fakeKind.value,
      count: fakeCount.value
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}
const fakeKinds = [
  ['idcard', 'tools.fakeIdcard'],
  ['phone', 'tools.fakePhone'],
  ['name', 'tools.fakeName'],
  ['email', 'tools.fakeEmail'],
  ['bankcard', 'tools.fakeBankcard'],
  ['ipv4', 'tools.fakeIpv4'],
  ['mac', 'tools.fakeMac']
] as const

// 二维码
const qrContent = ref('https://example.com')
const qrDataUrl = ref('')
const qrBusy = ref(false)
// 二维码识别：选择/拖入图片 → 文本
const qrImagePath = ref('')
const qrDecoded = ref<string[]>([])
const qrDecoding = ref(false)
async function decodeQrImage() {
  if (!qrImagePath.value) return
  qrDecoding.value = true
  try {
    qrDecoded.value = await invoke<string[]>('qr_decode_file', { path: qrImagePath.value })
  } catch (e) {
    toasts.error(errText(e))
    qrDecoded.value = []
  } finally {
    qrDecoding.value = false
  }
}
async function pickQrImage() {
  const p2 = await pickFile()
  if (p2) {
    qrImagePath.value = p2
    await decodeQrImage()
  }
}
function onQrImageDrop(e: DragEvent) {
  const f = e.dataTransfer?.files?.[0]
  if (!f) return
  e.preventDefault()
  const path = (f as unknown as { path?: string }).path
  if (path) {
    qrImagePath.value = path
    void decodeQrImage()
  }
}

async function genQr() {
  if (!qrContent.value.trim()) return
  qrBusy.value = true
  try {
    qrDataUrl.value = await QRCode.toDataURL(qrContent.value, {
      width: 320,
      margin: 2,
      errorCorrectionLevel: 'M',
      color: { dark: '#000000', light: '#ffffff' }
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    qrBusy.value = false
  }
}
async function saveQr() {
  if (!qrDataUrl.value) return
  try {
    const path = await invoke<string>('save_png_base64', {
      dataUrl: qrDataUrl.value,
      defaultName: 'qrcode.png'
    })
    toasts.success('✓ ' + path)
  } catch (e) {
    const msg = errText(e)
    if (msg !== '已取消') toasts.error(msg)
  }
}
genQr()

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
// F7/F8/F9：注册表并为功能组，组内子导航（同加密面板模式）
const SECTIONS = [{ k: 'ids', label: () => t('tools.idsGen'), tabs: [{ k: 'uuid', i: 'tools.uuid' }, { k: 'snowflake', i: 'tools.snowflake' }] }, { k: 'fake', label: () => t('tools.fake') }, { k: 'qrcode', label: () => t('tools.qrcode') }]
const KEY_TO_SECTION: Record<string, string> = { uuid: 'ids', snowflake: 'ids', fake: 'fake', qrcode: 'qrcode', ids: 'ids' }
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
    <!-- UUID -->
    <div v-if="pick('uuid')" class="card">
      <h3>{{ t('tools.uuid') }}</h3>
      <div class="btn-group" style="margin-bottom: 10px">
        <button class="btn sm primary" @click="genUuid(1)">{{ t('tools.uuidGen') }}</button>
        <button class="btn sm" @click="genUuid(10)">{{ t('tools.uuidGen10') }}</button>
        <button v-if="uuids.length" class="btn sm" @click="copy(uuids.join('\n'))">{{ t('common.copy') }}</button>
      </div>
      <div class="log-box" style="max-height: 160px">
        <div v-for="u in uuids" :key="u" class="mono">{{ u }}</div>
      </div>
    </div>

    <!-- 雪花 ID -->
    <div v-if="pick('snowflake')" class="card">
      <h3>{{ t('tools.snowflake') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
        <span class="muted" style="font-size: 12px">worker</span>
        <input class="input mono" type="number" v-model.number="swWorker" style="width: 64px" />
        <span class="muted" style="font-size: 12px">dc</span>
        <input class="input mono" type="number" v-model.number="swDc" style="width: 64px" />
        <button class="btn sm primary" @click="genSnowflake">{{ t('tools.snowflakeGen') }}</button>
      </div>
      <div class="log-box" style="max-height: 100px">
        <div v-for="id in swIds" :key="id" class="mono">{{ id }}</div>
      </div>
      <div style="display: flex; gap: 8px; margin-top: 10px">
        <input class="input mono" v-model="swParseInput" placeholder="id" style="flex: 1" @keyup.enter="parseSnowflake" />
        <button class="btn sm" @click="parseSnowflake">{{ t('tools.snowflakeParse') }}</button>
      </div>
      <pre v-if="swParsed" class="log-box" style="max-height: 120px; margin-top: 8px">{{ JSON.stringify(swParsed, null, 2) }}</pre>
    </div>

    <!-- 假数据 -->
    <div v-if="pick('fake')" class="card">
      <h3>{{ t('tools.fake') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
        <select class="input" v-model="fakeKind" style="flex: 1">
          <option v-for="[k, label] in fakeKinds" :key="k" :value="k">{{ t(label) }}</option>
        </select>
        <span class="muted" style="font-size: 12px">{{ t('tools.fakeCount') }}</span>
        <input class="input mono" type="number" v-model.number="fakeCount" style="width: 76px" />
        <button class="btn sm primary" @click="genFake">{{ t('tools.generate') }}</button>
      </div>
      <div v-if="fakeList.length" class="log-box mono" style="max-height: 180px">
        <div v-for="(f, i) in fakeList" :key="i">{{ f }}</div>
      </div>
      <div class="btn-group" style="margin-top: 8px">
        <button v-if="fakeList.length" class="btn sm" @click="copy(fakeList.join('\n'))">{{ t('common.copy') }}</button>
      </div>
    </div>

    <!-- 二维码 -->
    <div v-if="pick('qrcode')" class="card">
      <h3>{{ t('tools.qrcode') }}</h3>
      <textarea class="input mono" rows="2" v-model="qrContent" :placeholder="t('tools.qrContent')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" :disabled="qrBusy" @click="genQr">
          <span v-if="qrBusy" class="spin"></span>
          {{ t('tools.generate') }}
        </button>
        <button v-if="qrDataUrl" class="btn sm" @click="saveQr">{{ t('tools.savePng') }}</button>
      </div>
      <div v-if="qrDataUrl" style="display: flex; justify-content: center; padding: 8px 0">
        <img :src="qrDataUrl" alt="QR" style="width: 180px; height: 180px; border-radius: 10px; background: #fff" />
      </div>

      <!-- 识别：选择/拖入图片 -->
      <div class="dropzone" style="margin-top: 12px; padding: 12px; border-radius: 10px" @dragover.prevent @drop="onQrImageDrop">
        <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
          <button class="btn sm" :disabled="qrDecoding" @click="pickQrImage">
            {{ t('tools.qrPickImage') }}
          </button>
          <span class="mono muted" style="font-size: 11.5px; word-break: break-all">{{ qrImagePath || t('tools.qrDropHint') }}</span>
        </div>
        <div v-if="qrDecoded.length" style="margin-top: 8px">
          <div v-for="(txt, i) in qrDecoded" :key="i" class="log-box mono" style="padding: 8px 10px; margin-bottom: 6px; word-break: break-all; display: flex; align-items: center; gap: 8px">
            <span style="flex: 1">{{ txt }}</span>
            <button class="btn sm" @click="copy(txt)">{{ t('common.copy') }}</button>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
