<script setup lang="ts">
// Docker 只读浏览（F5）：容器表 + 日志 tail
import { onMounted, ref } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'
import { useCopy } from '../../composables/useCopy'
import EmptyState from '../../components/EmptyState.vue'

const toasts = useToastStore()
const { copy } = useCopy()

interface ContainerInfo {
  id: string
  name: string
  image: string
  state: string
  status: string
  ports: string
}

const items = ref<ContainerInfo[]>([])
const selected = ref('')
const logs = ref('')
const loading = ref(false)
const logLoading = ref(false)

async function load() {
  loading.value = true
  try {
    items.value = await invoke<ContainerInfo[]>('docker_containers')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    loading.value = false
  }
}

async function viewLogs(name: string) {
  selected.value = name
  logLoading.value = true
  try {
    logs.value = await invoke<string>('docker_logs', { name, tail: 60 })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    logLoading.value = false
  }
}

onMounted(load)
</script>

<template>
  <div class="card">
    <h3>{{ t('docker.title') }}</h3>
    <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('docker.hint') }}</div>
    <div style="display: flex; gap: 8px; margin-bottom: 10px">
      <button class="btn sm primary" :disabled="loading" @click="load">
        <span v-if="loading" class="spin"></span>
        {{ t('common.refresh') }}
      </button>
    </div>

    <div v-if="items.length" class="dk-tablewrap">
      <table class="mono">
        <thead>
          <tr>
            <th>{{ t('docker.name') }}</th>
            <th>{{ t('docker.image') }}</th>
            <th style="width: 90px">{{ t('docker.state') }}</th>
            <th>{{ t('docker.ports') }}</th>
            <th>{{ t('docker.status') }}</th>
            <th style="width: 60px"></th>
          </tr>
        </thead>
        <tbody>
          <tr v-for="c in items" :key="c.id">
            <td>{{ c.name }}</td>
            <td :title="c.image">{{ c.image.length > 30 ? c.image.slice(0, 30) + '…' : c.image }}</td>
            <td>
              <span class="tag" :class="c.state === 'running' ? 'ok' : ''" style="font-size: 10px">{{ c.state }}</span>
            </td>
            <td :title="c.ports" style="max-width: 180px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">
              {{ c.ports || '—' }}
            </td>
            <td class="muted" style="font-size: 10.5px">{{ c.status }}</td>
            <td><button class="btn sm" @click="viewLogs(c.name)">{{ t('docker.logs') }}</button></td>
          </tr>
        </tbody>
      </table>
    </div>
    <EmptyState v-else kind="key" :title="loading ? t('common.loading') : t('docker.noContainers')" />

    <template v-if="selected">
      <div class="muted" style="font-size: 11px; margin: 10px 0 4px">
        {{ t('docker.logsOf', { name: selected }) }}
        <button class="btn sm" style="margin-left: 8px" @click="copy(logs)">{{ t('common.copy') }}</button>
      </div>
      <div class="log-box mono" style="padding: 10px; max-height: 300px; overflow: auto; white-space: pre-wrap; word-break: break-all">
        {{ logs || (logLoading ? t('common.loading') : '—') }}
      </div>
    </template>
  </div>
</template>

<style scoped>
.dk-tablewrap {
  border: 1px solid var(--line);
  border-radius: 10px;
  overflow: auto;
  background: var(--bg-1);
}
table {
  width: 100%;
  border-collapse: collapse;
  font-size: 11.5px;
}
th {
  background: var(--bg-2);
  color: var(--text-3);
  text-align: left;
  padding: 6px 10px;
  border-bottom: 1px solid var(--line);
  white-space: nowrap;
  font-weight: 600;
}
td {
  padding: 6px 10px;
  border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
}
tbody tr:hover {
  background: var(--bg-2);
}
</style>
