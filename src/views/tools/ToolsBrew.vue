<script setup lang="ts">
// Homebrew 维护：outdated 一键升级 + cleanup 空间预估/执行（只做常规 brew 操作，无 force）
import { onMounted, ref } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'

const toasts = useToastStore()

interface Outdated {
  name: string
  installed: string
  current: string
}

const outdated = ref<Outdated[]>([])
const outBusy = ref(false)
const upBusy = ref(false)
const upOutput = ref('')

const cleanupItems = ref<string[]>([])
const cleanupMb = ref(0)
const cleanScanned = ref(false)
const cleanBusy = ref(false)
const cleanOutput = ref('')

async function loadOutdated() {
  outBusy.value = true
  try {
    outdated.value = await invoke<Outdated[]>('brew_outdated')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    outBusy.value = false
  }
}

async function upgrade(names: string[]) {
  upBusy.value = true
  upOutput.value = ''
  try {
    upOutput.value = await invoke<string>('brew_upgrade', { names })
    toasts.success(t('tools.brewUpgradeDone'))
    await loadOutdated()
  } catch (e) {
    toasts.error(errText(e))
    upOutput.value = errText(e)
  } finally {
    upBusy.value = false
  }
}

async function scanCleanup() {
  cleanBusy.value = true
  try {
    const [items, mb] = await invoke<[string[], number]>('brew_cleanup_dry')
    cleanupItems.value = items
    cleanupMb.value = mb
    cleanScanned.value = true
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    cleanBusy.value = false
  }
}

async function runCleanup() {
  cleanBusy.value = true
  cleanOutput.value = ''
  try {
    cleanOutput.value = await invoke<string>('brew_cleanup_run')
    toasts.success(t('tools.brewCleanupDone'))
    cleanScanned.value = false
    cleanupItems.value = []
    cleanupMb.value = 0
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    cleanBusy.value = false
  }
}

onMounted(loadOutdated)
</script>

<template>
  <div class="grid-2" style="align-items: start">
    <div class="card">
      <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 4px">
        <h3 style="margin: 0">⬆️ {{ t('tools.brewOutdated') }}</h3>
        <span style="margin-left: auto"></span>
        <button class="btn sm" :disabled="outBusy" @click="loadOutdated">
          <span v-if="outBusy" class="spin"></span>
          {{ t('svc.refreshLog') }}
        </button>
        <button
          v-if="outdated.length"
          class="btn sm primary"
          :disabled="upBusy"
          @click="upgrade([])"
        >
          <span v-if="upBusy" class="spin"></span>
          {{ t('tools.brewUpgradeAll') }} ({{ outdated.length }})
        </button>
      </div>
      <div v-if="!outdated.length && !outBusy" class="empty">{{ t('tools.brewUpToDate') }}</div>
      <div v-for="f in outdated" :key="f.name" class="path-row" style="padding: 8px 12px">
        <span class="mono" style="font-size: 12.5px; font-weight: 600">{{ f.name }}</span>
        <span class="mono muted" style="font-size: 11.5px">{{ f.installed }} → {{ f.current }}</span>
        <span style="margin-left: auto"></span>
        <button class="btn sm" :disabled="upBusy" @click="upgrade([f.name])">{{ t('tools.brewUpgrade') }}</button>
      </div>
      <div v-if="upOutput" class="log-box mono" style="max-height: 140px; margin-top: 10px; white-space: pre-wrap">{{ upOutput }}</div>
    </div>

    <div class="card">
      <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 4px">
        <h3 style="margin: 0">🧹 {{ t('tools.brewCleanup') }}</h3>
        <span style="margin-left: auto"></span>
        <button class="btn sm" :disabled="cleanBusy" @click="scanCleanup">
          <span v-if="cleanBusy" class="spin"></span>
          {{ t('tools.brewCleanupDry') }}
        </button>
      </div>
      <p class="muted" style="font-size: 12px; margin-bottom: 10px">{{ t('tools.brewCleanupHint') }}</p>

      <div v-if="cleanScanned">
        <div class="tag warn" style="margin-bottom: 8px">
          {{ t('tools.brewCleanupSummary').replace('{n}', String(cleanupItems.length)).replace('{mb}', cleanupMb.toFixed(1)) }}
        </div>
        <div class="log-box mono" style="max-height: 160px; font-size: 11px">
          <div v-for="(p, i) in cleanupItems" :key="i" style="word-break: break-all">{{ p }}</div>
        </div>
        <button class="btn sm primary" style="margin-top: 10px" :disabled="cleanBusy || !cleanupItems.length" @click="runCleanup">
          <span v-if="cleanBusy" class="spin"></span>
          {{ t('tools.brewCleanupRun') }}
        </button>
      </div>
      <div v-if="cleanOutput" class="log-box mono" style="max-height: 140px; margin-top: 10px; white-space: pre-wrap">{{ cleanOutput }}</div>
    </div>
  </div>
</template>
