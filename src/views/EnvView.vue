<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useSettingsStore } from '../stores/settings'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'
import { errText } from '../utils'
import { confirmDialog } from '../composables/confirm'
import Modal from '../components/Modal.vue'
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

// WIN-ENV1：Windows 持久环境变量编辑（用户级 setx / reg delete HKCU，免提权；系统关键变量后端保护名单拒绝）
const isWin = computed(() => settings.appInfo?.os === 'windows')
const showEnvForm = ref(false)
const envSaving = ref(false)
const editingKey = ref('')
const envForm = ref({ name: '', value: '' })
function openEnvForm(key?: string, value?: string) {
  editingKey.value = key ?? ''
  envForm.value = { name: key ?? '', value: value ?? '' }
  showEnvForm.value = true
}
async function envSave() {
  envSaving.value = true
  try {
    await invoke<string>('env_var_set', { name: envForm.value.name, value: envForm.value.value })
    toasts.success(t('env.varSaved'))
    showEnvForm.value = false
    await refreshInfo()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    envSaving.value = false
  }
}
async function envDelete(key: string) {
  if (!(await confirmDialog(t('env.deleteConfirm', { key })))) return
  try {
    await invoke<string>('env_var_delete', { name: key })
    toasts.success(t('env.varDeleted'))
    await refreshInfo()
  } catch (e) {
    toasts.error(errText(e))
  }
}

// WIN-ENVPATH：PATH 编辑（r17-44：用户级/系统级切换——系统级走 HKLM，UAC 提权 + 写后广播）
const showPathEdit = ref(false)
const pathSaving = ref(false)
const pathDraft = ref('')
const pathScope = ref<'user' | 'system'>('user')
async function openPathEdit(scope: 'user' | 'system') {
  pathScope.value = scope
  const cmd = scope === 'system' ? 'env_path_get_system' : 'env_path_get'
  try {
    pathDraft.value = (await invoke<string>(cmd)).split(';').join('\n')
    showPathEdit.value = true
  } catch (e) {
    // 对应级 Path 不存在 → 空草稿新建
    pathDraft.value = ''
    showPathEdit.value = true
    toasts.push(errText(e), 'info')
  }
}
async function saveUserPath() {
  const isSystem = pathScope.value === 'system'
  if (isSystem && !(await confirmDialog(t('env.pathSystemConfirm')))) return
  pathSaving.value = true
  try {
    const joined = pathDraft.value
      .split('\n')
      .map((l) => l.trim())
      .filter(Boolean)
      .join(';')
    const cmd = isSystem ? 'env_path_set_system' : 'env_path_set'
    await invoke<string>(cmd, { value: joined })
    toasts.success(isSystem ? t('env.pathSavedSystem') : t('env.pathSaved'))
    showPathEdit.value = false
    await refreshInfo()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    pathSaving.value = false
  }
}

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

  <!-- PATH 可视化（Windows = 用户级 PATH 可编辑：reg 直写 REG_EXPAND_SZ，写前自动备份） -->
  <div class="card" style="margin-bottom: 14px" v-if="info">
    <h3>
      {{ t('env.pathDirs') }} ({{ info.pathDirs.length }})
      <span style="margin-left: auto"></span>
      <button v-if="isWin" class="btn sm" @click="openPathEdit('user')">✎ {{ t('env.pathEdit') }}</button>
      <button v-if="isWin" class="btn sm" :title="t('env.pathSystemTitle')" @click="openPathEdit('system')">✎ {{ t('env.pathSystem') }}</button>
    </h3>
    <div class="path-row" v-for="d in info.pathDirs" :key="d.dir">
      <span class="tag mono" :class="d.exists ? 'ok' : 'err'" style="font-size: 10.5px">
        {{ d.exists ? '✓' : '✕' }} {{ d.exists ? t('env.pathExists') : t('env.pathMissing') }}
      </span>
      <span class="path mono">{{ d.dir }}</span>
    </div>
  </div>

  <!-- WIN-ENVPATH：PATH 编辑（r17-44：用户级/系统级；每行一条目录，保存转分号写回 REG_EXPAND_SZ） -->
  <Modal v-if="showPathEdit" :title="pathScope === 'system' ? t('env.pathSystemTitle') : t('env.pathEditTitle')" @close="showPathEdit = false">
    <div style="display: grid; gap: 10px">
      <p class="muted" style="font-size: 12px; margin: 0">
        {{ pathScope === 'system' ? t('env.pathSystemHint') : t('env.pathEditHint') }}
      </p>
      <textarea
        v-model="pathDraft"
        class="input mono"
        rows="10"
        spellcheck="false"
        style="font-size: 11.5px"
      ></textarea>
      <div style="display: flex; justify-content: flex-end; gap: 8px">
        <button class="btn sm" @click="showPathEdit = false">{{ t('common.cancel') }}</button>
        <button class="btn sm primary" :disabled="pathSaving" @click="saveUserPath">
          <span v-if="pathScope === 'system'">🔐 </span>
          <span v-if="pathSaving" class="spin"></span>
          {{ t('common.save') }}
        </button>
      </div>
    </div>
  </Modal>

  <!-- 全量 shell 环境变量（Windows：注册表合并持久变量，支持行内编辑/删除/新建） -->
  <div class="card" v-if="info">
    <h3>
      {{ isWin ? t('env.shellVarsWin') : t('env.shellVars') }}
      <span class="muted" style="font-weight: 400; font-size: 11px">
        {{ t('env.shell') }}: <span class="mono">{{ info.shell }}</span> · {{ info.vars.length }}
      </span>
      <span style="margin-left: auto"></span>
      <button v-if="isWin" class="btn sm primary" @click="openEnvForm()">＋ {{ t('env.newVar') }}</button>
      <input class="input" :placeholder="t('env.searchPlaceholder')" v-model="envSearch" style="width: 200px" />
    </h3>
    <table class="table mono" style="font-size: 12px">
      <tbody>
        <tr v-for="v in filteredVars" :key="v.key">
          <td style="width: 240px; font-weight: 600; user-select: text">{{ v.key }}</td>
          <td style="user-select: text; word-break: break-all">{{ v.value }}</td>
          <td v-if="isWin" style="width: 84px; text-align: right; white-space: nowrap">
            <button class="btn sm" style="font-size: 10px; padding: 1px 7px" :title="t('env.editVar')" @click="openEnvForm(v.key, v.value)">✎</button>
            <button class="btn sm danger" style="font-size: 10px; padding: 1px 7px" :title="t('env.deleteVar')" @click="envDelete(v.key)">🗑</button>
          </td>
        </tr>
      </tbody>
    </table>
    <div v-if="!filteredVars.length" class="empty">{{ t('palette.noResults') }}</div>
  </div>

  <!-- WIN-ENV1：新建/编辑环境变量表单 -->
  <Modal v-if="showEnvForm" :title="editingKey ? t('env.editVar') : t('env.newVar')" @close="showEnvForm = false">
    <div style="display: grid; gap: 10px">
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('env.varName') }}</div>
        <input v-model="envForm.name" class="input mono" placeholder="MY_VAR" :disabled="editingKey !== ''" />
      </div>
      <div>
        <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('env.varValue') }}</div>
        <input v-model="envForm.value" class="input mono" placeholder="hello" />
      </div>
      <p class="muted" style="font-size: 11px; margin: 0">{{ t('env.varHint') }}</p>
      <div style="display: flex; justify-content: flex-end; gap: 8px">
        <button class="btn sm" @click="showEnvForm = false">{{ t('common.cancel') }}</button>
        <button class="btn sm primary" :disabled="envSaving || !envForm.name.trim()" @click="envSave">
          <span v-if="envSaving" class="spin"></span>
          {{ t('common.save') }}
        </button>
      </div>
    </div>
  </Modal>
</template>
