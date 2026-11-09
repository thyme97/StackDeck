<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { useSettingsStore } from './stores/settings'
import { useServicesStore, useToastStore } from './stores/services'
import { useSitesStore } from './stores/sites'
import { invoke, isTauri, listen } from './api/client'
import { errText } from './utils'
import { startPortWatch, stopPortWatch } from './composables/portWatch'
import { t } from './i18n'
import CommandPalette from './components/CommandPalette.vue'
import ConfirmHost from './components/ConfirmHost.vue'
import OnboardingWizard from './components/OnboardingWizard.vue'
import ContextMenuHost from './components/ContextMenuHost.vue'
import TaskBar from './components/TaskBar.vue'
import FirstRunWizard from './components/FirstRunWizard.vue'

const settings = useSettingsStore()
// G1：首次启动向导（settings.json 不存在，或 ?wizard=1 强制预览）
const showWizard = ref(false)
const services = useServicesStore()
const sitesStore = useSitesStore()
const toasts = useToastStore()
const route = useRoute()
const router = useRouter()
// WIN-CRNE 顺带（r5 观察项）：侧栏底部 brew 状态卡在 Windows 中性化（显示应用版本）
const isWin = computed(() => settings.appInfo?.os === 'windows')

let pollTimer: number | undefined
let lastTitleCount = -1
let pollInFlight = false

async function poll() {
  // 省电：窗口隐藏（最小化/托盘）时跳过轮询
  if (typeof document !== 'undefined' && document.hidden) return
  // WIN-PERF2：在飞保护——上一拍未返回（后端慢/采样超时边缘）不再堆叠调用，防线程池饿死
  if (pollInFlight) return
  pollInFlight = true
  try {
    await services.load()
    // 回传运行状态，刷新托盘菜单 ●/○ 标记（失败静默）
    invoke('update_tray_menu', {
      running: services.flat
        .filter((s) => s.running && s.kind === 'service')
        .map((s) => s.id)
    }).catch(() => {})
    // 窗口标题实时显示运行中服务数（仅在数字变化时更新）
    const runningCount = services.flat.filter((s) => s.running && s.kind === 'service').length
    if (runningCount !== lastTitleCount) {
      lastTitleCount = runningCount
      const title =
        runningCount > 0 ? `StackDeck — ${runningCount} ${t('dash.runningServices')}` : 'StackDeck'
      invoke('set_window_title', { title }).catch(() => {})
    }
  } catch (e) {
    console.warn('catalog poll failed', e)
  } finally {
    pollInFlight = false
  }
}

function restartPolling() {
  if (pollTimer) window.clearInterval(pollTimer)
  pollTimer = window.setInterval(poll, Math.max(2, settings.settings.refreshSec) * 1000)
}

onMounted(async () => {
  // G1：首启检测（mock 模式跳过，?wizard=1 可强制预览）
  try {
    if (new URLSearchParams(window.location.hash.split('?')[1] ?? '').get('wizard') === '1') {
      showWizard.value = true
    } else if (isTauri) {
      showWizard.value = await invoke<boolean>('first_run_check')
    }
  } catch {
    /* 检测失败不阻塞主流程 */
  }
  await settings.init()
  // 先恢复上次会话的健康采样，再开始轮询（条带跨重启连续）
  await services.loadHealthHistory()
  await poll()
  restartPolling()
  listen('services://changed', () => poll())
  // 看护自动恢复通知：toast + 系统通知（watchdog 线程从 Rust 侧 emit）
  listen('watchdog://restart', (payload) => {
    const p = payload as { id?: string; ok?: boolean }
    if (!p?.id) return
    if (p.ok) {
      toasts.push(t('svc.watchdogRestarted').replace('{id}', p.id), 'warn')
      // M82：桌面系统通知走插件（web Notification 在 WKWebView 中不存在，原实现静默失效）
      if (isTauri) {
        invoke('desktop_notify', {
          title: 'StackDeck',
          text: t('svc.watchdogRestarted').replace('{id}', p.id)
        }).catch(() => {})
      }
    } else {
      toasts.push(t('svc.watchdogFailed').replace('{id}', p.id), 'error')
    }
    poll()
  })
  // 自动体检告警：后端线程体检发现异常（分数低/有 error）时 emit
  listen('checkup://alert', (payload) => {
    const p = payload as { score?: number; errors?: number }
    const text = t('checkup.autoAlert')
      .replace('{score}', String(p?.score ?? '?'))
      .replace('{errors}', String(p?.errors ?? 0))
    toasts.push(text, 'warn')
    // M82：体检告警桌面通知走插件
    if (isTauri) {
      invoke('desktop_notify', { title: 'StackDeck', text }).catch(() => {})
    }
  })
  startPortWatch()
  if (!isTauri) {
    toasts.push(t('settings.browserMode'), 'info')
  }
})

watch(() => settings.settings.refreshSec, restartPolling)

onBeforeUnmount(() => {
  if (pollTimer) window.clearInterval(pollTimer)
  stopPortWatch()
})

const nav = [
  { to: '/', label: () => t('nav.overview'), icon: 'grid' },
  { to: '/services', label: () => t('nav.services'), icon: 'stack' },
  { to: '/sites', label: () => t('nav.sites'), icon: 'site' },
  { to: '/projects', label: () => t('nav.projects'), icon: 'folder' },
  { to: '/ports', label: () => t('nav.ports'), icon: 'port' },
  { to: '/hosts', label: () => t('nav.hosts'), icon: 'globe' },
  { to: '/crontab', label: () => t('nav.crontab'), icon: 'clock' },
  { to: '/tools', label: () => t('nav.tools'), icon: 'wrench' },
  { to: '/envs', label: () => t('nav.envs'), icon: 'env' },
  { to: '/checkup', label: () => t('nav.checkup'), icon: 'checkup' },
  { to: '/settings', label: () => t('nav.settings'), icon: 'gear' }
]

// ⌘K 命令面板 + 快捷键矩阵
const paletteOpen = ref(false)
const pageRoutes = ['/', '/services', '/sites', '/projects', '/ports', '/hosts', '/crontab', '/tools', '/envs', '/settings']
function onGlobalKey(e: KeyboardEvent) {
  const mod = e.metaKey || e.ctrlKey
  if (!mod) return
  const key = e.key.toLowerCase()
  if (key === 'k') {
    e.preventDefault()
    paletteOpen.value = !paletteOpen.value
    return
  }
  // ⌘1~9 快速切页
  if (/^[1-9]$/.test(key)) {
    const idx = Number(key) - 1
    if (pageRoutes[idx]) {
      e.preventDefault()
      router.push(pageRoutes[idx])
    }
    return
  }
  // ⌘R 刷新当前数据
  if (key === 'r') {
    e.preventDefault()
    poll()
    return
  }
  // ⌘⇧T 切换主题
  if (key === 't' && e.shiftKey) {
    e.preventDefault()
    settings.save({ theme: settings.settings.theme === 'dark' ? 'light' : 'dark' }).catch(() => {})
    return
  }
  // ⌘F 聚焦当前页第一个搜索/输入框
  if (key === 'f') {
    e.preventDefault()
    const el = document.querySelector<HTMLInputElement>('.main input.input:not([type=checkbox]):not([type=number])')
    el?.focus()
    el?.select()
    return
  }
  // ⌘/ 快捷键帮助
  if (key === '/' ) {
    e.preventDefault()
    shortcutsHelp.value = !shortcutsHelp.value
  }
}

const shortcutsHelp = ref(false)
const shortcutList = computed(() => [
  ['⌘K', t('hotkey.palette')],
  ['⌘1 ~ ⌘9', t('hotkey.switchPage')],
  ['⌘R', t('common.refresh')],
  ['⌘⇧T', t('palette.toggleTheme')],
  ['⌘/', t('hotkey.help')],
  ['右键', t('hotkey.ctxMenu')]
])
onMounted(() => window.addEventListener('keydown', onGlobalKey))
onBeforeUnmount(() => window.removeEventListener('keydown', onGlobalKey))

function openPalette() {
  sitesStore.load().catch(() => {})
  paletteOpen.value = true
}

// 窗口拖动：属性式拖动区在 WKWebView 下可能只生效一次，改用 JS 主动拖拽
function onTitlebarMouseDown(e: MouseEvent) {
  if (e.button !== 0) return
  const el = e.target as HTMLElement
  if (el.closest('button, a, input, select')) return
  if (isTauri) getCurrentWindow().startDragging().catch(() => {})
}

function openDataDir() {
  invoke('open_data_dir').catch((e) => toasts.error(errText(e)))
}
</script>

<template>
  <div class="shell">
    <aside class="sidebar">
      <div class="titlebar-space" @mousedown="onTitlebarMouseDown"></div>
      <div class="logo">
        <img src="/favicon.svg" alt="StackDeck" />
        <span class="name">StackDeck</span>
        <span class="ver">v{{ settings.appInfo?.version ?? '0.2.0' }}</span>
      </div>

      <button class="nav-item pal-btn" @click="openPalette">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><path d="m21 21-4.35-4.35"/></svg>
        <span>{{ t('palette.open') }}</span>
        <kbd class="pal-kbd">⌘K</kbd>
      </button>

      <router-link v-for="item in nav" :key="item.to" :to="item.to" class="nav-item">
        <svg v-if="item.icon === 'grid'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/></svg>
        <svg v-else-if="item.icon === 'stack'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3 3 8l9 5 9-5-9-5Z"/><path d="m3 13 9 5 9-5"/></svg>
        <svg v-else-if="item.icon === 'site'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m3 11 9-8 9 8"/><path d="M5 9v11h14V9"/><path d="M9 20v-6h6v6"/></svg>
        <svg v-else-if="item.icon === 'folder'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13c0 1.1.9 2 2 2Z"/></svg>
        <svg v-else-if="item.icon === 'port'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.6 4 5.7 4 9s-1.5 6.4-4 9c-2.5-2.6-4-5.7-4-9s1.5-6.4 4-9Z"/></svg>
        <svg v-else-if="item.icon === 'globe'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z"/><path d="M14 3v5h5"/><path d="M9 13h6M9 17h4"/></svg>
        <svg v-else-if="item.icon === 'clock'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 3"/></svg>
        <svg v-else-if="item.icon === 'checkup'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 11l3 3L22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg>
        <svg v-else-if="item.icon === 'env'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2v4M12 18v4M4.93 4.93l2.83 2.83M16.24 16.24l2.83 2.83M2 12h4M18 12h4M4.93 19.07l2.83-2.83M16.24 7.76l2.83-2.83"/><circle cx="12" cy="12" r="3"/></svg>
        <svg v-else-if="item.icon === 'wrench'" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z"/></svg>
        <svg v-else viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z"/></svg>
        <span>{{ item.label() }}</span>
      </router-link>

      <div class="sidebar-footer">
        <!-- WIN-CRNE 顺带：Windows 无 brew 语义，显示应用版本中性卡 -->
        <div v-if="!isWin" style="display: flex; align-items: center; gap: 6px">
          <span class="dot" :class="services.brewAvailable ? 'ok' : 'err'"></span>
          <span>{{ settings.appInfo?.brewVersion ?? 'Homebrew' }}</span>
        </div>
        <div v-else style="display: flex; align-items: center; gap: 6px">
          <span class="dot ok"></span>
          <span>StackDeck {{ settings.appInfo?.version ?? '' }}</span>
        </div>
        <a href="#" @click.prevent="openDataDir" style="font-size: 11px">
          {{ t('settings.dataDir') }}
        </a>
      </div>
    </aside>

    <!-- Overlay 标题栏：main 顶部拖拽带（系统标题栏区域被 webview 覆盖，需自管拖拽） -->
    <div class="main-drag" @mousedown="onTitlebarMouseDown"></div>
    <main class="main">
      <div :key="route.path" class="page-anim">
        <router-view />
      </div>
    </main>

    <CommandPalette v-if="paletteOpen" @close="paletteOpen = false" />
    <ConfirmHost />
    <OnboardingWizard v-if="settings.settings.onboarded === false" />
    <ContextMenuHost />
    <TaskBar />

    <!-- 首次启动向导（G1） -->
    <FirstRunWizard v-if="showWizard" @done="showWizard = false" />

    <!-- 快捷键帮助 -->
    <div
      v-if="shortcutsHelp"
      class="modal-mask"
      style="z-index: 96"
      @click.self="shortcutsHelp = false"
    >
      <div class="modal" style="width: min(420px, 90vw)">
        <div class="modal-body" style="padding: 18px 22px">
          <div
            v-for="[k, d] in shortcutList"
            :key="k"
            style="display: flex; align-items: center; gap: 12px; padding: 5px 0"
          >
            <kbd
              class="mono"
              style="
                background: var(--panel-2);
                border: 1px solid var(--border);
                border-radius: 6px;
                padding: 2px 8px;
                font-size: 11px;
                min-width: 66px;
                text-align: center;
              "
            >{{ k }}</kbd>
            <span style="font-size: 12.5px">{{ d }}</span>
          </div>
        </div>
        <div class="modal-foot">
          <button class="btn" @click="shortcutsHelp = false">{{ t('common.close') }}</button>
        </div>
      </div>
    </div>

    <div class="toasts">
      <div v-for="item in toasts.items" :key="item.id" class="toast" :class="item.kind">
        <span>{{ item.text }}</span>
        <button
          v-if="item.action"
          class="btn sm"
          style="margin-left: 10px"
          @click="item.action!.run(); toasts.items = toasts.items.filter((x) => x.id !== item.id)"
        >
          {{ item.action.label }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.pal-btn {
  margin-bottom: 8px;
  color: var(--text-3);
  font-weight: 500;
}
.pal-kbd {
  margin-left: auto;
  border: 1px solid var(--border);
  border-radius: 5px;
  padding: 0 6px;
  font-size: 10.5px;
  color: var(--text-3);
  font-family: inherit;
}
</style>
