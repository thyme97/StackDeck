<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useSettingsStore } from '../stores/settings'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'
import FileViewer from '../components/FileViewer.vue'
import type { EnvInfo } from '../types'

const settings = useSettingsStore()
const toasts = useToastStore()

const info = ref<EnvInfo | null>(null)
const loading = ref(false)
const envSearch = ref('')

// 应用级覆盖（编辑副本，保存时写 settings）
const overrides = ref<{ key: string; value: string }[]>([])
const saving = ref(false)

const VALID_KEY = /^[A-Za-z_][A-Za-z0-9_]*$/

// 关键 shell 文件快捷查看（F4）
const shellFiles = ref<{ label: string; path: string }[]>([])
const shellFile = ref('')
async function loadShellFiles() {
  try {
    shellFiles.value = (await invoke<[string, string][]>('shell_profiles')).map(([label, path]) => ({ label, path }))
  } catch {
    shellFiles.value = []
  }
}

function loadOverrides() {
  overrides.value = Object.entries(settings.settings.envOverrides ?? {}).map(([key, value]) => ({
    key,
    value
  }))
}

async function refreshInfo() {
  loading.value = true
  try {
    info.value = await invoke<EnvInfo>('get_env_info_cmd')
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    loading.value = false
  }
}

function addOverride() {
  overrides.value.push({ key: '', value: '' })
}

function removeOverride(i: number) {
  overrides.value.splice(i, 1)
}

async function saveOverrides() {
  const keys = overrides.value.map((r) => r.key.trim())
  if (keys.some((k, i) => keys.indexOf(k) !== i)) {
    return toasts.error(t('env.duplicateKey'))
  }
  if (keys.some((k) => k && !VALID_KEY.test(k))) {
    return toasts.error(t('env.invalidKey'))
  }
  const map: Record<string, string> = {}
  for (const r of overrides.value) {
    const k = r.key.trim()
    if (k) map[k] = r.value
  }
  saving.value = true
  try {
    await settings.save({ envOverrides: map })
    toasts.success(t('env.saved'))
    overrides.value = Object.entries(map).map(([key, value]) => ({ key, value }))
  } catch (e) {
    toasts.error(String(e).replace(/^Error:\s*/, ''))
  } finally {
    saving.value = false
  }
}

const filteredVars = computed(() => {
  if (!info.value) return []
  const q = envSearch.value.trim().toLowerCase()
  if (!q) return info.value.vars
  return info.value.vars.filter(
    (v) => v.key.toLowerCase().includes(q) || v.value.toLowerCase().includes(q)
  )
})

onMounted(() => {
  loadOverrides()
  refreshInfo()
  loadShellFiles()
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.envs') }}</h1>
    <span class="spacer"></span>
    <button class="btn sm" :disabled="loading" @click="refreshInfo">
      <span v-if="loading" class="spin"></span>
      {{ t('common.refresh') }}
    </button>
  </div>

  <!-- 关键 shell 文件快捷查看（F4） -->
  <div v-if="shellFiles.length" class="card" style="padding: 10px 14px; margin-bottom: 14px">
    <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
      <span class="muted" style="font-size: 12px">{{ t('env.shellFiles') }}</span>
      <button
        v-for="f in shellFiles"
        :key="f.path"
        class="btn sm mono"
        :class="shellFile === f.path ? 'primary' : ''"
        @click="shellFile = shellFile === f.path ? '' : f.path"
      >
        {{ f.label }}
      </button>
    </div>
    <FileViewer v-if="shellFile" :path="shellFile" style="margin-top: 10px" />
  </div>

  <!-- 应用级覆盖 -->
  <div class="card" style="margin-bottom: 14px">
    <h3>{{ t('env.overrides') }}</h3>
    <p class="muted" style="font-size: 12px; margin-bottom: 12px">{{ t('env.overridesHint') }}</p>

    <table class="table" v-if="overrides.length">
      <tbody>
        <tr v-for="(row, i) in overrides" :key="i">
          <td style="width: 40%">
            <input class="input mono" v-model="row.key" :placeholder="t('env.keyPlaceholder')" style="width: 100%" />
          </td>
          <td>
            <input class="input mono" v-model="row.value" :placeholder="t('env.valuePlaceholder')" style="width: 100%" />
          </td>
          <td style="width: 50px; text-align: right">
            <button class="btn sm danger" @click="removeOverride(i)">✕</button>
          </td>
        </tr>
      </tbody>
    </table>
    <div v-else class="empty" style="padding: 14px 0">—</div>

    <div class="btn-group" style="margin-top: 10px">
      <button class="btn sm" @click="addOverride">{{ t('env.addValue') }}</button>
      <span style="flex: 1"></span>
      <button class="btn primary sm" :disabled="saving" @click="saveOverrides">
        <span v-if="saving" class="spin"></span>
        {{ t('common.save') }}
      </button>
    </div>
  </div>

  <!-- PATH 可视化 -->
  <div class="card" style="margin-bottom: 14px" v-if="info">
    <h3>{{ t('env.pathDirs') }} ({{ info.pathDirs.length }})</h3>
    <div class="path-row" v-for="d in info.pathDirs" :key="d.dir">
      <span class="tag mono" :class="d.exists ? 'ok' : 'err'" style="font-size: 10.5px">
        {{ d.exists ? '✓' : '✕' }} {{ d.exists ? t('env.pathExists') : t('env.pathMissing') }}
      </span>
      <span class="path mono">{{ d.dir }}</span>
    </div>
  </div>

  <!-- 全量 shell 环境变量 -->
  <div class="card" v-if="info">
    <h3>
      {{ t('env.shellVars') }}
      <span class="muted" style="font-weight: 400; font-size: 11px">
        {{ t('env.shell') }}: <span class="mono">{{ info.shell }}</span> · {{ info.vars.length }}
      </span>
      <span style="margin-left: auto"></span>
      <input class="input" :placeholder="t('env.searchPlaceholder')" v-model="envSearch" style="width: 200px" />
    </h3>
    <table class="table mono" style="font-size: 12px">
      <tbody>
        <tr v-for="v in filteredVars" :key="v.key">
          <td style="width: 240px; font-weight: 600; user-select: text">{{ v.key }}</td>
          <td style="user-select: text; word-break: break-all">{{ v.value }}</td>
        </tr>
      </tbody>
    </table>
    <div v-if="!filteredVars.length" class="empty">{{ t('palette.noResults') }}</div>
  </div>
</template>
