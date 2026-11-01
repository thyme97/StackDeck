<script setup lang="ts">
// MongoDB 浏览器（B3，只读）：库 → 集合 → 文档表格 + 分页（mongosh 后端）
import { onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'
import { useCopy } from '../composables/useCopy'
import EmptyState from '../components/EmptyState.vue'

const toasts = useToastStore()
const { copy } = useCopy()

const props = defineProps<{ initialPort?: number }>()
const port = ref(props.initialPort ?? 27017)
const databases = ref<string[]>([])
const collections = ref<string[]>([])
const selectedDb = ref('')
const selectedColl = ref('')
const columns = ref<string[]>([])
const rows = ref<string[][]>([])
const totalCount = ref<number | null>(null)
const page = ref(0)
const pageSize = 20
const loading = ref(false)
const collLoading = ref(false)

async function loadDbs() {
  loading.value = true
  try {
    databases.value = await invoke<string[]>('mongo_dbs', { port: port.value })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

async function pickDb(name: string) {
  selectedDb.value = name
  selectedColl.value = ''
  columns.value = []
  rows.value = []
  totalCount.value = null
  collLoading.value = true
  try {
    collections.value = await invoke<string[]>('mongo_collections', {
      port: port.value,
      name
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    collLoading.value = false
  }
}

async function loadDocs(coll: string, p = 0) {
  selectedColl.value = coll
  page.value = p
  loading.value = true
  try {
    const table = await invoke<{ columns: string[]; rows: string[][] }>('mongo_docs', {
      port: port.value,
      name: selectedDb.value,
      collection: coll,
      limit: pageSize,
      offset: p * pageSize
    })
    columns.value = table.columns
    rows.value = table.rows
    totalCount.value = await invoke<number>('mongo_count', {
      port: port.value,
      name: selectedDb.value,
      collection: coll
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

function pickColl(coll: string) {
  void loadDocs(coll, 0)
}

const totalPages = () => (totalCount.value === null ? 1 : Math.max(1, Math.ceil(totalCount.value / pageSize)))

onMounted(loadDbs)
</script>

<template>
  <div class="mongo-browser">
    <!-- 顶部：连接串 + 刷新 -->
    <div class="mb-toolbar">
      <span class="mb-conn mono">mongodb://127.0.0.1:{{ port }}</span>
      <span class="tag warn" style="font-size: 10px">{{ t('mongo.readonly') }}</span>
      <span style="flex: 1"></span>
      <button class="btn sm" :disabled="loading" @click="loadDbs()">
        <span v-if="loading" class="spin"></span>
        {{ t('common.refresh') }}
      </button>
    </div>

    <!-- 库 chips -->
    <div class="mb-row">
      <span class="mb-label">{{ t('mongo.databases') }}</span>
      <div class="mb-chips">
        <button
          v-for="d in databases"
          :key="d"
          class="chip mono"
          :class="{ on: selectedDb === d }"
          @click="pickDb(d)"
        >
          {{ d }}
        </button>
        <span v-if="!databases.length && !loading" class="muted" style="font-size: 11px">{{ t('mongo.noDatabases') }}</span>
      </div>
    </div>

    <!-- 集合 chips -->
    <template v-if="selectedDb">
      <div class="mb-row">
        <span class="mb-label">{{ t('mongo.collections') }}</span>
        <div class="mb-chips">
          <span v-if="collLoading" class="spin"></span>
          <button
            v-for="c in collections"
            :key="c"
            class="chip mono"
            :class="{ on: selectedColl === c }"
            @click="pickColl(c)"
          >
            {{ c }}
          </button>
          <span v-if="!collections.length && !collLoading" class="muted" style="font-size: 11px">{{ t('mongo.noCollections') }}</span>
        </div>
      </div>

      <!-- 文档表 -->
      <template v-if="selectedColl">
        <div class="mb-dochead">
          <span class="mono" style="font-size: 12px; font-weight: 600">{{ selectedDb }}.{{ selectedColl }}</span>
          <span v-if="totalCount !== null" class="tag" style="font-size: 10px">{{ t('mongo.docCount', { n: totalCount }) }}</span>
          <span style="flex: 1"></span>
          <button class="btn sm" :disabled="page <= 0" @click="loadDocs(selectedColl, page - 1)">←</button>
          <span class="muted mono" style="font-size: 11px">{{ page + 1 }} / {{ totalPages() }}</span>
          <button class="btn sm" :disabled="page >= totalPages() - 1" @click="loadDocs(selectedColl, page + 1)">→</button>
        </div>
        <div v-if="rows.length" class="mb-tablewrap">
          <table class="mb-table mono">
            <thead>
              <tr>
                <th v-for="c in columns" :key="c">{{ c }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="(r, i) in rows" :key="i">
                <td v-for="(cell, j) in r" :key="j" :title="cell" @click="copy(cell)">
                  {{ cell.length > 80 ? cell.slice(0, 80) + '…' : cell }}
                </td>
              </tr>
            </tbody>
          </table>
        </div>
        <EmptyState v-else kind="key" :title="loading ? t('common.loading') : t('mongo.noDocs')" />
      </template>
      <div v-else class="empty" style="min-height: 140px; display: flex; align-items: center; justify-content: center">
        {{ t('mongo.selectCollection') }}
      </div>
    </template>
    <div v-else class="empty" style="min-height: 140px; display: flex; align-items: center; justify-content: center">
      {{ t('mongo.selectDatabase') }}
    </div>
  </div>
</template>

<style scoped>
.mongo-browser {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.mb-toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
}
.mb-conn {
  font-size: 12px;
  color: var(--text-3);
  padding: 0 4px;
}
.mb-row {
  display: flex;
  gap: 10px;
  align-items: baseline;
}
.mb-label {
  font-size: 11px;
  color: var(--text-3);
  min-width: 52px;
  flex-shrink: 0;
}
.mb-chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
  align-items: center;
}
.chip {
  border: 1px solid var(--line);
  background: var(--bg-1);
  color: var(--text-2);
  border-radius: 999px;
  padding: 3px 12px;
  font-size: 11px;
  cursor: pointer;
  transition: all var(--dur-fast) var(--ease-out);
}
.chip:hover {
  border-color: var(--accent);
  color: var(--text-1);
}
.chip.on {
  background: var(--accent-soft, color-mix(in srgb, var(--accent) 14%, transparent));
  border-color: var(--accent);
  color: var(--accent);
}
.mb-dochead {
  display: flex;
  align-items: center;
  gap: 8px;
  flex-wrap: wrap;
}
.mb-tablewrap {
  border: 1px solid var(--line);
  border-radius: 10px;
  overflow: auto;
  max-height: 420px;
  background: var(--bg-1);
}
.mb-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11px;
}
.mb-table th {
  position: sticky;
  top: 0;
  background: var(--bg-2);
  color: var(--text-3);
  text-align: left;
  padding: 6px 10px;
  border-bottom: 1px solid var(--line);
  white-space: nowrap;
  font-weight: 600;
}
.mb-table td {
  padding: 6px 10px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
  max-width: 260px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: copy;
}
.mb-table tbody tr:hover {
  background: var(--bg-2);
}
</style>
