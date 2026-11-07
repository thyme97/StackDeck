<script setup lang="ts">
// 首次启动引导向导（M45，ROADMAP v1.0 项）：brew 状态 → 推荐服务启动 → 默认启动组
// 完成或跳过均写 onboarded=true；现有用户 settings.json 无此字段 → serde 默认 true 不打扰
import { computed, ref } from 'vue'
import { invoke } from '../api/client'
import { useServicesStore, useToastStore } from '../stores/services'
import { useSettingsStore } from '../stores/settings'
import { errText } from '../utils'
import { t } from '../i18n'

const services = useServicesStore()
const settings = useSettingsStore()
const toasts = useToastStore()
// WIN-HOSTS2 同型：向导首页服务管理语义按平台中性化
const isWin = computed(() => settings.appInfo?.os === 'windows')

const step = ref(1)
const picked = ref<Set<string>>(new Set())
const starting = ref(false)
const startLog = ref<string[]>([])
const groupName = ref('常用')

const candidates = computed(() =>
  services.groups
    .flatMap((g) => g.services)
    .filter((s) => s.installed !== false)
    .slice(0, 8)
)
const installedCount = computed(() => services.groups.flatMap((g) => g.services).filter((s) => s.installed !== false).length)

function pickAll(on: boolean) {
  picked.value = on ? new Set(candidates.value.map((s) => s.id)) : new Set()
}

function togglePick(id: string) {
  const next = new Set(picked.value)
  if (next.has(id)) next.delete(id)
  else next.add(id)
  picked.value = next
}

async function finishStep2() {
  starting.value = true
  startLog.value = []
  for (const id of picked.value) {
    const svc = services.groups.flatMap((g) => g.services).find((s) => s.id === id)
    if (svc?.running) continue
    try {
      await services.act(id, 'start')
      startLog.value.push(`✓ ${id}`)
    } catch (e) {
      startLog.value.push(`✕ ${id}: ${errText(e)}`)
    }
  }
  starting.value = false
  step.value = 3
}

async function finish() {
  const name = groupName.value.trim() || '常用'
  const ids = [...picked.value]
  if (ids.length) {
    const id = 'g' + Date.now().toString(36)
    const groups = [...(settings.settings.serviceGroups ?? [])]
    if (!groups.some((g) => g.name === name)) {
      groups.push({ id, name, services: ids })
      await settings.save({ serviceGroups: groups, defaultGroupId: id })
    }
  }
  await settings.save({ onboarded: true })
  toasts.success(t('ob.done'))
}

async function skip() {
  await settings.save({ onboarded: true })
}

async function rerun() {
  await settings.save({ onboarded: false })
}

defineExpose({ rerun })
</script>

<template>
  <div class="modal-mask" style="z-index: 120">
    <div class="modal" style="width: min(560px, 92vw)">
      <div style="display: flex; align-items: center; gap: 8px; padding: 18px 22px 0">
        <img src="/favicon.svg" alt="" style="width: 26px; height: 26px" />
        <b style="font-size: 15px">StackDeck — {{ t('ob.title') }}</b>
        <span style="flex: 1"></span>
        <span class="muted" style="font-size: 11px">{{ step }}/3</span>
        <button class="btn sm" @click="skip">{{ t('ob.skip') }}</button>
      </div>

      <!-- 步骤 1：环境检测 -->
      <div v-if="step === 1" class="modal-body" style="padding: 18px 22px">
        <p style="margin: 0 0 12px; font-size: 12.5px">{{ t('ob.welcome') }}</p>
        <div class="info-grid">
          <!-- WIN-HOSTS2 同型：服务管理语义按平台中性化（Windows = SCM/托管，无需 Homebrew） -->
          <div class="kv" v-if="!isWin">
            <span class="k">Homebrew</span>
            <span class="v">
              <span class="tag" :class="services.brewAvailable ? 'ok' : 'err'">
                {{ services.brewAvailable ? '✓ ' + t('ob.ready') : t('status.noBrew') }}
              </span>
            </span>
          </div>
          <div class="kv" v-else>
            <span class="k">{{ t('ob.winSvcMgmt') }}</span>
            <span class="v">
              <span class="tag ok">✓ {{ t('ob.winSvcReady') }}</span>
            </span>
          </div>
          <div class="kv">
            <span class="k">{{ t('ob.installedSvc') }}</span>
            <span class="v mono">{{ installedCount }}</span>
          </div>
        </div>
        <p v-if="!isWin && !services.brewAvailable" class="muted" style="font-size: 11.5px; margin: 10px 0 0">
          {{ t('ob.brewHint') }}
        </p>
      </div>

      <!-- 步骤 2：推荐服务 -->
      <div v-else-if="step === 2" class="modal-body" style="padding: 18px 22px">
        <p style="margin: 0 0 10px; font-size: 12.5px">
          {{ t('ob.pickHint') }}
          <button class="btn sm" style="margin-left: 8px; font-size: 10.5px; padding: 2px 8px" @click="pickAll(true)">{{ t('ob.selectAll') }}</button>
          <button class="btn sm" style="margin-left: 4px; font-size: 10.5px; padding: 2px 8px" @click="pickAll(false)">{{ t('ob.clearAll') }}</button>
        </p>
        <div style="display: flex; flex-direction: column; gap: 4px; max-height: 34vh; overflow-y: auto">
          <label
            v-for="s in candidates"
            :key="s.id"
            style="display: flex; gap: 8px; align-items: center; font-size: 12.5px; cursor: pointer; padding: 3px 0"
          >
            <input type="checkbox" :checked="picked.has(s.id)" @change="togglePick(s.id)" />
            <span class="mono" style="font-weight: 600">{{ s.id }}</span>
            <span class="muted mono" style="font-size: 11px">{{ s.version || '—' }}</span>
            <span v-if="s.running" class="tag ok" style="font-size: 10px">{{ t('projects.running') }}</span>
            <span style="flex: 1"></span>
          </label>
        </div>
        <div v-if="startLog.length" class="log-box mono" style="margin-top: 10px; max-height: 100px; white-space: pre-wrap">
          {{ startLog.join('\n') }}
        </div>
      </div>

      <!-- 步骤 3：默认启动组 -->
      <div v-else class="modal-body" style="padding: 18px 22px">
        <p style="margin: 0 0 10px; font-size: 12.5px">{{ t('ob.groupHint', { n: picked.size }) }}</p>
        <div style="display: flex; gap: 8px; align-items: center">
          <span class="muted" style="font-size: 12px">{{ t('ob.groupName') }}</span>
          <input class="input" v-model="groupName" style="width: 180px" />
        </div>
      </div>

      <div class="modal-foot" style="padding: 12px 18px; display: flex; gap: 8px">
        <button v-if="step > 1" class="btn sm" @click="step--">{{ t('ob.prev') }}</button>
        <span style="flex: 1"></span>
        <button v-if="step === 1" class="btn sm primary" @click="step = 2">{{ t('ob.next') }}</button>
        <button v-else-if="step === 2" class="btn sm primary" :disabled="starting" @click="finishStep2">
          <span v-if="starting" class="spin"></span>{{ t('ob.startPicked', { n: picked.size }) }}
        </button>
        <button v-else class="btn sm primary" @click="finish">{{ t('common.done') }}</button>
      </div>
    </div>
  </div>
</template>
