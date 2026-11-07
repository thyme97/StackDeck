<script setup lang="ts">
// 数据库一键管理（对标 FlyEnv）：mysql/mariadb/postgresql 列表/创建/删除
import {computed, onMounted, ref, watch} from 'vue'
import { invoke } from '../api/client'
import { saveFileDialog } from '../api/dialog'
import { useToastStore } from '../stores/services'
import { errText, toCsv } from '../utils'
import { t } from '../i18n'
import { confirmDialog } from '../composables/confirm'
import { useCopy } from '../composables/useCopy'
import { loadSqlHistory, pushSqlHistory, type SqlHistoryItem } from '../composables/sqlHistory'
import { useSettingsStore } from '../stores/settings'
import type { DbEntry } from '../types'

const props = defineProps<{ serviceId: string; port: number }>()

// ---- 危险区：重置 root 密码（MySQL/MariaDB）----
// WIN-DBRESET：重置流程基于 brew services（mac 专属），Windows 隐藏避免危险操作中途失败
const settingsStore = useSettingsStore()
const isWin = computed(() => settingsStore.appInfo?.os === 'windows')
const isMysqlFamily = ['mysql', 'mariadb'].includes(props.serviceId)
const isMysqlFamilyRef = computed(() => ['mysql', 'mariadb'].includes(props.serviceId))

// 连接串快捷复制（F18）：密码用占位，不落真实凭据
const connStr = computed(() => {
  const p = props.port
  if (props.serviceId === 'sqlite') return ''
  if (isMysqlFamilyRef.value) return `mysql://root:<password>@127.0.0.1:${p}/`
  if (props.serviceId === 'postgresql') return `postgresql://postgres:<password>@127.0.0.1:${p}/postgres`
  return ''
})

// ---- 连接健康探测（M8）：mysqladmin/pg_isready 单击探测 ----
interface DbHealth {
  ok: boolean
  detail: string
  latencyMs: number
}
const health = ref<DbHealth | null>(null)
const healthBusy = ref(false)
async function loadHealth() {
  healthBusy.value = true
  try {
    health.value = await invoke<DbHealth>('db_health', { serviceId: props.serviceId, port: props.port })
  } catch (e) {
    health.value = { ok: false, detail: errText(e), latencyMs: 0 }
  } finally {
    healthBusy.value = false
  }
}

const resetOpen = ref(false)
const resetPwd = ref('')
const resetPwd2 = ref('')
const resetBusy = ref(false)
async function resetRoot() {
  if (resetPwd.value !== resetPwd2.value) {
    toasts.error(t('db.resetMismatch'))
    return
  }
  if (!(await confirmDialog(t('db.resetConfirm1', { service: props.serviceId })))) return
  if (!(await confirmDialog(t('db.resetConfirm2')))) return
  resetBusy.value = true
  try {
    const msg = await invoke<string>('db_reset_root_password', {
      serviceId: props.serviceId,
      newPassword: resetPwd.value
    })
    toasts.success(t('db.resetDone'))
    resetPwd.value = ''
    resetPwd2.value = ''
    resetOpen.value = false
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    resetBusy.value = false
  }
}

const toasts = useToastStore()
const { copy } = useCopy()
const dbs = ref<DbEntry[]>([])
const newName = ref('')
const loading = ref(false)
const busy = ref(false)

const NAME_RULE = /^[A-Za-z_][A-Za-z0-9_-]{0,63}$/

async function load() {
  loading.value = true
  try {
    dbs.value = await invoke<DbEntry[]>('db_list', { serviceId: props.serviceId, port: props.port })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

async function create() {
  const name = newName.value.trim()
  if (!name) return
  if (!NAME_RULE.test(name)) {
    toasts.error(t('db.nameRule'))
    return
  }
  busy.value = true
  try {
    const r = await invoke<{ ok: boolean; message: string }>('db_create', {
      serviceId: props.serviceId,
      port: props.port,
      name
    })
    toasts.success(r.message)
    newName.value = ''
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

async function del(name: string) {
  if (!(await confirmDialog(t('db.dropConfirm', { name })))) return
  busy.value = true
  try {
    const r = await invoke<{ ok: boolean; message: string }>('db_drop', {
      serviceId: props.serviceId,
      port: props.port,
      name
    })
    toasts.success(r.message)
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

// 一键备份：save 对话框选落盘路径 → mysqldump/pg_dump 导出，成功后可直达 Finder
async function backup(name: string) {
  const ts = new Date().toISOString().slice(0, 16).replace(/[-:T]/g, '')
  const dest = await saveFileDialog(`${name}-${ts}.sql`, [{ name: 'SQL', extensions: ['sql'] }])
  if (!dest) return
  busy.value = true
  try {
    const msg = await invoke<string>('db_backup', {
      serviceId: props.serviceId,
      port: props.port,
      name,
      dest
    })
    toasts.push(t('db.backupDone', { msg: msg || dest }), 'success', {
      label: t('db.reveal'),
      run: async () => { await invoke<void>("reveal_path", { path: dest }).catch(() => {}) }
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

onMounted(load)
onMounted(loadHealth)

// ---- 表浏览（MySQL/MariaDB 只读）----
interface TableRows {
  columns: string[]
  rows: string[][]
}
const isMysql = ['mysql', 'mariadb'].includes(props.serviceId)
const canBrowse = ['mysql', 'mariadb', 'postgresql'].includes(props.serviceId)
const browseDb = ref('')
const browseTables = ref<string[]>([])

// 行过滤（K7）：客户端关键字过滤当前页行
const rowQuery = ref('')
const filteredRows = computed(() => {
  const q = rowQuery.value.trim().toLowerCase()
  if (!q) return rowsData.value.rows
  return rowsData.value.rows.filter((r) => r.some((c) => String(c).toLowerCase().includes(q)))
})

// 表名过滤（H17）：表多时快速定位
const tableQuery = ref('')
const filteredTables = computed(() => {
  const q = tableQuery.value.trim().toLowerCase()
  if (!q) return browseTables.value
  return browseTables.value.filter((tb) => tb.toLowerCase().includes(q))
})
const activeTable = ref('')
const rowsData = ref<TableRows>({ columns: [], rows: [] })

// M128：行过滤（后端 WHERE 全列 LIKE，变更后回第 1 页重查）
const rowFilter = ref('')
let rowFilterTimer: number | undefined
watch(rowFilter, () => {
  if (rowFilterTimer) window.clearTimeout(rowFilterTimer)
  rowFilterTimer = window.setTimeout(() => {
    page.value = 0
    loadRows()
  }, 400)
})
const schema = ref<[string, string, boolean, boolean][]>([])
const rowCount = ref(0)
const page = ref(0)
// 每页行数（J14）：可选 20/50/100
const pageSizeOptions = [20, 50, 100]
const pageSize = ref(50)
const browseLoading = ref(false)

async function openBrowse(name: string) {
  browseDb.value = name
  activeTable.value = ''
  browseLoading.value = true
  try {
    browseTables.value = await invoke<string[]>('db_tables', {
      serviceId: props.serviceId, port: props.port, name
    })
  } catch (e) {
    toasts.error(errText(e))
    browseTables.value = []
  } finally {
    browseLoading.value = false
  }
}

async function selectTable(name: string) {
  activeTable.value = name
  page.value = 0
  rowFilter.value = ''
  schema.value = []
  await loadRows()
}

async function loadRows() {
  if (!browseDb.value || !activeTable.value) return
  browseLoading.value = true
  try {
    const [rows, n, sch] = await Promise.all([
      invoke<TableRows>('db_table_rows', {
        serviceId: props.serviceId, port: props.port, name: browseDb.value,
        table: activeTable.value, limit: pageSize.value, offset: page.value * pageSize.value,
        filter: rowFilter.value.trim() || undefined
      }),
      invoke<number>('db_table_count', {
        serviceId: props.serviceId, port: props.port, name: browseDb.value, table: activeTable.value,
        filter: rowFilter.value.trim() || undefined
      }),
      schema.value.length
        ? Promise.resolve(schema.value)
        : invoke<[string, string, boolean, boolean][]>('db_table_schema', {
            serviceId: props.serviceId, port: props.port, name: browseDb.value, table: activeTable.value
          })
    ])
    rowsData.value = rows
    rowCount.value = n
    schema.value = sch
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    browseLoading.value = false
  }
}

const totalPages = () => Math.max(1, Math.ceil(rowCount.value / pageSize.value))

// ---- 只读 SQL 查询执行器（SELECT/SHOW/DESCRIBE/EXPLAIN 白名单，后端校验）----
const sqlOpen = ref(false)
const sqlText = ref('')
const sqlResult = ref<TableRows | null>(null)
const sqlRunning = ref(false)
const sqlHistory = ref<SqlHistoryItem[]>([])
onMounted(() => {
  sqlHistory.value = loadSqlHistory()
})
async function runSql() {
  if (!browseDb.value || !sqlText.value.trim()) return
  sqlRunning.value = true
  try {
    sqlResult.value = await invoke<TableRows>('db_query', {
      serviceId: props.serviceId, port: props.port, name: browseDb.value, sql: sqlText.value
    })
    pushSqlHistory(sqlText.value, `${props.serviceId}:${browseDb.value}`)
    sqlHistory.value = loadSqlHistory()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    sqlRunning.value = false
  }
}

async function copyCsv(columns: string[], rows: string[][]) {
  const csv = toCsv(columns, rows)
  try {
    await navigator.clipboard.writeText(csv)
    toasts.success(t('common.copied'))
  } catch {
    await invoke('copy_text', { text: csv })
    toasts.success(t('common.copied'))
  }
}

// M101：分页跳页
const pageJump = ref(1)
function jumpPage() {
  const target = Math.min(Math.max(1, Math.round(pageJump.value || 1)), totalPages()) - 1
  if (target !== page.value && !browseLoading.value) {
    page.value = target
    loadRows()
  }
}

// M71：表数据（当前分页）落盘导出 CSV/JSON → reports/ + reveal
async function exportRows(ext: 'csv' | 'json') {
  if (!rowsData.value.rows.length) return
  const content =
    ext === 'csv'
      ? toCsv(rowsData.value.columns, rowsData.value.rows)
      : JSON.stringify({ columns: rowsData.value.columns, rows: rowsData.value.rows }, null, 2)
  try {
    const p = await invoke<string>('db_table_rows_export', { content, ext })
    toasts.success(`${t('db.exported')}: ${p.split('/').pop()}`)
    await invoke('reveal_path', { path: p }).catch(() => {})
  } catch (e) {
    toasts.error(errText(e))
  }
}
</script>

<template>
  <div class="dbman">
    
  <div v-if="connStr" style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
    <span class="mono muted" style="font-size: 11px">{{ connStr }}</span>
    <button class="btn sm" @click="copy(connStr); toasts.success(t('db.connCopied'))">{{ t('db.copyConn') }}</button>
  </div>

  <div v-if="health" style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
    <span class="tag" :class="health.ok ? 'ok' : 'err'" style="font-size: 11px">
      {{ health.ok ? '●' : '○' }} {{ t('db.health') }}<template v-if="health.ok"> · {{ health.latencyMs }}ms</template>
    </span>
    <span class="mono muted" style="font-size: 11px">{{ health.detail }}</span>
    <button class="btn sm" :disabled="healthBusy" @click="loadHealth">
      <span v-if="healthBusy" class="spin"></span>{{ t('db.healthRetry') }}
    </button>
  </div>
<div class="db-toolbar">
      <input
        class="input mono"
        v-model="newName"
        :placeholder="t('db.createPh')"
        style="flex: 1; max-width: 280px"
        @keyup.enter="create"
      />
      <button class="btn sm primary" :disabled="busy || !newName.trim()" @click="create">
        {{ t('db.create') }}
      </button>
      <span class="spacer" style="flex: 1"></span>
      <button class="btn sm" :disabled="loading" @click="load">
        <span v-if="loading" class="spin"></span>{{ t('common.refresh') }}
      </button>
    </div>
    <div class="muted" style="font-size: 11.5px">{{ t('db.nameRule') }}</div>

    <!-- 表浏览视图 -->
    <template v-if="browseDb">
      <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
        <button class="btn sm" @click="browseDb = ''">← {{ t('db.backToList') }}</button>
        <span class="mono" style="font-size: 12.5px; font-weight: 600">{{ browseDb }}</span>
        <span class="muted" style="font-size: 11.5px">{{ t('db.readonlyHint') }}</span>
      </div>
      <input
        v-if="browseTables.length > 8"
        v-model="tableQuery"
        class="input"
        :placeholder="t('db.tablesSearch')"
        style="width: 200px; margin-bottom: 8px"
      />
      <div v-if="browseTables.length" style="display: flex; gap: 6px; flex-wrap: wrap">
        <button
          v-for="tb in filteredTables" :key="tb"
          class="btn sm"
          :class="{ primary: tb === activeTable }"
          @click="selectTable(tb)"
        >{{ tb }}</button>
      </div>
      <div v-else-if="!browseLoading" class="empty" style="padding: 14px 0">{{ t('db.noTables') }}</div>

      <template v-if="activeTable">
        <div class="muted" style="font-size: 11.5px">
          {{ activeTable }} · {{ rowCount.toLocaleString() }} {{ t('db.rowsUnit') }}
          <span v-if="browseLoading"><span class="spin"></span></span>
          <span style="margin-left: auto"></span>
          <input
            v-model="rowFilter"
            class="input"
            :placeholder="t('db.rowFilterPh')"
            style="width: 170px; font-size: 11.5px; padding: 3px 8px"
          />
          <button
            v-if="rowsData.rows.length"
            class="btn sm"
            @click="copyCsv(rowsData.columns, rowsData.rows)"
          >📋 {{ t('common.copyCsv') }}</button>
          <button
            v-if="rowsData.rows.length"
            class="btn sm"
            :title="t('db.rowsExportHint')"
            @click="exportRows('csv')"
          >⬇ {{ t('db.exportCsv') }}</button>
          <button
            v-if="rowsData.rows.length"
            class="btn sm"
            :title="t('db.rowsExportHint')"
            @click="exportRows('json')"
          >⬇ {{ t('db.exportJson') }}</button>
        </div>
        <input
          v-if="rowsData.rows.length"
          v-model="rowQuery"
          class="input"
          :placeholder="t('db.rowsSearch')"
          style="width: 200px; margin-bottom: 8px"
        />
        <!-- 表结构 chips（与 SQLite 查看器同风格） -->
        <div v-if="schema.length" style="display: flex; gap: 6px; flex-wrap: wrap">
          <span
            v-for="c in schema" :key="c[0]"
            class="mono"
            style="font-size: 11.5px; padding: 3px 9px; border: 1px solid var(--border-soft); border-radius: 7px"
          >
            {{ c[0] }} <span class="muted">{{ c[1] || 'ANY' }}</span>
            <span v-if="c[3]" style="color: var(--accent)"> 🔑</span>
            <span v-else-if="c[2]" class="muted"> •</span>
          </span>
        </div>
        <div v-if="rowsData.columns.length" style="overflow-x: auto; border: 1px solid var(--border-soft); border-radius: 10px">
          <table class="table">
            <thead>
              <tr>
                <th v-for="c in rowsData.columns" :key="c">{{ c }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(r, i) in filteredRows" :key="i">
                <td v-for="(cell, j) in r" :key="j" class="mono" style="font-size: 11.5px; max-width: 280px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap" :title="cell">
                  {{ cell === 'NULL' ? '' : cell }}
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <div v-else-if="!browseLoading" class="empty" style="padding: 12px 0">{{ t('db.tableEmpty') }}</div>
        <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 6px">
          <span class="muted" style="font-size: 11.5px">{{ t('db.pageSize') }}</span>
          <select
            class="input"
            style="width: 90px"
            :value="pageSize"
            @change="pageSize = Number(($event.target as HTMLSelectElement).value); page = 0; loadRows()"
          >
            <option v-for="o in pageSizeOptions" :key="o" :value="o">{{ o }}</option>
          </select>
        </div>
        <div v-if="rowCount > pageSize" style="display: flex; gap: 8px; align-items: center">
          <button class="btn sm" :disabled="page === 0 || browseLoading" @click="page--; loadRows()">←</button>
          <span class="muted" style="font-size: 12px">{{ page + 1 }} / {{ totalPages() }}</span>
          <input
            type="number"
            min="1"
            :max="totalPages()"
            v-model.number="pageJump"
            style="width: 58px; font-size: 11px; padding: 2px 6px"
            :title="t('db.pageJump')"
            @keyup.enter="jumpPage"
          />
          <button class="btn sm" :disabled="page + 1 >= totalPages() || browseLoading" @click="page++; loadRows()">→</button>
        </div>
      </template>

      <!-- 只读 SQL 查询 -->
      <div style="border-top: 1px dashed var(--border); padding-top: 10px; margin-top: 4px">
        <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
          <button class="btn sm" @click="sqlOpen = !sqlOpen">{{ sqlOpen ? '▾' : '▸' }} {{ t('db.sqlTitle') }}</button>
          <span class="muted" style="font-size: 11px">{{ t('db.sqlHint') }}</span>
        </div>
        <template v-if="sqlOpen">
          <textarea
            v-model="sqlText"
            class="input mono"
            rows="3"
            style="width: 100%; margin-top: 8px; font-size: 12px; resize: vertical"
            :placeholder="t('db.sqlPh')"
          ></textarea>
          <div style="display: flex; gap: 8px; margin-top: 8px; align-items: center">
            <button class="btn sm primary" :disabled="sqlRunning || !sqlText.trim()" @click="runSql">
              <span v-if="sqlRunning" class="spin"></span>{{ t('db.run') }}
            </button>
            <button v-if="sqlResult && sqlResult.rows.length" class="btn sm" @click="copyCsv(sqlResult.columns, sqlResult.rows)">
              📋 {{ t('common.copyCsv') }}
            </button>
            <select
              v-if="sqlHistory.length"
              class="input"
              style="width: auto; font-size: 11.5px; padding: 2px 6px; max-width: 200px"
              @change="sqlText = ($event.target as HTMLSelectElement).value; ($event.target as HTMLSelectElement).selectedIndex = 0"
            >
              <option value="">🕘 {{ t('db.sqlHistory') }} ({{ sqlHistory.length }})</option>
              <option v-for="(h, i) in sqlHistory" :key="i" :value="h.sql">{{ h.sql.slice(0, 40) }}（{{ h.target }}）</option>
            </select>
            <span v-if="sqlResult" class="muted" style="font-size: 11px">{{ sqlResult.rows.length }} {{ t('db.rowsUnit') }}</span>
          </div>
          <div v-if="sqlResult" style="overflow-x: auto; border: 1px solid var(--border-soft); border-radius: 10px; margin-top: 8px">
            <table class="table">
              <thead>
                <tr><th v-for="c in sqlResult.columns" :key="c">{{ c }}</th></tr>
              </thead>
              <tbody>
                <tr v-for="(r, i) in sqlResult.rows" :key="i">
                  <td v-for="(cell, j) in r" :key="j" class="mono" style="font-size: 11.5px; max-width: 280px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap" :title="cell">{{ cell }}</td>
                </tr>
              </tbody>
            </table>
          </div>
        </template>
      </div>
    </template>

    <!-- 库列表（浏览模式下隐藏） -->
    <div v-else-if="dbs.length" class="db-list">
      <div v-for="d in dbs" :key="d.name" class="db-row">
        <span
          class="mono db-name"
          :style="canBrowse ? 'cursor: pointer; text-decoration: underline dotted rgba(128,128,128,0.4); text-underline-offset: 3px' : ''"
          :title="canBrowse ? t('db.browseHint') : ''"
          @click="canBrowse && openBrowse(d.name)"
        >{{ d.name }}</span>
        <span v-if="d.system" class="tag" style="font-size: 9.5px">{{ t('db.system') }}</span>
        <span class="spacer" style="flex: 1"></span>
        <button v-if="canBrowse" class="btn sm" @click="openBrowse(d.name)">{{ t('db.browse') }}</button>
        <button class="btn sm" :disabled="busy" @click="backup(d.name)" :title="t('db.backupTitle')">
          {{ t('db.backup') }}
        </button>
        <button v-if="!d.system" class="btn sm danger" :disabled="busy" @click="del(d.name)">
          {{ t('common.delete') }}
        </button>
      </div>
    </div>
    <div v-else class="empty" style="padding: 20px 0">
      {{ loading ? t('common.loading') : t('db.none') }}
    </div>
    <div v-if="dbs.length" class="muted" style="font-size: 11px">{{ dbs.length }} 个数据库</div>

    <!-- 危险区 -->
    <div v-if="isMysqlFamily && !isWin" style="margin-top: 12px; border-top: 1px dashed var(--border); padding-top: 10px">
      <div style="display: flex; align-items: center; gap: 10px; flex-wrap: wrap">
        <span class="tag warn">⚠ {{ t('db.resetZone') }}</span>
        <span style="flex: 1"></span>
        <button class="btn sm danger" @click="resetOpen = !resetOpen">{{ resetOpen ? '—' : t('db.resetBtn') }}</button>
      </div>
      <template v-if="resetOpen">
        <p class="muted" style="font-size: 11.5px; margin: 8px 0">{{ t('db.resetHint') }}</p>
        <div style="display: flex; gap: 8px; flex-wrap: wrap; align-items: center">
          <input class="input mono" type="password" v-model="resetPwd" :placeholder="t('db.resetNew')" style="width: 160px" />
          <input class="input mono" type="password" v-model="resetPwd2" :placeholder="t('db.resetNew') + ' (2)'" style="width: 160px" />
          <button class="btn sm danger" :disabled="resetBusy" @click="resetRoot">
            <span v-if="resetBusy" class="spin"></span>{{ t('db.resetBtn') }}
          </button>
        </div>
      </template>
    </div>
  </div>
</template>

<style scoped>
.dbman {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.db-toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
}
.db-list {
  border: 1px solid var(--border-soft);
  border-radius: 10px;
  max-height: 380px;
  overflow-y: auto;
}
.db-row {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 12px;
  border-bottom: 1px solid var(--border-soft);
  font-size: 12.5px;
}
.db-row:last-child {
  border-bottom: none;
}
.db-name {
  font-weight: 600;
}
</style>
