<script setup lang="ts">
// S3 对象浏览器（B2，只读）：桶 → 对象键分页（ListObjectsV2）+ 预签名 URL 复制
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
const port = ref(props.initialPort ?? 9000)
const access = ref(localStorage.getItem('s3Access') ?? 'minioadmin')
const secret = ref(localStorage.getItem('s3Secret') ?? 'minioadmin')
const buckets = ref<string[]>([])
const selectedBucket = ref('')
const prefix = ref('')
const items = ref<S3Item[]>([])
const truncated = ref(false)
const nextToken = ref('')
const loading = ref(false)

interface S3Item {
  key: string
  size: number
  last_modified: string
}

function saveCreds() {
  localStorage.setItem('s3Access', access.value)
  localStorage.setItem('s3Secret', secret.value)
}

async function loadBuckets() {
  loading.value = true
  try {
    saveCreds()
    buckets.value = await invoke<string[]>('s3_buckets', {
      port: port.value,
      access: access.value,
      secret: secret.value
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

async function pickBucket(name: string) {
  selectedBucket.value = name
  await loadObjects('')
}

async function loadObjects(token: string) {
  if (!selectedBucket.value) return
  loading.value = true
  try {
    const page = await invoke<{ items: S3Item[]; truncated: boolean; next_token: string | null }>(
      's3_objects',
      {
        port: port.value,
        access: access.value,
        secret: secret.value,
        bucket: selectedBucket.value,
        prefix: prefix.value,
        token,
        maxKeys: 50
      }
    )
    if (token) items.value = [...items.value, ...page.items]
    else items.value = page.items
    truncated.value = page.truncated
    nextToken.value = page.next_token ?? ''
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

async function copyPresigned(key: string) {
  try {
    const url = await invoke<string>('s3_presign', {
      port: port.value,
      access: access.value,
      secret: secret.value,
      bucket: selectedBucket.value,
      key,
      expires: 3600
    })
    await copy(url)
    toasts.success(t('s3.presignedCopied'))
  } catch (e) {
    toasts.error(errText(e))
  }
}

function fmtSize(n: number) {
  if (n < 1024) return `${n} B`
  if (n < 1048576) return `${(n / 1024).toFixed(1)} KB`
  if (n < 1073741824) return `${(n / 1048576).toFixed(1)} MB`
  return `${(n / 1073741824).toFixed(2)} GB`
}

onMounted(loadBuckets)
</script>

<template>
  <div class="s3-browser">
    <!-- 顶部：endpoint + 凭据 -->
    <div class="sb-toolbar">
      <span class="sb-conn mono">http://127.0.0.1:{{ port }}</span>
      <span class="tag warn" style="font-size: 10px">{{ t('s3.readonly') }}</span>
      <input
        class="input mono"
        v-model="access"
        :placeholder="t('s3.accessKey')"
        style="width: 120px; font-size: 11px"
      />
      <input
        class="input mono"
        v-model="secret"
        type="password"
        :placeholder="t('s3.secretKey')"
        style="width: 140px; font-size: 11px"
      />
      <button class="btn sm primary" :disabled="loading" @click="loadBuckets()">
        <span v-if="loading" class="spin"></span>
        {{ t('common.refresh') }}
      </button>
    </div>

    <!-- 桶 chips -->
    <div class="sb-row">
      <span class="sb-label">{{ t('s3.buckets') }}</span>
      <div class="sb-chips">
        <button
          v-for="b in buckets"
          :key="b"
          class="chip mono"
          :class="{ on: selectedBucket === b }"
          @click="pickBucket(b)"
        >
          {{ b }}
        </button>
        <span v-if="!buckets.length && !loading" class="muted" style="font-size: 11px">{{ t('s3.noBuckets') }}</span>
      </div>
    </div>

    <!-- 前缀过滤 + 对象表 -->
    <template v-if="selectedBucket">
      <div class="sb-row">
        <span class="sb-label">{{ t('s3.prefix') }}</span>
        <input class="input mono" v-model="prefix" placeholder="dir/" style="flex: 1; font-size: 12px" @keyup.enter="loadObjects('')" />
        <button class="btn sm" :disabled="loading" @click="loadObjects('')">{{ t('common.search') }}</button>
      </div>

      <div v-if="items.length" class="sb-tablewrap">
        <table class="sb-table mono">
          <thead>
            <tr>
              <th>{{ t('s3.key') }}</th>
              <th style="width: 90px">{{ t('s3.size') }}</th>
              <th style="width: 170px">{{ t('s3.modified') }}</th>
              <th style="width: 60px"></th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="o in items" :key="o.key">
              <td :title="o.key">{{ o.key.length > 60 ? o.key.slice(0, 60) + '…' : o.key }}</td>
              <td>{{ fmtSize(o.size) }}</td>
              <td class="muted">{{ o.last_modified.replace('T', ' ').slice(0, 19) }}</td>
              <td>
                <button class="sb-linkbtn" :title="t('s3.presign')" @click="copyPresigned(o.key)">🔗</button>
              </td>
            </tr>
          </tbody>
        </table>
      </div>
      <EmptyState v-else kind="key" :title="loading ? t('common.loading') : t('s3.noObjects')" />

      <div v-if="truncated && nextToken" style="text-align: center">
        <button class="btn sm" :disabled="loading" @click="loadObjects(nextToken)">
          {{ t('s3.loadMore') }}
        </button>
      </div>
    </template>
    <div v-else class="empty" style="min-height: 140px; display: flex; align-items: center; justify-content: center">
      {{ t('s3.selectBucket') }}
    </div>
  </div>
</template>

<style scoped>
.s3-browser {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.sb-toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
  flex-wrap: wrap;
}
.sb-conn {
  font-size: 12px;
  color: var(--text-3);
  padding: 0 4px;
}
.sb-row {
  display: flex;
  gap: 10px;
  align-items: baseline;
}
.sb-label {
  font-size: 11px;
  color: var(--text-3);
  min-width: 52px;
  flex-shrink: 0;
}
.sb-chips {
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
.sb-tablewrap {
  border: 1px solid var(--line);
  border-radius: 10px;
  overflow: auto;
  max-height: 420px;
  background: var(--bg-1);
}
.sb-table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11px;
}
.sb-table th {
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
.sb-table td {
  padding: 6px 10px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
  max-width: 320px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.sb-table tbody tr:hover {
  background: var(--bg-2);
}
.sb-linkbtn {
  border: none;
  background: transparent;
  cursor: pointer;
  font-size: 12px;
  opacity: 0.5;
  transition: opacity var(--dur-fast) var(--ease-out);
}
.sb-table tbody tr:hover .sb-linkbtn {
  opacity: 1;
}
</style>
