<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'
import { errText } from '../utils'
import Modal from '../components/Modal.vue'
import { confirmDialog } from '../composables/confirm'
import { useSettingsStore } from '../stores/settings'

const toasts = useToastStore()
const settingsStore = useSettingsStore()
// WIN-W5：Windows 切换为 schtasks 只读清单
const isWin = computed(() => settingsStore.appInfo?.os === 'windows')
interface SchTask {
  name: string
  nextRun: string
  status: string
}
const winTasks = ref<SchTask[]>([])
const content = ref('')
const loading = ref(false)
const saving = ref(false)
const loadedEmpty = ref(false)

// M122：crontab 备份导出（reports/crontab-<ts>.txt + reveal）
async function exportCrontab() {
  if (!content.value.trim()) return
  try {
    const p = await invoke<string>('db_table_rows_export', { content: content.value, ext: 'txt', prefix: 'crontab' })
    toasts.success(t('crontab.exported'))
    await invoke('reveal_path', { path: p }).catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 语义预览：对每条 cron 表达式调用后端描述器
const nextRuns = ref<(number | null)[]>([])
const previews = ref<{ expr: string; desc: string; lineIdx: number }[]>([])
let previewTimer: number | undefined

function schedulePreview() {
  if (previewTimer) window.clearTimeout(previewTimer)
  previewTimer = window.setTimeout(runPreview, 400)
}

async function runPreview() {
  const lines = content.value.split('\n')
  const entries = lines
    .map((raw, idx) => ({ raw, idx }))
    .filter(({ raw }) => {
      const tr = raw.trim()
      return tr && !tr.startsWith('#') && tr.split('#')[0].trim()
    })
  const exprs = entries.map(({ raw }) => raw.split('#')[0].trim())
  if (!exprs.length) {
    previews.value = []
    return
  }
  try {
    const descs = await invoke<string[]>('describe_cron', { exprs })
    previews.value = exprs.map((expr, i) => ({ expr, desc: descs[i] ?? '', lineIdx: entries[i].idx }))
    // F39：下次触发时间（逐表达式，失败为 null）
    try {
      const nexts = await invoke<(number | null)[]>('cron_next_batch', { exprs })
      nextRuns.value = nexts
    } catch {
      nextRuns.value = []
    }
  } catch {
    previews.value = []
  }
}

// M136：行级禁用（注释停用）/恢复
function toggleLine(idx: number) {
  const lines = content.value.split('\n')
  if (!lines[idx]?.trim() || lines[idx].trim().startsWith('#')) return
  lines[idx] = `# ${lines[idx]}`
  content.value = lines.join('\n')
  schedulePreview()
}
function restoreLine(idx: number) {
  const lines = content.value.split('\n')
  if (!lines[idx]?.trim().startsWith('#')) return
  lines[idx] = lines[idx].replace(/^(\s*)#+\s?/, '$1')
  content.value = lines.join('\n')
  schedulePreview()
}
// 已注释且正文像 cron 表达式（≥5 字段）的行
const disabledCrons = computed(() =>
  content.value
    .split('\n')
    .map((raw, idx) => ({ raw, idx }))
    .filter(({ raw }) => {
      const tr = raw.trim()
      if (!tr.startsWith('#')) return false
      const body = tr.replace(/^#+\s?/, '')
      if (!body || body.startsWith('#')) return false
      return body.split('#')[0].trim().split(/\s+/).length >= 5
    })
    .map(({ raw, idx }) => ({ idx, expr: raw.replace(/^#+\s?/, '').split('#')[0].trim() }))
)

const previewList = computed(() => previews.value)

// 快照与回滚（H12）
const snaps = ref<string[]>([])
const selSnap = ref('')
const restoring = ref(false)
const fmtSnap = (n: string) => {
  const m = n.match(/^cron-(\d+)\.txt$/)
  return m ? new Date(Number(m[1]) * 1000).toLocaleString() : n
}
async function loadSnaps() {
  try {
    snaps.value = await invoke<string[]>('cron_snapshots_list')
  } catch {
    snaps.value = []
  }
}
// 快照与当前对比（L14）：复用后端 LCS diff
interface DiffLine {
  tag: string
  text: string
}
const diffResult = ref<DiffLine[] | null>(null)
const diffSnapName = ref('')
async function diffSnap() {
  if (!selSnap.value) return
  try {
    const snapContent = await invoke<string>('cron_snapshot_content', { name: selSnap.value })
    const [lines] = await invoke<[DiffLine[], unknown]>('text_diff', { a: content.value, b: snapContent })
    diffSnapName.value = selSnap.value
    diffResult.value = lines.filter((l) => l.tag !== 'same').slice(0, 200)
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function restoreSnap() {
  if (!selSnap.value) return
  if (!(await confirmDialog(t('cron.snapRestoreConfirm', { name: fmtSnap(selSnap.value) })))) return
  restoring.value = true
  try {
    await invoke('cron_snapshot_restore', { name: selSnap.value })
    toasts.success(t('cron.snapRestored', { name: fmtSnap(selSnap.value) }))
    selSnap.value = ''
    await load()
    await loadSnaps()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    restoring.value = false
  }
}

// CRN-1：手动立即快照当前 crontab（滚动保留 5 份；体检修复动作同命令）
const snapping = ref(false)
async function snapshotNow() {
  if (snapping.value) return
  snapping.value = true
  try {
    const name = await invoke<string>('cron_snapshot_manual')
    toasts.success(t('checkup.cronSnapDone', { name }))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    snapping.value = false
  }
}

async function load() {
  loading.value = true
  try {
    if (isWin.value) {
      winTasks.value = await invoke<SchTask[]>('schtasks_list')
      return
    }
    content.value = await invoke<string>('get_crontab')
    loadedEmpty.value = content.value.trim() === ''
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    loading.value = false
  }
}

// WIN-CRNE：计划任务操作（run/end/enable/disable/delete）——后端拒绝系统任务
type CrneAction = 'run' | 'end' | 'enable' | 'disable' | 'delete'
const acting = ref('')
const taskDisabled = (task: SchTask) => task.status === 'Disabled' || task.status.includes('已禁用')
async function taskAction(action: CrneAction, task: SchTask) {
  if (action === 'delete' && !(await confirmDialog(t('crontab.taskDeleteConfirm', { name: task.name })))) return
  acting.value = action + task.name
  try {
    await invoke<string>('schtasks_task_action', { action, name: task.name })
    toasts.success(t('crontab.taskActionDone'))
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    acting.value = ''
  }
}

// WIN-CRNE2：新建计划任务（schtasks /Create）——调度类型驱动的动态表单
const showCreate = ref(false)
const creating = ref(false)
const crForm = ref({ name: '', command: '', schedule: 'minutes', modifier: 15, time: '09:00', day: 'MON' })
const SCH_DAY_OPTIONS = ['MON', 'TUE', 'WED', 'THU', 'FRI', 'SAT', 'SUN']
async function taskCreate() {
  creating.value = true
  try {
    await invoke<string>('schtasks_task_create', {
      name: crForm.value.name,
      command: crForm.value.command,
      schedule: crForm.value.schedule,
      modifier: crForm.value.modifier,
      time: crForm.value.time,
      day: crForm.value.day
    })
    toasts.success(t('crontab.taskCreated'))
    showCreate.value = false
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    creating.value = false
  }
}

async function save() {
  saving.value = true
  try {
    await invoke('save_crontab', { content: content.value })
    toasts.success(t('crontab.saved'))
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    saving.value = false
  }
}

const examples = [
  { expr: '* * * * *', key: 'crontab.ex1' },
  { expr: '0 * * * *', key: 'crontab.ex2' },
  { expr: '0 2 * * *', key: 'crontab.ex3' },
  { expr: '0 9 * * 1', key: 'crontab.ex4' },
  { expr: '0 0 1 * *', key: 'crontab.ex5' },
  { expr: '* * * * * cd /path/to/project && php artisan schedule:run >> /dev/null 2>&1', key: 'crontab.ex6' },
  { expr: '*/15 * * * * cd /path/to/site && wp cron event run --due-now', key: 'crontab.ex7' }
]

function insert(expr: string) {
  content.value += (content.value.endsWith('\n') || content.value === '' ? '' : '\n') + `${expr} # `
}

// ---- 表达式构建器：5 字段模式化生成，实时语义预览 ----
interface FieldSpec {
  mode: 'every' | 'step' | 'list' | 'range' | 'at'
  value: string
}
const FIELDS: { key: string; labelKey: string; min: number; max: number }[] = [
  { key: 'minute', labelKey: 'crontab.fMinute', min: 0, max: 59 },
  { key: 'hour', labelKey: 'crontab.fHour', min: 0, max: 23 },
  { key: 'day', labelKey: 'crontab.fDay', min: 1, max: 31 },
  { key: 'month', labelKey: 'crontab.fMonth', min: 1, max: 12 },
  { key: 'dow', labelKey: 'crontab.fDow', min: 0, max: 7 }
]
const builder = ref<Record<string, FieldSpec>>({
  minute: { mode: 'every', value: '' },
  hour: { mode: 'every', value: '' },
  day: { mode: 'every', value: '' },
  month: { mode: 'every', value: '' },
  dow: { mode: 'every', value: '' }
})
const MODE_KEYS: Record<FieldSpec['mode'], string> = {
  every: 'crontab.mEvery',
  step: 'crontab.mStep',
  list: 'crontab.mList',
  range: 'crontab.mRange',
  at: 'crontab.mAt'
}

function buildField(f: FieldSpec, min: number, max: number): { text: string; ok: boolean } {
  const nums = (s: string) =>
    s.split(',').map((x) => x.trim()).filter(Boolean).map(Number)
  const inRange = (n: number) => Number.isInteger(n) && n >= min && n <= max
  switch (f.mode) {
    case 'every':
      return { text: '*', ok: true }
    case 'step': {
      const n = Number(f.value)
      return { text: `*/${n}`, ok: inRange(n) && n >= 1 }
    }
    case 'list': {
      const ns = nums(f.value)
      return { text: ns.join(','), ok: ns.length > 0 && ns.every(inRange) }
    }
    case 'range': {
      const [a, b] = f.value.split('-').map((x) => Number(x.trim()))
      return { text: `${a}-${b}`, ok: inRange(a) && inRange(b) && a <= b }
    }
    case 'at': {
      const n = Number(f.value)
      return { text: String(n), ok: inRange(n) }
    }
  }
}

const builderExpr = computed(() =>
  FIELDS.map((f) => buildField(builder.value[f.key], f.min, f.max).text).join(' ')
)
const builderOk = computed(() =>
  FIELDS.every((f) => buildField(builder.value[f.key], f.min, f.max).ok)
)
const builderDesc = ref('')
let builderTimer: number | undefined
watch(builderExpr, () => {
  if (builderTimer) window.clearTimeout(builderTimer)
  builderTimer = window.setTimeout(async () => {
    if (!builderOk.value) {
      builderDesc.value = ''
      return
    }
    try {
      const descs = await invoke<string[]>('describe_cron', { exprs: [builderExpr.value] })
      builderDesc.value = descs[0] ?? ''
    } catch {
      builderDesc.value = ''
    }
  }, 300)
}, { immediate: true })

onMounted(() => {
  load()
  schedulePreview()
  loadSnaps()
})

// WIN-W5：appInfo 晚于挂载到达时（深链直开/慢启动），isWin 翻转后补拉任务清单
watch(isWin, (win) => {
  if (win && !winTasks.value.length && !loading.value) load()
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.crontab') }}</h1>
    <span class="muted" style="font-size: 12px">{{ isWin ? t('crontab.winHint') : t('crontab.hint') }}</span>
    <span class="spacer"></span>
    <button class="btn sm" :disabled="loading" @click="load">
      <span v-if="loading" class="spin"></span>
      {{ t('common.refresh') }}
    </button>
    <button v-if="isWin" class="btn sm primary" @click="showCreate = true">＋ {{ t('crontab.taskCreate') }}</button>
    <button class="btn sm" :disabled="snapping" :title="t('crontab.snapNowHint')" @click="snapshotNow">
      <span v-if="snapping" class="spin"></span>⧉ {{ t('crontab.snapNow') }}
    </button>
    <button v-if="!isWin" class="btn sm" :disabled="!content.trim() || loading" :title="t('crontab.exportHint')" @click="exportCrontab">⤓</button>
    <button v-if="!isWin" class="btn primary sm" :disabled="saving" @click="save">
      <span v-if="saving" class="spin"></span>
      {{ t('common.save') }}
    </button>
    <select v-if="snaps.length && !isWin" class="input" v-model="selSnap" style="width: 170px; font-size: 11.5px">
      <option value="">{{ t('cron.snapPh') }}</option>
      <option v-for="n in snaps" :key="n" :value="n">{{ fmtSnap(n) }}</option>
    </select>
    <button v-if="snaps.length && !isWin" class="btn sm" :disabled="!selSnap || restoring" @click="restoreSnap">
      <span v-if="restoring" class="spin"></span>
      {{ t('cron.snapRestore') }}
    </button>
    <button v-if="snaps.length && !isWin" class="btn sm" :disabled="!selSnap" @click="diffSnap">{{ t('cron.snapDiff') }}</button>
  </div>

  <Modal v-if="diffResult" :title="t('cron.snapDiffTitle', { name: fmtSnap(diffSnapName) })" @close="diffResult = null">
    <div class="mono" style="max-height: 46vh; overflow: auto; font-size: 11.5px; border: 1px solid var(--line); border-radius: 8px; padding: 10px">
      <div v-if="!diffResult.length" class="muted">{{ t('cron.snapSame') }}</div>
      <div
        v-for="(l, i) in diffResult"
        :key="i"
        :style="l.tag === 'add' ? 'color: var(--ok)' : l.tag === 'del' ? 'color: var(--err)' : ''"
      >{{ l.tag === 'add' ? '+' : '-' }} {{ l.text }}</div>
    </div>
  </Modal>

  <div v-if="isWin" class="card">
    <div v-if="winTasks.length" class="log-box mono" style="padding: 0; max-height: 420px; overflow: auto">
      <div
        v-for="task in winTasks"
        :key="task.name"
        style="display: flex; gap: 10px; align-items: center; padding: 5px 10px; border-bottom: 1px solid color-mix(in srgb, var(--line) 45%, transparent); font-size: 11px"
      >
        <span style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap" :title="task.name">{{ task.name }}</span>
        <span style="flex: 1"></span>
        <span class="tag mono" style="font-size: 9.5px; padding: 1px 6px; flex-shrink: 0">{{ task.nextRun }}</span>
        <span
          class="tag"
          :class="task.status === 'Running' || task.status.includes('运行') ? 'ok' : task.status === 'Ready' || task.status.includes('就绪') ? 'info' : ''"
          style="font-size: 9px; padding: 1px 6px; flex-shrink: 0"
        >{{ task.status }}</span>
        <!-- WIN-CRNE：任务操作（系统任务 \Microsoft\ 由后端拒绝） -->
        <span style="flex-shrink: 0; display: flex; gap: 4px">
          <button class="btn sm" style="font-size: 10px; padding: 1px 7px" :title="t('crontab.taskRun')" :disabled="acting !== ''" @click="taskAction('run', task)">▶</button>
          <button class="btn sm" style="font-size: 10px; padding: 1px 7px" :title="t('crontab.taskEnd')" :disabled="acting !== ''" @click="taskAction('end', task)">⏹</button>
          <button v-if="taskDisabled(task)" class="btn sm" style="font-size: 10px; padding: 1px 7px" :title="t('crontab.taskEnable')" :disabled="acting !== ''" @click="taskAction('enable', task)">⏻</button>
          <button v-else class="btn sm" style="font-size: 10px; padding: 1px 7px" :title="t('crontab.taskDisable')" :disabled="acting !== ''" @click="taskAction('disable', task)">⏸</button>
          <button class="btn sm" style="font-size: 10px; padding: 1px 7px" :title="t('crontab.taskDelete')" :disabled="acting !== ''" @click="taskAction('delete', task)">🗑</button>
        </span>
      </div>
    </div>
    <div v-else class="muted" style="font-size: 11px; padding: 10px 0">{{ loading ? t('common.loading') : t('crontab.winEmpty') }}</div>
  </div>

  <!-- WIN-CRNE2：新建计划任务表单（调度类型驱动动态显隐） -->
  <Modal v-if="showCreate" :title="t('crontab.taskCreateTitle')" @close="showCreate = false">
    <div style="display: grid; gap: 10px">
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('crontab.taskName') }}</div>
        <input v-model="crForm.name" class="input mono" :placeholder="t('crontab.taskNamePh')" />
      </div>
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('crontab.taskCommand') }}</div>
        <input v-model="crForm.command" class="input mono" :placeholder="t('crontab.taskCommandPh')" />
      </div>
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('crontab.taskSchedule') }}</div>
        <select v-model="crForm.schedule" class="input">
          <option value="minutes">{{ t('crontab.schedMinutes') }}</option>
          <option value="hourly">{{ t('crontab.schedHourly') }}</option>
          <option value="daily">{{ t('crontab.schedDaily') }}</option>
          <option value="weekly">{{ t('crontab.schedWeekly') }}</option>
        </select>
      </div>
      <div v-if="crForm.schedule === 'minutes' || crForm.schedule === 'hourly'">
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('crontab.taskModifier') }}</div>
        <input type="number" min="1" v-model.number="crForm.modifier" class="input" />
      </div>
      <div v-if="crForm.schedule === 'daily' || crForm.schedule === 'weekly'">
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('crontab.taskTime') }}</div>
        <input v-model="crForm.time" class="input mono" placeholder="09:00" />
      </div>
      <div v-if="crForm.schedule === 'weekly'">
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('crontab.taskDay') }}</div>
        <select v-model="crForm.day" class="input">
          <option v-for="d in SCH_DAY_OPTIONS" :key="d" :value="d">{{ d }}</option>
        </select>
      </div>
      <div style="display: flex; justify-content: flex-end; gap: 8px">
        <button class="btn sm" @click="showCreate = false">{{ t('common.cancel') }}</button>
        <button class="btn sm primary" :disabled="creating || !crForm.name.trim() || !crForm.command.trim()" @click="taskCreate">
          <span v-if="creating" class="spin"></span>
          {{ t('common.save') }}
        </button>
      </div>
    </div>
  </Modal>

  <div v-if="!isWin" class="grid-2" style="align-items: start; grid-template-columns: 2fr 1fr">
    <div class="card">
      <div v-if="loadedEmpty" class="muted" style="font-size: 12px; margin-bottom: 8px">
        {{ t('crontab.empty') }}
      </div>
      <textarea class="input" rows="16" v-model="content" spellcheck="false" @input="schedulePreview"></textarea>

      <div v-if="previewList.length" style="margin-top: 12px">
        <div class="muted" style="font-size: 11.5px; margin-bottom: 6px">{{ t('crontab.preview') }}</div>
        <div v-for="(p, i) in previewList" :key="i" class="path-row" style="padding: 5px 10px; flex-wrap: wrap">
          <span v-if="nextRuns[i]" class="tag ok mono" style="font-size: 10px" :title="t('crontab.nextRun')">
            {{ new Date(nextRuns[i]! * 1000).toLocaleString() }}
          </span>
          <span class="mono" style="font-size: 11.5px; flex: none">{{ p.expr }}</span>
          <span style="flex: 1"></span>
          <span class="tag info" style="font-size: 10.5px">{{ p.desc || '—' }}</span>
          <button class="btn sm" style="font-size: 10px; padding: 1px 8px" :title="t('crontab.disableRow')" @click="toggleLine(p.lineIdx)">⏸</button>
        </div>
      </div>
    </div>

    <div v-if="disabledCrons.length" class="card">
      <h3>⏸ {{ t('crontab.disabledRows') }} <span class="muted" style="font-size: 11px; font-weight: 400">{{ disabledCrons.length }}</span></h3>
      <div v-for="d in disabledCrons" :key="d.idx" class="path-row" style="padding: 5px 10px">
        <span class="mono muted" style="font-size: 11.5px; flex: 1">{{ d.expr }}</span>
        <button class="btn sm" style="font-size: 10.5px" :title="t('crontab.enableRow')" @click="restoreLine(d.idx)">▶</button>
      </div>
      <p class="muted" style="font-size: 11px; margin-top: 6px">{{ t('crontab.disabledHint') }}</p>
    </div>

    <div class="card">
      <h3>{{ t('crontab.examples') }}</h3>
      <div
        v-for="ex in examples"
        :key="ex.expr"
        class="path-row"
        style="cursor: pointer"
        @click="insert(ex.expr)"
      >
        <span class="mono" style="font-size: 12px; flex: 1">{{ ex.expr }}</span>
        <span class="muted" style="font-size: 11.5px">{{ t(ex.key) }}</span>
      </div>
      <p class="muted" style="font-size: 11.5px; margin-top: 10px">
        分　钟　小时　日　月　星期
      </p>
    </div>

    <!-- 表达式构建器 -->
    <div class="card" style="grid-column: 1 / -1">
      <h3>🧰 {{ t('crontab.builder') }}</h3>
      <div style="display: flex; gap: 10px; flex-wrap: wrap">
        <div v-for="f in FIELDS" :key="f.key" style="min-width: 150px; flex: 1">
          <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t(f.labelKey) }}</div>
          <div style="display: flex; gap: 6px">
            <select v-model="builder[f.key].mode" class="input" style="width: 92px; font-size: 12px">
              <option v-for="(k, m) in MODE_KEYS" :key="m" :value="m">{{ t(k) }}</option>
            </select>
            <input
              v-if="builder[f.key].mode !== 'every'"
              v-model="builder[f.key].value"
              class="input mono"
              style="flex: 1; min-width: 60px; font-size: 12px"
              :placeholder="builder[f.key].mode === 'list' ? '0,15,30' : builder[f.key].mode === 'range' ? '9-18' : String(f.min)"
            />
          </div>
        </div>
      </div>
      <div style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-top: 12px">
        <span class="mono" :style="{ fontSize: '13px', fontWeight: 700, color: builderOk ? 'var(--accent)' : 'var(--err)' }">
          {{ builderExpr }}
        </span>
        <span v-if="builderDesc && builderOk" class="tag info" style="font-size: 10.5px">{{ builderDesc }}</span>
        <span style="flex: 1"></span>
        <button class="btn sm primary" :disabled="!builderOk" @click="insert(builderExpr)">
          {{ t('crontab.insert') }}
        </button>
      </div>
    </div>
  </div>
</template>
