<script setup lang="ts">
// Redis 键值浏览器（对标 FlyEnv Redis 客户端）
import { onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'
import { confirmDialog } from '../composables/confirm'
import { useCopy } from '../composables/useCopy'
import EmptyState from '../components/EmptyState.vue'
import type { RedisKeyInfo, RedisValue } from '../types'

const toasts = useToastStore()
const { copy } = useCopy()

const props = defineProps<{ initialPort?: number }>()
const port = ref(props.initialPort ?? 6379)
const db = ref(0)
const pattern = ref('*')
const keys = ref<RedisKeyInfo[]>([])
const selectedKey = ref<RedisValue | null>(null)
const loading = ref(false)

async function scan() {
  loading.value = true
  try {
    keys.value = await invoke<RedisKeyInfo[]>('redis_scan', {
      port: port.value,
      db: db.value,
      pattern: pattern.value || '*'
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }  loadKeyspace()
}

// 键空间统计（H8）：db 键数/过期数 + 内存占用
interface KeyspaceInfo {
  db: string
  keys: number
  expires: number
  usedMemory: string
}
const keyspaces = ref<KeyspaceInfo[]>([])
// 点击 db 统计行切换当前库（H25）
function switchDb(name: string) {
  const n = parseInt(name.replace(/^db/, ''), 10)
  if (!Number.isNaN(n)) {
    db.value = n
    scan()
  }
}

async function loadKeyspace() {
  try {
    keyspaces.value = await invoke<KeyspaceInfo[]>('redis_keyspace', { port: port.value })
  } catch {
    keyspaces.value = []
  }
}

// 大键扫描（L1）
interface BigKey {
  keyType: string
  key: string
  size: string
}
const bigKeys = ref<BigKey[]>([])
const bigLoading = ref(false)
const showBig = ref(false)
async function loadBigKeys() {
  bigLoading.value = true
  try {
    bigKeys.value = await invoke<BigKey[]>('redis_bigkeys', { port: port.value })
    showBig.value = true
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    bigLoading.value = false
  }
}

async function viewKey(key: string) {
  try {
    selectedKey.value = await invoke<RedisValue>('redis_get_value', {
      port: port.value,
      db: db.value,
      key
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function delKey(key: string) {
  if (!(await confirmDialog(t('redis.deleteConfirm', { key })))) return
  try {
    await invoke('redis_delete_key', { port: port.value, db: db.value, key })
    toasts.success(t('redis.deleted'))
    keys.value = keys.value.filter((k) => k.key !== key)
    if (selectedKey.value?.key === key) selectedKey.value = null
  } catch (e) {
    toasts.error(errText(e))
  }
}

async function setTtl(key: string, seconds: number) {
  try {
    await invoke('redis_expire', { port: port.value, db: db.value, key, seconds })
    toasts.success(t('redis.ttlSet', { n: seconds }))
    await scan()
  } catch (e) {
    toasts.error(errText(e))
  }
}

onMounted(scan)
</script>

<template>
  <div class="redis-browser">
    <!-- 顶部：端口 / DB / 过滤 -->
    <div class="rb-toolbar">
      <span class="rb-conn mono">redis://127.0.0.1:{{ port }}</span>
      <select class="input" v-model.number="db" style="width: 92px" @change="scan">
        <option v-for="i in 16" :key="i - 1" :value="i - 1">DB {{ i - 1 }}</option>
      </select>
      <input class="input mono" v-model="pattern" placeholder="模式，如 app:*" style="flex: 1" @keyup.enter="scan" />
      <button class="btn sm primary" :disabled="loading" @click="scan">
        <span v-if="loading" class="spin"></span>
        {{ t('common.search') }}
      </button>
    </div>
    <div style="display: flex; gap: 6px; align-items: center; margin-bottom: 8px">
      <button class="btn sm" :disabled="bigLoading" @click="loadBigKeys">
        <span v-if="bigLoading" class="spin"></span>
        {{ t('redis.bigKeys') }}
      </button>
    </div>
    <div v-if="showBig && bigKeys.length" class="log-box mono" style="max-height: 160px; font-size: 11.5px; margin-bottom: 8px">
      <div v-for="bk in bigKeys" :key="bk.key" style="display: flex; gap: 8px; padding: 2px 0">
        <span class="tag" style="font-size: 9.5px">{{ bk.keyType }}</span>
        <span style="flex: 1; cursor: pointer" :title="t('redis.viewKeyTip')" @click="viewKey(bk.key)">{{ bk.key }}</span>
        <span class="muted">{{ bk.size }}</span>
      </div>
    </div>
    <div v-if="keyspaces.length" class="muted mono" style="font-size: 10.5px; margin-bottom: 8px">
      <span
        v-for="ks in keyspaces"
        :key="ks.db"
        style="margin-right: 12px; cursor: pointer"
        :class="{ 'tag': ks.db === 'db' + db }"
        :title="t('redis.switchDbTip')"
        @click="switchDb(ks.db)"
      >
        {{ t('redis.stats', { db: ks.db, keys: ks.keys, expires: ks.expires }) }}
      </span>
      <span>{{ t('redis.mem', { mem: keyspaces[0]?.usedMemory ?? '?' }) }}</span>
    </div>

    <div class="rb-body">
      <!-- 左：键列表 -->
      <div class="rb-keys">
        <div v-if="keys.length" class="rb-keylist">
          <div
            v-for="k in keys"
            :key="k.key"
            class="rb-key mono"
            :class="{ on: selectedKey?.key === k.key }"
            @click="viewKey(k.key)"
          >
            <span class="tag" :class="'type-' + k.keyType" style="font-size: 9px; padding: 1px 6px">{{ k.keyType }}</span>
            <span class="rb-keyname">{{ k.key }}</span>
            <span v-if="k.ttl > 0" class="muted rb-ttl">TTL {{ k.ttl }}s</span>
            <button class="rb-keybtn" :title="t('common.copy')" @click.stop="copy(k.key)">⧉</button>
            <button class="rb-keybtn danger" title="EXPIRE 60s" @click.stop="setTtl(k.key, 60)">⏱</button>
            <button class="rb-keybtn danger" :title="t('common.delete')" @click.stop="delKey(k.key)">✕</button>
          </div>
        </div>
        <EmptyState v-else kind="key" :title="loading ? t('common.loading') : t('redis.noKeys')" />
        <div v-if="keys.length" class="muted" style="font-size: 11px; padding: 6px 4px 0">
          {{ keys.length }} 个键
        </div>
      </div>

      <!-- 右：键值查看器 -->
      <div class="rb-value">
        <template v-if="selectedKey">
          <div class="rb-valuehead">
            <span class="mono rb-valuekey">{{ selectedKey.key }}</span>
            <span class="tag info" style="font-size: 10px">{{ selectedKey.keyType }}</span>
            <span v-if="selectedKey.ttl > 0" class="tag mono" style="font-size: 10px">TTL {{ selectedKey.ttl }}s</span>
            <span style="flex: 1"></span>
            <button class="btn sm" @click="setTtl(selectedKey.key, 3600)">TTL 1h</button>
            <button class="btn sm" @click="copy(selectedKey.value)">{{ t('common.copy') }}</button>
            <button class="btn sm danger" @click="delKey(selectedKey.key)">{{ t('common.delete') }}</button>
          </div>
          <div class="log-box rb-valuebody mono">{{ selectedKey.value || '（空）' }}</div>
          <div class="muted" style="font-size: 11px; padding: 6px 2px 0">
            {{ selectedKey.value.length }} 字符
          </div>
        </template>
        <div v-else class="empty" style="min-height: 200px; display: flex; align-items: center; justify-content: center">
          {{ t('redis.selectKey') }}
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.redis-browser {
  display: flex;
  flex-direction: column;
  gap: 12px;
}
.rb-toolbar {
  display: flex;
  gap: 8px;
  align-items: center;
}
.rb-conn {
  font-size: 12px;
  color: var(--text-3);
  padding: 0 4px;
}
.rb-body {
  display: grid;
  grid-template-columns: minmax(260px, 5fr) 7fr;
  gap: 12px;
  align-items: start;
}
.rb-keylist {
  border: 1px solid var(--line);
  border-radius: 10px;
  max-height: 420px;
  overflow-y: auto;
  padding: 5px;
  background: var(--bg-1);
}
.rb-key {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 8px;
  border-radius: 7px;
  cursor: pointer;
  font-size: 12px;
}
.rb-key:hover {
  background: var(--bg-2);
}
.rb-key.on {
  background: var(--accent-soft, color-mix(in srgb, var(--accent) 14%, transparent));
}
.rb-keyname {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.rb-ttl {
  font-size: 10px;
}
.rb-keybtn {
  border: none;
  background: transparent;
  color: var(--text-3);
  cursor: pointer;
  font-size: 11px;
  padding: 2px 4px;
  border-radius: 5px;
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease-out);
}
.rb-key:hover .rb-keybtn {
  opacity: 1;
}
.rb-keybtn:hover {
  background: var(--bg-3);
  color: var(--text-1);
}
.rb-keybtn.danger:hover {
  color: var(--danger, #e5484d);
}
.rb-valuehead {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 8px;
  flex-wrap: wrap;
}
.rb-valuekey {
  font-size: 13px;
  font-weight: 600;
  word-break: break-all;
}
.rb-valuebody {
  max-height: 340px;
  white-space: pre-wrap;
  word-break: break-all;
}
/* 类型标签配色 */
.type-string {
  background: color-mix(in srgb, #4c8dff 16%, transparent);
  color: #4c8dff;
}
.type-hash {
  background: color-mix(in srgb, #e8a33d 18%, transparent);
  color: #d98a1f;
}
.type-list {
  background: color-mix(in srgb, #40b66b 16%, transparent);
  color: #2f9d56;
}
.type-set {
  background: color-mix(in srgb, #b05de8 16%, transparent);
  color: #a04fd6;
}
.type-zset {
  background: color-mix(in srgb, #e5484d 15%, transparent);
  color: #e5484d;
}
.type-stream {
  background: color-mix(in srgb, #14b8c4 16%, transparent);
  color: #0ea5ad;
}
</style>
