<script setup lang="ts">
// 文件：哈希 / Base64（原生文件选择器）
import { ref, computed, watch } from 'vue'
import { invoke } from '../../api/client'
import { pickFile } from '../../api/dialog'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import { confirmDialog } from '../../composables/confirm'
import { errText } from '../../utils'
import { t } from '../../i18n'
import { mdToHtml } from '../../utils/markdown'

const toasts = useToastStore()
const { copy } = useCopy()

const filePath = ref('')
const hashAlgo = ref('sha256')
const hashResult = ref<{ path: string; algo: string; hash: string; size: number } | null>(null)
const b64Result = ref<{ path: string; size: number; base64: string } | null>(null)
const dataUri = ref(false)
const busy = ref(false)

// 批量校验（KitBox 文件批量校验）
const batchPaths = ref('')
const batchAlgo = ref('sha256')
const batchBusy = ref(false)
interface BatchEntry { path: string; hash: string; ok: boolean }
const batchResult = ref<BatchEntry[]>([])
const manifestText = ref('')

async function runBatch() {
  const paths = batchPaths.value.split('\n').map(s => s.trim()).filter(Boolean)
  if (!paths.length) return
  batchBusy.value = true
  try {
    batchResult.value = await invoke<BatchEntry[]>('files_hash_batch', { paths, algo: batchAlgo.value })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    batchBusy.value = false
  }
}

async function exportManifest() {
  const ok = batchResult.value.filter(e => e.ok)
  if (!ok.length) return
  const manifest = ok.map(e => `${e.hash}  ${e.path}`).join('\n')
  try {
    await navigator.clipboard.writeText(manifest)
    toasts.success(t('common.copied'))
  } catch {
    await invoke('copy_text', { text: manifest })
    toasts.success(t('common.copied'))
  }
}

async function verifyAgainst(expected: string) {
  const pairs = expected.split('\n').map(l => l.trim()).filter(Boolean).map(l => {
    const parts = l.split(/\s{2,}/)
    return { hash: parts[0], path: parts.slice(1).join(' ')
    }
  })
  batchBusy.value = true
  try {
    batchResult.value = await invoke<BatchEntry[]>('files_hash_batch', {
      paths: pairs.map(p => p.path), algo: batchAlgo.value
    }).then(list => list.map(e => {
      const match = pairs.find(p => p.path === e.path)
      return { ...e, ok: match ? match.hash === e.hash : false }
    }))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    batchBusy.value = false
  }
}

// 拖入文件：取 Tauri webview 注入的 File.path
function onFileDrop(e: DragEvent) {
  const f = e.dataTransfer?.files?.[0]
  if (!f) return
  e.preventDefault()
  const path = (f as unknown as { path?: string }).path
  if (path) {
    filePath.value = path
    hashResult.value = null
    b64Result.value = null
    toasts.success(t('tools.dropped') + ': ' + f.name)
  }
}

async function chooseFile() {
  const p = await pickFile()
  if (!p) return
  filePath.value = p
  hashResult.value = null
  b64Result.value = null
}

async function doHash() {
  if (!filePath.value) return
  busy.value = true
  try {
    hashResult.value = await invoke('file_hash', { path: filePath.value, algo: hashAlgo.value })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

async function doBase64() {
  if (!filePath.value) return
  busy.value = true
  try {
    b64Result.value = await invoke('file_base64', { path: filePath.value, dataUri: dataUri.value })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

function fmtSize(n: number): string {
  return n >= 1024 * 1024 ? (n / 1024 / 1024).toFixed(1) + ' MB' : Math.round(n / 1024) + ' KB'
}

// ---- 文本统计：字数/行数/字节/最长行/词频 ----
const statsIn = ref('')
const statsLines = computed(() => (statsIn.value ? statsIn.value.split('\n') : []))
const statsWords = computed(() => {
  const freq = new Map<string, number>()
  for (const w of statsIn.value.toLowerCase().match(/[a-z\u4e00-\u9fa5][a-z0-9\u4e00-\u9fa5_-]*/g) ?? []) {
    if (w.length < 2) continue
    freq.set(w, (freq.get(w) ?? 0) + 1)
  }
  return [...freq.entries()].sort((a, b) => b[1] - a[1]).slice(0, 5)
})
function applyLineOp(mode: 'asc' | 'desc' | 'uniq') {
  const lines = statsIn.value.split('\n')
  let out: string[]
  if (mode === 'uniq') out = [...new Set(lines)]
  else if (mode === 'desc') out = [...lines].sort((a, b) => b.localeCompare(a))
  else out = [...lines].sort((a, b) => a.localeCompare(b))
  statsIn.value = out.join('\n')
}
const statsRows = computed(() => {
  if (!statsIn.value) return []
  const bytes = new TextEncoder().encode(statsIn.value).length
  const longest = statsLines.value.reduce((m, l) => Math.max(m, l.length), 0)
  return [
    { k: t('tools.stChars'), v: String(statsIn.value.length) },
    { k: t('tools.stWords'), v: String((statsIn.value.match(/\S+/g) ?? []).length) },
    { k: t('tools.stLines'), v: String(statsLines.value.length) },
    { k: t('tools.stNonEmpty'), v: String(statsLines.value.filter((l) => l.trim()).length) },
    { k: t('tools.stLongest'), v: String(longest) },
    { k: t('tools.stBytes'), v: String(bytes) }
  ]
})

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
// F11：注册表并为功能组，组内子导航（同加密面板模式）
const SECTIONS = [{ k: 'regex', label: () => t('tools.regex') }, { k: 'diskScan', label: () => t('disk.title') }, { k: 'markdown', label: () => t('tools.markdown') }, { k: 'htmlPrev', label: () => t('tools.htmlPrev') }, { k: 'fileConv', label: () => t('tools.fileConv'), tabs: [{ k: 'fileHash', i: 'tools.fileHash' }, { k: 'fileB64', i: 'tools.fileB64' }, { k: 'textStats', i: 'tools.textStats' }] }, { k: 'batchCheck', label: () => t('tools.batchCheck') }, { k: 'sqlite', label: () => t('tools.sqlite') }, { k: 'diff', label: () => t('tools.diff') }, { k: 'share', label: () => t('tools.share') }]
const KEY_TO_SECTION: Record<string, string> = { fileHash: 'fileConv', fileB64: 'fileConv', fileConv: 'fileConv', textStats: 'fileConv', regex: 'regex', diskScan: 'diskScan', markdown: 'markdown', htmlPrev: 'htmlPrev', batchCheck: 'batchCheck', sqlite: 'sqlite', diff: 'diff', share: 'share' }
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
// Markdown 预览（F7）
const mdIn = ref('# 标题\n\n- 列表项 **加粗**\n- 行内 `code`\n\n[链接](https://example.com)\n\n```\ncode block\n```')
const mdOut = computed(() => mdToHtml(mdIn.value))

// HTML 实时预览（M66，sandbox 禁脚本）
const HTML_SAMPLE = `<!doctype html>
<html><head><meta charset="utf-8"><style>
  body { font-family: -apple-system, sans-serif; padding: 20px; color: #222 }
  .card { background: #f5f7fb; border-radius: 10px; padding: 16px }
</style></head>
<body>
  <h1>邮件模板示例</h1>
  <div class="card">
    <p>你好，StackDeck 用户 👋</p>
    <p>这是一段 <b>HTML 片段</b>预览，右侧实时渲染。</p>
  </div>
</body></html>`;
const htmlIn = ref<string>(HTML_SAMPLE)

// 磁盘缓存/大文件扫描（F11）
interface DiskDir {
  path: string
  class: string
  size: number
  truncated: boolean
}
interface BigFile {
  path: string
  size: number
  class: string
}
const diskOv = ref<{ dirs: DiskDir[]; topFiles: BigFile[] } | null>(null)
const diskLoading = ref(false)

async function diskLoad() {
  diskLoading.value = true
  try {
    diskOv.value = await invoke<{ dirs: DiskDir[]; topFiles: BigFile[] }>('disk_overview')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    diskLoading.value = false
  }
}

function humanSize(n: number): string {
  if (n >= 1073741824) return (n / 1073741824).toFixed(2) + ' GB'
  if (n >= 1048576) return (n / 1048576).toFixed(1) + ' MB'
  if (n >= 1024) return (n / 1024).toFixed(1) + ' KB'
  return n + ' B'
}

const trashSel = ref<Set<string>>(new Set())
const trashBusy = ref(false)

function toggleSel(p: string) {
  const s = new Set(trashSel.value)
  if (s.has(p)) s.delete(p)
  else s.add(p)
  trashSel.value = s
}

async function trashRun() {
  const items = [...trashSel.value]
  if (!items.length) return
  if (!(await confirmDialog(t('disk.trashConfirm', { n: items.length })))) return
  trashBusy.value = true
  try {
    const [freed, failed] = await invoke<[number, string[]]>('disk_trash', { paths: items })
    if (freed > 0) toasts.success(t('disk.trashed', { size: humanSize(freed), n: items.length - failed.length }))
    failed.forEach((f) => toasts.error(f))
    trashSel.value = new Set()
    await diskLoad()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    trashBusy.value = false
  }
}

const diskTotal = computed(() => diskOv.value?.dirs.reduce((s, d) => s + d.size, 0) ?? 0)
const diskMax = computed(() => Math.max(1, ...(diskOv.value?.dirs.map((d) => d.size) ?? [1])))
const diskClassLabel = (c: string) =>
  ({ caches: t('disk.caches'), logs: t('disk.logs'), npm: 'npm', xcode: 'Xcode DerivedData', simulator: t('disk.simulator') })[c] ?? c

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
    <!-- 磁盘缓存/大文件（F11） -->
    <div v-if="pick('diskScan')" class="card" style="grid-column: 1 / -1">
      <h3>{{ t('disk.title') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('disk.hint') }}</div>
      <div style="display: flex; gap: 8px; margin-bottom: 10px; align-items: center">
        <button class="btn sm primary" :disabled="diskLoading" @click="diskLoad">
          <span v-if="diskLoading" class="spin"></span>
          {{ diskOv ? t('common.refresh') : t('disk.scan') }}
        </button>
        <span v-if="diskOv" class="muted" style="font-size: 11px">{{ t('disk.total') }} {{ humanSize(diskTotal) }}</span>
        <span style="flex: 1"></span>
        <button class="btn sm danger" :disabled="trashBusy || !trashSel.size" @click="trashRun()">
          🗑 {{ t('disk.trashBtn') }}<template v-if="trashSel.size"> ({{ trashSel.size }})</template>
        </button>
      </div>
      <template v-if="diskOv">
        <div v-for="d in diskOv.dirs" :key="d.path" style="display: flex; align-items: center; gap: 8px; margin-bottom: 6px; font-size: 12px">
          <input type="checkbox" :checked="trashSel.has(d.path)" @change="toggleSel(d.path)" />
          <span class="tag" style="font-size: 9px; padding: 1px 8px; min-width: 120px; text-align: center; flex-shrink: 0">{{ diskClassLabel(d.class) }}</span>
          <div style="flex: 1; height: 10px; background: var(--bg-3); border-radius: 5px; overflow: hidden">
            <div style="height: 100%; background: var(--accent); opacity: 0.65" :style="{ width: (d.size / diskMax * 100).toFixed(1) + '%' }"></div>
          </div>
          <span class="mono" style="font-size: 11px; min-width: 70px; text-align: right">{{ humanSize(d.size) }}</span>
          <span v-if="d.truncated" class="muted" style="font-size: 9px">…</span>
        </div>
        <template v-if="diskOv.topFiles.length">
          <div class="muted" style="font-size: 11px; margin: 12px 0 4px">{{ t('disk.topFiles') }} ({{ diskOv.topFiles.length }})</div>
          <div class="log-box mono" style="padding: 0; max-height: 300px; overflow: auto">
            <div v-for="f in diskOv.topFiles" :key="f.path" style="display: flex; gap: 8px; align-items: center; padding: 4px 10px; border-bottom: 1px solid color-mix(in srgb, var(--line) 45%, transparent); font-size: 11px">
              <input type="checkbox" :checked="trashSel.has(f.path)" @change="toggleSel(f.path)" />
              <span class="tag" style="font-size: 9px; padding: 1px 6px; flex-shrink: 0">{{ f.class }}</span>
              <span style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap" :title="f.path">{{ f.path }}</span>
              <span style="flex: 1"></span>
              <span class="muted" style="flex-shrink: 0">{{ humanSize(f.size) }}</span>
              <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :title="t('common.copy')" @click="copy(f.path)">⧉</button>
              <button class="btn sm" style="font-size: 9px; padding: 1px 6px" :title="t('disk.reveal')" @click="invoke('reveal_path', { path: f.path })">→</button>
            </div>
          </div>
        </template>
      </template>
      <div v-else-if="!diskLoading" class="muted" style="font-size: 11px">{{ t('disk.empty') }}</div>
    </div>

    <!-- HTML 实时预览（M66，sandbox 禁脚本） -->
    <div v-if="pick('htmlPrev')" class="card" style="grid-column: 1 / -1">
      <h3>{{ t('tools.htmlPrev') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.htmlPrevHint') }}</div>
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <button class="btn sm" @click="htmlIn = HTML_SAMPLE">{{ t('tools.htmlSample') }}</button>
        <span style="flex: 1"></span>
        <button v-if="htmlIn" class="btn sm" @click="copy(htmlIn)">{{ t('common.copy') }}</button>
      </div>
      <div style="display: grid; grid-template-columns: 1fr 1fr; gap: 10px">
        <textarea class="input mono" rows="12" v-model="htmlIn" style="height: 320px" :placeholder="'<h1>Hello</h1>'" />
        <!-- allow-same-origin 仅便于程序读取；无 allow-scripts，脚本始终禁用 -->
        <iframe
          sandbox="allow-same-origin"
          :srcdoc="htmlIn"
          style="width: 100%; height: 320px; border: 1px solid var(--line); border-radius: 10px; background: #fff"
          :title="t('tools.htmlPrev')"
        />
      </div>
    </div>

    <!-- Markdown 预览（F7） -->
    <div v-if="pick('markdown')" class="card" style="grid-column: 1 / -1">
      <h3>{{ t('tools.markdown') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.desc.markdown') }}</div>
      <div style="display: grid; grid-template-columns: 1fr 1fr; gap: 10px">
        <textarea class="input mono" rows="14" v-model="mdIn" :placeholder="t('tools.mdPh')" style="width: 100%; font-size: 12px; resize: vertical"></textarea>
        <div class="md-view" v-html="mdOut"></div>
      </div>
    </div>

    <div v-if="pick('regex')" class="card dropzone" style="grid-column: 1 / -1" @dragover.prevent @drop="onFileDrop">
      <h3>{{ t('tools.catFile') }}</h3>
      <div style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap">
        <button class="btn sm primary" @click="chooseFile">{{ t('tools.selectFile') }}</button>
        <span class="mono muted" style="font-size: 12px; word-break: break-all">{{ filePath || '—' }}</span>
      </div>
    </div>

    <div v-if="pick('fileHash')" class="card dropzone" @dragover.prevent @drop="onFileDrop">
      <h3>{{ t('tools.fileHash') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
        <select class="input" v-model="hashAlgo" style="flex: 1">
          <option value="md5">MD5</option>
          <option value="sha1">SHA-1</option>
          <option value="sha256">SHA-256</option>
          <option value="sha512">SHA-512</option>
        </select>
        <button class="btn sm primary" :disabled="busy || !filePath" @click="doHash">
          <span v-if="busy" class="spin"></span>
          {{ t('tools.generate') }}
        </button>
      </div>
      <div v-if="hashResult">
        <div class="muted" style="font-size: 11.5px; margin-bottom: 4px">{{ fmtSize(hashResult.size) }} · {{ hashResult.algo.toUpperCase() }}</div>
        <div class="log-box mono" style="padding: 10px; word-break: break-all">{{ hashResult.hash }}</div>
        <button class="btn sm" style="margin-top: 8px" @click="copy(hashResult.hash)">{{ t('common.copy') }}</button>
      </div>
    </div>

    <div v-if="pick('batchCheck')" class="card" style="grid-column: 1 / -1">
      <h3>{{ t('tools.batchCheck') }}</h3>
      <textarea
        class="input mono"
        rows="4"
        v-model="batchPaths"
        :placeholder="t('tools.batchPlaceholder')"
        style="margin-bottom: 10px"
      ></textarea>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
        <select class="input" v-model="batchAlgo" style="width: 130px">
          <option value="md5">MD5</option>
          <option value="sha1">SHA-1</option>
          <option value="sha256">SHA-256</option>
          <option value="sha512">SHA-512</option>
        </select>
        <button class="btn sm primary" :disabled="batchBusy || !batchPaths.trim()" @click="runBatch">
          <span v-if="batchBusy" class="spin"></span>
          {{ t('tools.generate') }}
        </button>
      </div>
      <div v-if="batchResult.length" class="log-box mono" style="max-height: 160px">
        <div v-for="(e, i) in batchResult" :key="i" :style="{ color: e.ok ? 'var(--ok)' : 'var(--err)' }">
          {{ e.ok ? '✓' : '✕' }} {{ e.path }} · {{ e.hash }}
        </div>
      </div>
    </div>

    <div v-if="pick('fileB64')" class="card">
      <h3>{{ t('tools.fileB64') }}</h3>
      <label class="muted" style="display: flex; align-items: center; gap: 6px; font-size: 12px; margin-bottom: 10px">
        <input type="checkbox" v-model="dataUri" /> {{ t('tools.dataUri') }}
      </label>
      <button class="btn sm primary" :disabled="busy || !filePath" @click="doBase64">
        <span v-if="busy" class="spin"></span>
        {{ t('tools.generate') }}
      </button>
      <div v-if="b64Result" style="margin-top: 10px">
        <div class="muted" style="font-size: 11.5px; margin-bottom: 4px">{{ fmtSize(b64Result.size) }}</div>
        <div class="log-box mono" style="max-height: 140px; word-break: break-all">{{ b64Result.base64 }}</div>
        <button class="btn sm" style="margin-top: 8px" @click="copy(b64Result.base64)">{{ t('common.copy') }}</button>
      </div>
    </div>
  </div>
    <!-- 文本统计 -->
    <div v-if="pick('textStats')" class="card">
      <h3>{{ t('tools.textStats') }}</h3>
      <textarea
        v-model="statsIn"
        class="input mono"
        rows="6"
        style="width: 100%; font-size: 12px; resize: vertical; margin-bottom: 10px"
        :placeholder="t('tools.stPh')"
      ></textarea>
      <div style="display: flex; gap: 6px; margin-bottom: 10px; flex-wrap: wrap">
        <button class="btn sm" :disabled="!statsIn" @click="applyLineOp('asc')">A→Z</button>
        <button class="btn sm" :disabled="!statsIn" @click="applyLineOp('desc')">Z→A</button>
        <button class="btn sm" :disabled="!statsIn" @click="applyLineOp('uniq')">{{ t('tools.stUniq') }}</button>
      </div>
      <template v-if="statsRows.length">
        <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 10px">
          <span v-for="r in statsRows" :key="r.k" class="mono" style="font-size: 11.5px; padding: 4px 10px; border: 1px solid var(--border-soft); border-radius: 8px">
            {{ r.k }} <b>{{ r.v }}</b>
          </span>
        </div>
        <div v-if="statsWords.length">
          <div class="muted" style="font-size: 11.5px; margin-bottom: 4px">{{ t('tools.stTop') }}</div>
          <div style="display: flex; gap: 6px; flex-wrap: wrap">
            <span v-for="[w, n] in statsWords" :key="w" class="mono" style="font-size: 11.5px; padding: 3px 9px; background: var(--panel-2); border-radius: 7px">
              {{ w }} × {{ n }}
            </span>
          </div>
        </div>
      </template>
    </div>
</template>
