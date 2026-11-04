// 关注端口巡检：监听状态变化时发系统通知（Web Notification），toast 兜底
// 挂载于 App.vue，离开 Ports 页也能持续关注；窗口隐藏时跳过（省电）
import { invoke } from '../api/client'
import { useSettingsStore } from '../stores/settings'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'
import type { PortEntry } from '../types'

let timer: number | undefined
// 上次巡检的关注端口监听状态；null = 尚未建立基线（首帧只记录不通知）
let prevStates: Map<number, boolean> | null = null

async function systemNotify(title: string, body: string): Promise<boolean> {
  try {
    if (typeof Notification === 'undefined') return false
    if (Notification.permission === 'default') await Notification.requestPermission()
    if (Notification.permission !== 'granted') return false
    new Notification(title, { body })
    return true
  } catch {
    // WKWebView 可能不支持，走 toast
    return false
  }
}

async function checkOnce() {
  if (typeof document !== 'undefined' && document.hidden) return
  const settings = useSettingsStore()
  const watched = settings.settings.watchedPorts ?? []
  if (!watched.length) {
    prevStates = null
    return
  }
  let entries: PortEntry[]
  try {
    entries = await invoke<PortEntry[]>('get_ports')
  } catch {
    return
  }
  const listening = new Set(entries.map((e) => e.port))
  const cur = new Map(watched.map((p) => [p, listening.has(p)]))
  if (prevStates) {
    const toasts = useToastStore()
    for (const [p, up] of cur) {
      const was = prevStates.get(p)
      if (was === undefined || was === up) continue
      const proc = entries.find((e) => e.port === p)?.command ?? ''
      if (up) {
        const body = t('ports.watchUpBody', { cmd: proc })
        await systemNotify(t('ports.watchUpTitle', { port: p }), body)
        toasts.push(`● ${t('ports.watchUpTitle', { port: p })} ${body}`, 'ok')
        void invoke('notify_custom', { kind: 'watch-up', title: t('ports.watchUpTitle', { port: p }), text: body }).catch(() => {})
      } else {
        const body = t('ports.watchDownBody')
        await systemNotify(t('ports.watchDownTitle', { port: p }), body)
        toasts.push(`○ ${t('ports.watchDownTitle', { port: p })} ${body}`, 'warn')
        void invoke('notify_custom', { kind: 'watch-down', title: t('ports.watchDownTitle', { port: p }), text: body }).catch(() => {})
      }
    }
  }
  prevStates = cur
}

export function startPortWatch(intervalMs = 10000) {
  if (timer) return
  void checkOnce()
  timer = window.setInterval(checkOnce, intervalMs)
}

export function stopPortWatch() {
  if (timer) window.clearInterval(timer)
  timer = undefined
  prevStates = null
}
