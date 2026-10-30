<script setup lang="ts">
// 数据库一键管理（对标 FlyEnv）：mysql/mariadb/postgresql 列表/创建/删除
import { onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'
import { confirmDialog } from '../composables/confirm'
import type { DbEntry } from '../types'

const props = defineProps<{ serviceId: string; port: number }>()

// ---- 危险区：重置 root 密码（MySQL/MariaDB）----
const isMysqlFamily = ['mysql', 'mariadb'].includes(props.serviceId)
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

onMounted(load)
</script>

<template>
  <div class="dbman">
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

    <div v-if="dbs.length" class="db-list">
      <div v-for="d in dbs" :key="d.name" class="db-row">
        <span class="mono db-name">{{ d.name }}</span>
        <span v-if="d.system" class="tag" style="font-size: 9.5px">{{ t('db.system') }}</span>
        <span class="spacer" style="flex: 1"></span>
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
    <div v-if="isMysqlFamily" style="margin-top: 12px; border-top: 1px dashed var(--border); padding-top: 10px">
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
