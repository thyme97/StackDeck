<script setup lang="ts">
// 诊断体检中心：一键健康检查 + 健康分 + 问题清单 + 修复
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { confirmDialog } from '../composables/confirm'
import { showContextMenu, type ContextMenuItem } from '../composables/contextMenu'
import { useSettingsStore } from '../stores/settings'
import { isTauri, invoke } from '../api/client'
import { useServicesStore, useToastStore } from '../stores/services'
import { errText } from '../utils'
import { saveFileDialog } from '../api/dialog'
import { t } from '../i18n'
import type { DiagnosticIssue, DiagnosticReport } from '../types'
import EmptyState from '../components/EmptyState.vue'
import Modal from '../components/Modal.vue'
import Sparkline from '../components/Sparkline.vue'
import FileViewer from '../components/FileViewer.vue'

const services = useServicesStore()
const toasts = useToastStore()
const router = useRouter()

const report = ref<DiagnosticReport | null>(null)
const loading = ref(false)
const fixing = ref('')
const lastRun = ref('')

async function run() {
  loading.value = true
  try {
    report.value = await invoke<DiagnosticReport>('run_diagnostics')
    lastRun.value = new Date().toLocaleTimeString()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

const issues = computed(() => report.value?.issues ?? [])
const errors = computed(() => issues.value.filter((i: DiagnosticIssue) => i.severity === 'error'))
const warns = computed(() => issues.value.filter((i: DiagnosticIssue) => i.severity === 'warn'))

const scoreColor = computed(() => {
  const s = report.value?.score ?? 100
  if (s >= 90) return 'var(--ok)'
  if (s >= 60) return 'var(--warn)'
  return 'var(--err)'
})

// M72：修复动作核心（无 fixing/run 管理），批量与单条共用
async function applyFixCore(issue: DiagnosticIssue) {
  if (!issue.fixId) return
  switch (issue.fixId) {
    case 'restart-service':
      await services.act(issue.fixArg ?? '', 'restart')
      break
    case 'start-php':
      await services.act('php', 'start')
      break
    case 'sync-hosts':
      await invoke('sync_sites_hosts_cmd')
      break
    case 'upgrade-service':
      // M79：brew 升级单个服务（耗时较长，不纳入批量）
      await invoke<string>('brew_upgrade', { names: [issue.fixArg ?? ''] })
      toasts.success(t('checkup.upgradeDone', { id: issue.fixArg ?? '' }))
      break
    case 'regen-cert':
      await invoke('mkcert_generate', { domain: issue.fixArg ?? '' })
      toasts.success(t('sites.sslRegenDone', { domain: issue.fixArg ?? '' }))
      break
    case 'cron-snapshot-now': {
      // CRN-1 修复动作：立即快照当前 crontab
      const name = await invoke<string>('cron_snapshot_manual')
      toasts.success(t('checkup.cronSnapDone', { name }))
      break
    }
    case 'cleanup-old-reports': {
      // CLN-1 修复动作：清 30 天前生成类报告（复用体检页 🧹 同命令）
      const r = await invoke<{ removed: number; freedBytes: number }>('cleanup_old_reports', { days: 30 })
      toasts.success(t('checkup.cleanOldDone', { n: r.removed, mb: (r.freedBytes / 1024 / 1024).toFixed(1) }))
      break
    }
    case 'copy-path-hint': {
      // 从 issue.detail 提取失效目录，生成 sed 风格排查命令复制
      const dirs = (issue.detail.match(/以下目录已不存在：([^。]+)。/) ?? [])[1] ?? ''
      const cmd = `grep -rn -- "$(echo '${dirs.split(', ')[0].replace(/'/g, "\'")}') " ~/.zshrc ~/.zprofile ~/.bash_profile 2>/dev/null || echo '目录在 PATH 缓存或系统级配置中'`
      await invoke('copy_text', { text: cmd })
      toasts.success(t('checkup.pathHintCopied'))
      break
    }
    case 'devcache-clean':
      // 检查 26 导航修复：直达工具箱缓存清理
      router.push({ path: '/tools', query: { cat: 'env', sub: 'cacheClean' } })
      break
    case 'docker-clean':
      // 检查 27 导航修复：直达 Docker 容器管理
      router.push({ path: '/tools', query: { cat: 'containers', sub: 'docker' } })
      break
    default:
      toasts.error(`未知修复动作: ${issue.fixId}`)
  }
}

async function applyFix(issue: DiagnosticIssue) {
  if (!issue.fixId) return
  fixing.value = issue.id
  try {
    await applyFixCore(issue)
    await run()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    fixing.value = ''
  }
}

// M72：一键批量修复安全项（幂等动作循环，完成后重跑一次体检）
const SAFE_FIX_IDS = new Set(['restart-service', 'start-php', 'sync-hosts', 'regen-cert', 'cleanup-old-reports', 'cron-snapshot-now'])
const bulkFixing = ref(false)
const bulkProgress = ref(0)
const bulkSafeCount = computed(() => issues.value.filter((i: DiagnosticIssue) => i.fixId && SAFE_FIX_IDS.has(i.fixId)).length)
// M83：问题清单 CSV 导出（id/severity/title/fixId → reports/）
// D1：诊断包一键导出（JSON 聚合 → reports/，报障直接发）
async function exportBundle() {
  try {
    const path = await invoke<string>('diagnostic_bundle')
    toasts.success(`${t('checkup.aggBundleDone')}: ${path.split('/').pop()}`)
    await invoke('reveal_path', { path }).catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function exportIssuesCsv() {
  const list = filteredIssues.value
  if (!list.length) return
  const rows = list.map((i: DiagnosticIssue) => [i.id, i.severity, i.title.replace(/"/g, '""'), i.fixId ?? ''])
  const csv = 'id,severity,title,fixId\n' + rows.map((r) => r.map((c) => `"${c}"`).join(',')).join('\n')
  try {
    const p = await invoke<string>('db_table_rows_export', { content: csv, ext: 'csv' })
    toasts.success(`${t('db.exported')}: ${p.split('/').pop()}`)
    await invoke('reveal_path', { path: p }).catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  }
}

// M110：问题清单 JSON 导出（结构化数据交换）
async function exportIssuesJson() {
  const list = filteredIssues.value
  if (!list.length) return
  const content = JSON.stringify(
    list.map((i: DiagnosticIssue) => ({ id: i.id, severity: i.severity, title: i.title, detail: i.detail, fixId: i.fixId ?? null, fixArg: i.fixArg ?? null })),
    null,
    2
  )
  try {
    const p = await invoke<string>('db_table_rows_export', { content, ext: 'json' })
    toasts.success(`${t('db.exported')}: ${p.split('/').pop()}`)
    await invoke('reveal_path', { path: p }).catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function fixAllSafe() {
  const list = issues.value.filter((i: DiagnosticIssue) => i.fixId && SAFE_FIX_IDS.has(i.fixId))
  if (!list.length || bulkFixing.value) return
  if (!await confirmDialog(t('checkup.bulkConfirm', { n: list.length }))) return
  bulkFixing.value = true
  bulkProgress.value = 0
  let ok = 0
  let fail = 0
  for (const [idx, i] of list.entries()) {
    try {
      await applyFixCore(i)
      ok++
    } catch (e) {
      toasts.error(`${i.id}: ${errText(e)}`)
      fail++
    }
    bulkProgress.value = idx + 1
  }
  bulkFixing.value = false
  toasts.push(t('checkup.bulkDone', { ok, fail }), fail ? 'info' : 'success')
  // M92：长任务完成桌面通知
  if (isTauri) {
    invoke('desktop_notify', { title: 'StackDeck', text: t('checkup.bulkDone', { ok, fail }) }).catch(() => {})
  }
  await run()
}

const severityIcon = (s: string) => (s === 'error' ? '✕' : s === 'warn' ? '⚠' : 'ℹ')
const sevTagClass = (s: string) => (s === 'error' ? 'err' : s === 'warn' ? 'warn' : 'info')

// 报告导出：Markdown 落盘 app_data/reports/ 并在 Finder 中显示
// 健康周报导出（L4）
const weeklyExporting = ref(false)
async function exportWeekly() {
  weeklyExporting.value = true
  try {
    const path = await invoke<string>('health_weekly_export')
    toasts.success(t('checkup.weeklyExported') + ': ' + path)
    await loadReports()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    weeklyExporting.value = false
  }
}

// 支持诊断包（M1）
const bundleBusy = ref(false)
// 另存为（M13）：生成内容直接写入用户选择路径
async function makeBundleSaveAs() {
  const path = await saveFileDialog('support-bundle.md', [{ name: 'Markdown', extensions: ['md'] }])
  if (!path) return
  bundleBusy.value = true
  try {
    await invoke<string>('support_bundle_save_to', { path })
    toasts.success(t('checkup.bundleDone') + ': ' + path)
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    bundleBusy.value = false
  }
}

async function makeBundle() {
  bundleBusy.value = true
  try {
    const path = await invoke<string>('support_bundle')
    toasts.success(t('checkup.bundleDone') + ': ' + path)
    await loadReports()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    bundleBusy.value = false
  }
}

const exporting = ref(false)
async function exportReport() {
  if (!report.value) return
  exporting.value = true
  try {
    const ts = new Date().toLocaleString()
    const lines = [
      `# StackDeck 体检报告`,
      ``,
      `- 时间：${ts}`,
      `- 健康分：**${report.value.score} / 100**`,
      `- 问题数：${issues.value.length}（错误 ${errors.value.length} · 警告 ${warns.value.length}）`,
      ``,
      `## 问题清单`,
      ``
    ]
    if (!issues.value.length) {
      lines.push('未发现任何问题 ✓')
    }
    for (const i of issues.value) {
      lines.push(`### ${severityIcon(i.severity)} [${i.severity.toUpperCase()}] ${i.title || i.id}`)
      if (i.detail) lines.push(i.detail)
      if (i.fixId) lines.push(`- 建议修复：${i.fixId}${i.fixArg ? ` (${i.fixArg})` : ''}`)
      lines.push('')
    }
    const path = await invoke<string>('save_checkup_report', { markdown: lines.join('\n') })
    toasts.success(t('checkup.exported') + ': ' + path)
    await invoke('reveal_path', { path }).catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    exporting.value = false
  }
}

// ===== 报告历史（自动体检 + 手动导出落盘 reports/）=====
interface ReportEntry {
  name: string
  path: string
  size: number
  mtimeMs: number
  auto: boolean
}
const reports = ref<ReportEntry[]>([])
const viewingReport = ref('')
function humanSize(n: number): string {
  if (n >= 1024 * 1024) return (n / 1024 / 1024).toFixed(1) + ' MB'
  if (n >= 1024) return (n / 1024).toFixed(1) + ' KB'
  return n + ' B'
}
// CLN-1：清理 30 天前的生成类报告（后端下限 7 天；用户导出文件不动）
const cleaning = ref(false)
async function cleanOldReports() {
  if (cleaning.value) return
  const ok = await confirmDialog(t('checkup.cleanOldConfirm'))
  if (!ok) return
  cleaning.value = true
  try {
    const r = await invoke<{ removed: number; freedBytes: number }>('cleanup_old_reports')
    toasts.success(t('checkup.cleanOldDone', { n: r.removed, mb: (r.freedBytes / 1024 / 1024).toFixed(1) }))
    await loadReports()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    cleaning.value = false
  }
}

async function loadReports() {
  try {
    reports.value = await invoke<ReportEntry[]>('list_checkup_reports')
  } catch {
    reports.value = []
  }
  initDiffSelection()
}

// ===== 健康快照对比（E 批 243）=====
interface IssueLine {
  severity: string
  title: string
}
interface CheckupDiff {
  score_a: number | null
  score_b: number | null
  resolved: IssueLine[]
  introduced: IssueLine[]
}
const diffA = ref('')
const diffB = ref('')
const diffResult = ref<CheckupDiff | null>(null)
const diffLoading = ref(false)

function initDiffSelection() {
  if (reports.value.length >= 2) {
    diffA.value = reports.value[1].name
    diffB.value = reports.value[0].name
  } else if (reports.value.length === 1) {
    diffA.value = diffB.value = reports.value[0].name
  }
}

async function runDiff() {
  if (!diffA.value || !diffB.value) return
  diffLoading.value = true
  try {
    diffResult.value = await invoke<CheckupDiff>('checkup_diff_report', {
      nameA: diffA.value,
      nameB: diffB.value
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    diffLoading.value = false
  }
}

const scoreDelta = () => {
  const d = diffResult.value
  if (!d || d.score_a === null || d.score_b === null) return null
  return d.score_b - d.score_a
}

// 健康分趋势（历史 auto-checkup 报告解析）
interface CheckupScore {
  date: string
  score: number
}
const scores = ref<CheckupScore[]>([])
// M58：问题清单 severity 筛选
const sevFilter = ref<'all' | 'error' | 'warn' | 'info'>('all')
const settings = useSettingsStore()
// M78：忽略项（持久化 settings.checkupMutedIds，同 id 不再出现在清单）
const mutedIds = computed(() => settings.settings.checkupMutedIds ?? [])
const filteredIssues = computed(() => {
  let list = sevFilter.value === 'all' ? issues.value : issues.value.filter((i: DiagnosticIssue) => i.severity === sevFilter.value)
  list = list.filter((i: DiagnosticIssue) => !mutedIds.value.includes(i.id))
  return list
})
function issueMenu(ev: MouseEvent, i: DiagnosticIssue) {
  const items: ContextMenuItem[] = [
    { label: t('checkup.ctxCopyId'), action: () => { invoke('copy_text', { text: i.id }); toasts.success(t('common.copied')) } },
    { label: t('checkup.ctxCopyDetail'), action: () => { invoke('copy_text', { text: `${i.title}\n${i.detail}` }); toasts.success(t('common.copied')) } }
  ]
  showContextMenu(ev, items)
}

async function muteIssue(issue: DiagnosticIssue) {
  if (!await confirmDialog(t('checkup.muteConfirm', { id: issue.id }))) return
  await settings.save({ checkupMutedIds: [...mutedIds.value, issue.id] })
  toasts.success(t('checkup.mutedToast'))
}

// M126：复制问题详情（id/标题/说明）便于外部报告
async function copyIssue(i: DiagnosticIssue) {
  const text = `${i.id}\n${i.title}\n${i.detail}`
  try {
    await navigator.clipboard.writeText(text)
  } catch {
    await invoke('copy_text', { text })
  }
  toasts.success(t('common.copied'))
}
// M81：忽略项管理弹层
const mutedOpen = ref(false)
async function unmuteOne(id: string) {
  await settings.save({ checkupMutedIds: mutedIds.value.filter((x) => x !== id) })
  toasts.success(t('checkup.unmutedToast'))
  if (!mutedIds.value.length) mutedOpen.value = false
}
async function unmuteAll() {
  if (!mutedIds.value.length) return
  if (!await confirmDialog(t('checkup.unmuteConfirm', { n: mutedIds.value.length }))) return
  await settings.save({ checkupMutedIds: [] })
  toasts.success(t('checkup.unmutedToast'))
}
const fmtDate = (d: string) => (d.length === 8 ? `${d.slice(4, 6)}-${d.slice(6)}` : d)

// M55：健康分趋势导出 CSV（reports/ 落盘 + reveal）
const trendExporting = ref(false)
async function exportTrend() {
  if (!scores.value.length) return
  trendExporting.value = true
  try {
    const path = await invoke<string>('checkup_trend_export_csv')
    toasts.success(t('checkup.trendExported') + ': ' + path)
    await invoke('reveal_path', { path }).catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    trendExporting.value = false
  }
}
async function loadScores() {
  try {
    scores.value = await invoke<CheckupScore[]>('checkup_scores')
  } catch {
    scores.value = []
  }
}

onMounted(() => {
  run()
  loadReports()
  loadScores()
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.checkup') }}</h1>
    <span class="spacer"></span>
    <span v-if="lastRun" class="sub">{{ t('checkup.lastRun') }} {{ lastRun }}</span>
    <button class="btn primary" :disabled="loading" @click="run">
      <span v-if="loading" class="spin"></span>
      {{ t('checkup.run') }}
    </button>
    <button class="btn" :disabled="weeklyExporting" @click="exportWeekly">
      <span v-if="weeklyExporting" class="spin"></span>
      {{ t('checkup.weeklyExport') }}
    </button>
    <button class="btn" :disabled="bundleBusy" @click="makeBundle">
      <span v-if="bundleBusy" class="spin"></span>
      {{ t('checkup.bundle') }}
    </button>
    <button class="btn" :disabled="bundleBusy" @click="makeBundleSaveAs">
      ⤓ {{ t('checkup.bundleSaveAs') }}
    </button>
    <button class="btn" :disabled="exporting || !report" @click="exportReport">
      <span v-if="exporting" class="spin"></span>
      📄 {{ t('checkup.export') }}
    </button>
  </div>

  <div class="grid-2" style="align-items: stretch">
    <div class="card" style="display: flex; align-items: center; gap: 20px">
      <div
        style="
          width: 96px;
          height: 96px;
          border-radius: 50%;
          display: flex;
          align-items: center;
          justify-content: center;
          font-size: 26px;
          font-weight: 800;
          border: 6px solid;
          flex: none;
        "
        :style="{ borderColor: scoreColor, color: scoreColor }"
      >
        {{ report?.score ?? '—' }}
      </div>
      <div>
        <div style="font-size: 15px; font-weight: 700; margin-bottom: 4px">
          {{ t('checkup.healthScore') }}
        </div>
        <div class="muted" style="font-size: 12.5px">
          <template v-if="report">
            {{ t('checkup.summary', { e: errors.length, w: warns.length }) }}
          </template>
          <template v-else>{{ t('common.loading') }}</template>
        </div>
        <div class="muted" style="font-size: 11.5px; margin-top: 6px">
          {{ t('checkup.hint') }}
        </div>
      </div>
    </div>

    <div class="card" style="display: flex; flex-direction: column; justify-content: center">
      <h3 style="margin-bottom: 8px">{{ t('checkup.legend') }}</h3>
      <div style="display: flex; flex-direction: column; gap: 6px; font-size: 12.5px">
        <div><span class="tag err">✕ {{ t('checkup.error') }}</span> <span class="muted">{{ t('checkup.errorDesc') }}</span></div>
        <div><span class="tag warn">⚠ {{ t('checkup.warn') }}</span> <span class="muted">{{ t('checkup.warnDesc') }}</span></div>
        <div class="muted" style="font-size: 11.5px; margin-top: 4px">{{ t('checkup.fixHint') }}</div>
      </div>
    </div>
  </div>

  <div class="card" v-if="issues.length" style="margin-top: 14px">
    <h3>
      {{ t('checkup.issues') }} ({{ issues.length }})
      <button
        v-if="mutedIds.length"
        class="btn sm"
        style="font-size: 10.5px; padding: 2px 8px; margin-right: 6px"
        :title="t('checkup.unmuteHint')"
        @click="mutedOpen = !mutedOpen"
      >🔇 {{ t('checkup.mutedCount', { n: mutedIds.length }) }}</button>
      <span style="margin-left: 8px"></span>
      <button
        v-for="f in (['all', 'error', 'warn', 'info'] as const)"
        :key="f"
        class="btn sm"
        :class="{ primary: sevFilter === f }"
        style="font-size: 10.5px; padding: 2px 8px; margin-right: 4px"
        @click="sevFilter = f"
      >{{ t('checkup.sev' + f) }}</button>
      <button
        class="btn sm"
        style="font-size: 10.5px; padding: 2px 8px; margin-right: 4px"
        :title="t('checkup.exportIssuesHint')"
        @click="exportIssuesCsv"
      >⬇ {{ t('checkup.exportIssues') }}</button>
      <button class="btn" :disabled="cleaning" :title="t('checkup.cleanOldHint')" @click="cleanOldReports">
        <span v-if="cleaning" class="spin"></span>🧹 {{ t('checkup.cleanOld') }}
      </button>
      <button
        class="btn sm"
        style="font-size: 10.5px; padding: 2px 8px; margin-right: 4px"
        :title="t('checkup.aggBundleHint')"
        @click="exportBundle"
      >🩺 {{ t('checkup.aggBundle') }}</button>
      <button
        class="btn sm"
        style="font-size: 10.5px; padding: 2px 8px; margin-right: 4px"
        title="JSON"
        @click="exportIssuesJson"
      >⬇ JSON</button>
      <button
        v-if="bulkSafeCount"
        class="btn sm primary"
        style="font-size: 10.5px; padding: 2px 8px"
        :disabled="bulkFixing"
        :title="t('checkup.bulkHint')"
        @click="fixAllSafe"
            >⚡ {{ bulkFixing ? `${bulkProgress}/${bulkSafeCount}` : t('checkup.bulkFix') }} ({{ bulkSafeCount }})</button>
    </h3>
      <p v-if="settings.appInfo?.os === 'windows'" class="muted" style="font-size: 11px; margin: 6px 0 0">{{ t('settings.winLimited') }}</p>
    <div v-if="mutedOpen" class="log-box" style="padding: 10px; margin-bottom: 10px">
      <div class="muted" style="font-size: 11.5px; margin-bottom: 6px">{{ t('checkup.mutedTitle') }}</div>
      <div v-for="id in mutedIds" :key="id" style="display: flex; align-items: center; gap: 8px; padding: 3px 0; font-size: 12px">
        <span class="mono" style="flex: 1">{{ id }}</span>
        <button class="btn sm" style="font-size: 10px; padding: 1px 8px" @click="unmuteOne(id)">{{ t('checkup.unmuteOne') }}</button>
      </div>
      <button class="btn sm" style="margin-top: 6px; font-size: 10.5px" @click="unmuteAll">{{ t('checkup.unmuteAll') }}</button>
    </div>
    <div
      v-for="i in filteredIssues"
      :key="i.id"
      class="path-row"
      style="align-items: flex-start"
      @contextmenu.prevent="issueMenu($event, i)"
    >
      <span class="tag" :class="sevTagClass(i.severity)">
        {{ severityIcon(i.severity) }} {{ t('checkup.' + i.severity) }}
      </span>
      <div style="flex: 1; min-width: 0">
        <div style="font-weight: 600; font-size: 13px">{{ i.title }}</div>
        <div class="muted" style="font-size: 12px; margin-top: 2px">{{ i.detail }}</div>
      </div>
      <button
        class="btn sm"
        style="font-size: 10.5px"
        :title="t('checkup.copyIssue')"
        @click="copyIssue(i)"
      >⧉</button>
      <button
        class="btn sm"
        style="font-size: 10.5px"
        :title="t('checkup.muteHint')"
        @click="muteIssue(i)"
      >🔇</button>
      <button
        v-if="i.fixId"
        class="btn sm primary"
        :disabled="fixing === i.id"
        style="flex: none"
        @click="applyFix(i)"
      >
        <span v-if="fixing === i.id" class="spin"></span>
        {{ t('checkup.fix') }}
      </button>
    </div>
  </div>
  <div class="card" v-else-if="report" style="margin-top: 14px">
    <EmptyState kind="check" :title="t('checkup.allGood')" />
  </div>

  <!-- 报告历史（自动体检 + 手动导出） -->
  <div class="card" v-if="reports.length" style="margin-top: 14px">
    <h3>{{ t('checkup.reports') }} ({{ reports.length }})</h3>
    <div v-for="r in reports" :key="r.path" class="path-row">
      <span class="tag" :class="r.auto ? 'info' : ''" style="font-size: 10px">{{ r.auto ? t('checkup.reportAuto') : t('checkup.reportManual') }}</span>
      <span class="mono" style="font-size: 12px">{{ r.name }}</span>
      <span class="muted" style="font-size: 11px">{{ humanSize(r.size) }} · {{ new Date(r.mtimeMs).toLocaleString() }}</span>
      <span style="flex: 1"></span>
      <button class="btn sm" @click="viewingReport = r.path">{{ t('checkup.reportView') }}</button>
    </div>

    <!-- 快照对比 -->
    <div style="margin-top: 12px; padding-top: 12px; border-top: 1px solid var(--line)">
      <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-bottom: 10px">
        <b style="font-size: 13px">{{ t('checkup.diffTitle') }}</b>
        <select class="input" v-model="diffA" style="font-size: 12px">
          <option v-for="r in reports" :key="'a' + r.name" :value="r.name">{{ r.name }}</option>
        </select>
        <span class="muted">→</span>
        <select class="input" v-model="diffB" style="font-size: 12px">
          <option v-for="r in reports" :key="'b' + r.name" :value="r.name">{{ r.name }}</option>
        </select>
        <button class="btn sm primary" :disabled="diffLoading" @click="runDiff">{{ t('checkup.diffRun') }}</button>
      </div>
      <template v-if="diffResult">
        <div style="display: flex; gap: 10px; align-items: center; margin-bottom: 8px; flex-wrap: wrap">
          <span class="mono" style="font-size: 13px">{{ diffResult.score_a ?? '—' }} → {{ diffResult.score_b ?? '—' }}</span>
          <span
            v-if="scoreDelta() !== null"
            class="tag"
            :class="scoreDelta()! > 0 ? 'ok' : scoreDelta()! < 0 ? 'danger' : ''"
            style="font-size: 11px"
          >
            {{ scoreDelta()! > 0 ? '+' : '' }}{{ scoreDelta() }}
          </span>
        </div>
        <div style="display: grid; grid-template-columns: 1fr 1fr; gap: 10px">
          <div>
            <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('checkup.diffResolved') }} ({{ diffResult.resolved.length }})</div>
            <div v-for="i in diffResult.resolved" :key="'r' + i.title" class="mono" style="font-size: 11px; color: var(--ok, #2f9d56)">
              ✓ [{{ i.severity }}] {{ i.title }}
            </div>
            <div v-if="!diffResult.resolved.length" class="muted" style="font-size: 11px">—</div>
          </div>
          <div>
            <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('checkup.diffIntroduced') }} ({{ diffResult.introduced.length }})</div>
            <div v-for="i in diffResult.introduced" :key="'i' + i.title" class="mono" style="font-size: 11px; color: var(--danger, #e5484d)">
              + [{{ i.severity }}] {{ i.title }}
            </div>
            <div v-if="!diffResult.introduced.length" class="muted" style="font-size: 11px">—</div>
          </div>
        </div>
      </template>
    </div>
  </div>

  <!-- 报告内容查看 -->
  <Modal
    v-if="viewingReport"
    :title="t('checkup.reportView')"
    :subtitle="viewingReport.split('/').pop()"
    @close="viewingReport = ''"
  >
    <FileViewer :path="viewingReport" />
    <template #footer>
      <button class="btn" @click="viewingReport = ''">{{ t('common.close') }}</button>
    </template>
  </Modal>

  <!-- 健康分趋势（历史自动体检） -->
  <div class="card" v-if="scores.length >= 2" style="margin-top: 14px">
    <h3>
      📈 {{ t('checkup.scoreTrend') }}
      <button class="btn sm" style="margin-left: 8px; font-weight: 400; font-size: 10.5px" :disabled="trendExporting" @click="exportTrend">⤓ CSV</button>
      <span class="muted" style="margin-left: auto; font-weight: 400; font-size: 11px">
        {{ fmtDate(scores[0].date) }} → {{ fmtDate(scores[scores.length - 1].date) }} ·
        {{ t('checkup.scoreLatest', { n: String(scores[scores.length - 1].score) }) }}
      </span>
    </h3>
    <Sparkline :values="scores.map((s) => s.score)" :max="100" show-latest />
    <div class="muted" style="font-size: 11px; display: flex; gap: 10px; flex-wrap: wrap; margin-top: 4px">
      <span v-for="s in scores" :key="s.date" class="mono">{{ fmtDate(s.date) }} {{ s.score }}</span>
    </div>
  </div>
</template>
