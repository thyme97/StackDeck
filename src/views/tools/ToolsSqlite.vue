<script setup lang="ts">
// SQLite 查看器（FlyEnv/Laragon DB 管理）：只读浏览 —— 表列表 / 行预览 / 表结构。
// 后端走系统自带 /usr/bin/sqlite3 的 mode=ro 只读模式 + 表名白名单，双重只读守护。
import { ref } from 'vue'
import { invoke } from '../../api/client'
import { pickFile, saveFileDialog } from '../../api/dialog'
import { loadSqlHistory, pushSqlHistory, type SqlHistoryItem } from '../../composables/sqlHistory'
import { useToastStore } from '../../stores/services'
import { errText, toCsv } from '../../utils'
import { t } from '../../i18n'

const toasts = useToastStore()

const dbPath = ref('')
const pathInput = ref('')
const tables = ref<string[]>([])
const activeTable = ref('')
const rows = ref<Record<string, unknown>[]>([])
const schema = ref<[string, string, boolean, boolean][]>([])
const rowCount = ref(0)
const page = ref(0)
const pageSize = 50
const loading = ref(false)

async function loadTables(path: string) {
  tables.value = await invoke<string[]>('sqlite_list_tables', { path })
  if (!tables.value.length) {
    activeTable.value = ''
    rows.value = []
    schema.value = []
    rowCount.value = 0
    return
  }
  await selectTable(tables.value[0])
}

async function openDb(path: string) {
  dbPath.value = path
  loading.value = true
  try {
    await loadTables(path)
  } catch (e) {
    toasts.error(errText(e))
    tables.value = []
  } finally {
    loading.value = false
  }
}

async function chooseDb() {
  const p = await pickFile()
  if (p) await openDb(p)
}

// 一键备份：.backup 在线一致性快照，成功后可直达 Finder
async function backupDb() {
  if (!dbPath.value) return
  const base = (dbPath.value.split('/').pop() || 'db').replace(/\.(db|sqlite3?|db-wal|db-shm)$/i, '')
  const ts = new Date().toISOString().slice(0, 16).replace(/[-:T]/g, '')
  const dest = await saveFileDialog(`${base}-${ts}.db`, [{ name: 'SQLite', extensions: ['db', 'sqlite', 'sqlite3'] }])
  if (!dest) return
  try {
    const msg = await invoke<string>('sqlite_backup', { path: dbPath.value, dest })
    toasts.push(t('db.backupDone', { msg: msg || dest }), 'success', {
      label: t('db.reveal'),
      run: async () => { await invoke<void>("reveal_path", { path: dest }).catch(() => {}) }
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function openTyped() {
  const p = pathInput.value.trim()
  if (p) await openDb(p)
}

// 拖入 .db/.sqlite 文件
function onDrop(e: DragEvent) {
  const f = e.dataTransfer?.files?.[0]
  if (!f) return
  e.preventDefault()
  const path = (f as unknown as { path?: string }).path
  if (path) {
    openDb(path).catch(() => {})
    toasts.success(t('tools.dropped') + ': ' + f.name)
  }
}

// ---- 只读 SQL 查询执行器（-csv -header 保列序，mode=ro 只读打开）----
interface SqlRows {
  columns: string[]
  rows: string[][]
}
const sqlText = ref('')
const sqlResult = ref<SqlRows | null>(null)
const sqlRunning = ref(false)
const sqlHistory = ref<SqlHistoryItem[]>([])
sqlHistory.value = loadSqlHistory()
async function runSql() {
  if (!dbPath.value || !sqlText.value.trim()) return
  sqlRunning.value = true
  try {
    sqlResult.value = await invoke<SqlRows>('sqlite_query', {
      path: dbPath.value, sql: sqlText.value
    })
    pushSqlHistory(sqlText.value, dbPath.value)
    sqlHistory.value = loadSqlHistory()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    sqlRunning.value = false
  }
}

async function selectTable(name: string) {
  activeTable.value = name
  page.value = 0
  loading.value = true
  try {
    const [s, n] = await Promise.all([
      invoke<[string, string, boolean, boolean][]>('sqlite_table_schema', { path: dbPath.value, table: name }),
      invoke<number>('sqlite_table_count', { path: dbPath.value, table: name })
    ])
    schema.value = s
    rowCount.value = n
    rows.value = await invoke<Record<string, unknown>[]>('sqlite_preview_rows', {
      path: dbPath.value, table: name, limit: pageSize, offset: 0
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

async function gotoPage(p: number) {
  if (!activeTable.value) return
  page.value = p
  loading.value = true
  try {
    rows.value = await invoke<Record<string, unknown>[]>('sqlite_preview_rows', {
      path: dbPath.value, table: activeTable.value, limit: pageSize, offset: p * pageSize
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

const totalPages = () => Math.max(1, Math.ceil(rowCount.value / pageSize))

async function copyCsv() {
  const csv = toCsv(
    schema.value.map((c) => c[0]),
    rows.value.map((r) => schema.value.map((c) => cellText(r[c[0]])))
  )
  try {
    await navigator.clipboard.writeText(csv)
    toasts.success(t('common.copied'))
  } catch {
    await invoke('copy_text', { text: csv })
    toasts.success(t('common.copied'))
  }
}
async function copySqlCsv() {
  if (!sqlResult.value) return
  const csv = toCsv(sqlResult.value.columns, sqlResult.value.rows)
  try {
    await navigator.clipboard.writeText(csv)
    toasts.success(t('common.copied'))
  } catch {
    await invoke('copy_text', { text: csv })
    toasts.success(t('common.copied'))
  }
}
function cellText(v: unknown): string {
  if (v === null || v === undefined) return 'NULL'
  if (typeof v === 'object') return JSON.stringify(v)
  return String(v)
}
</script>

<template>
  <div class="card dropzone" @dragover.prevent @drop="onDrop">
    <div style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-bottom: 4px">
      <h3 style="margin: 0">{{ t('tools.sqlite') }}</h3>
      <span class="chip-missing" style="flex-shrink: 0">🔒 {{ t('tools.sqliteReadonly') }}</span>
    </div>
    <div style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-bottom: 12px">
      <button class="btn sm primary" @click="chooseDb">{{ t('tools.selectFile') }}</button>
      <input
        v-model="pathInput"
        class="input mono"
        style="flex: 1; min-width: 220px; font-size: 12px"
        :placeholder="t('tools.sqlitePathHint')"
        @keyup.enter="openTyped"
      />
      <button class="btn sm" :disabled="!pathInput.trim()" @click="openTyped">{{ t('common.open') }}</button>
    </div>
    <div v-if="dbPath" style="display: flex; gap: 10px; align-items: center; flex-wrap: wrap; margin-bottom: 12px">
      <span class="mono muted" style="font-size: 12px; word-break: break-all">{{ dbPath }}</span>
      <button class="btn sm" @click="backupDb">{{ t('db.backup') }}</button>
    </div>

    <!-- 只读 SQL 查询 -->
    <div v-if="dbPath" style="border-top: 1px dashed var(--border); padding-top: 10px; margin-bottom: 12px">
      <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
        <span style="font-size: 12.5px; font-weight: 600">{{ t('db.sqlTitle') }}</span>
        <span class="muted" style="font-size: 11px">{{ t('db.sqlHint') }}</span>
      </div>
      <textarea
        v-model="sqlText"
        class="input mono"
        rows="2"
        style="width: 100%; margin-top: 8px; font-size: 12px; resize: vertical"
        :placeholder="t('db.sqlPh')"
      ></textarea>
      <div style="display: flex; gap: 8px; margin-top: 8px; align-items: center">
        <button class="btn sm primary" :disabled="sqlRunning || !sqlText.trim()" @click="runSql">
          <span v-if="sqlRunning" class="spin"></span>{{ t('db.run') }}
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
        <button v-if="sqlResult && sqlResult.rows.length" class="btn sm" @click="copySqlCsv">📋 {{ t('common.copyCsv') }}</button>
        <span v-if="sqlResult" class="muted" style="font-size: 11px">{{ sqlResult.rows.length }} 行</span>
      </div>
      <div v-if="sqlResult" style="overflow-x: auto; border: 1px solid var(--border-soft); border-radius: 10px; margin-top: 8px">
        <table class="table">
          <thead>
            <tr><th v-for="c in sqlResult.columns" :key="c">{{ c }}</th></tr>
          </thead>
          <tbody>
            <tr v-for="(r, i) in sqlResult.rows" :key="i">
              <td v-for="(cell, j) in r" :key="j" class="mono" style="font-size: 11.5px; max-width: 260px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap" :title="cell">{{ cell }}</td>
            </tr>
          </tbody>
        </table>
      </div>
    </div>

    <template v-if="dbPath && tables.length">
      <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px">
        <button
          v-for="tb in tables" :key="tb"
          class="btn sm"
          :class="{ primary: tb === activeTable }"
          @click="selectTable(tb)"
        >{{ tb }}</button>
      </div>

      <div v-if="schema.length" style="margin-bottom: 12px">
        <div class="muted" style="font-size: 11.5px; margin-bottom: 6px; display: flex; align-items: center; gap: 8px">
          <span>{{ t('tools.sqliteSchema') }} · {{ rowCount.toLocaleString() }} {{ t('tools.sqliteRows') }}</span>
          <span style="flex: 1"></span>
          <button v-if="rows.length" class="btn sm" @click="copyCsv">📋 {{ t('common.copyCsv') }}</button>
        </div>
        <div style="display: flex; gap: 6px; flex-wrap: wrap">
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
      </div>

      <table v-if="rows.length" class="table">
        <thead>
          <tr>
            <th v-for="c in schema" :key="c[0]">{{ c[0] }}</th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="(r, i) in rows" :key="i">
            <td v-for="c in schema" :key="c[0]" class="mono" style="font-size: 11.5px; max-width: 260px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap" :title="cellText(r[c[0]])">
              {{ cellText(r[c[0]]) }}
            </td>
          </tr>
        </tbody>
      </table>
      <div v-else class="empty">{{ t('common.none') }}</div>

      <div v-if="rowCount > pageSize" style="display: flex; gap: 8px; align-items: center; margin-top: 10px">
        <button class="btn sm" :disabled="page === 0" @click="gotoPage(page - 1)">←</button>
        <span class="muted" style="font-size: 12px">{{ page + 1 }} / {{ totalPages() }}</span>
        <button class="btn sm" :disabled="page + 1 >= totalPages()" @click="gotoPage(page + 1)">→</button>
      </div>
    </template>
    <div v-else-if="dbPath && !loading" class="empty">{{ t('tools.sqliteNoTables') }}</div>
  </div>
</template>
