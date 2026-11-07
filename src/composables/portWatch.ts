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
  const { changes, next } = diffPortStates(prevStates, watched, listening)
  if (changes.length) {
    const toasts = useToastStore()
    for (const { port: p, up } of changes) {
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
  prevStates = next
}

/**
 * 纯函数：关注端口监听状态差分（TEST-3 抽出，DIAG-1b 同型）。
 * prev=null 为首帧（只建基线不出变化）；was undefined（新关注的端口）不算变化。
 */
export function diffPortStates(
  prev: Map<number, boolean> | null,
  watched: number[],
  listening: Set<number>
): { changes: { port: number; up: boolean }[]; next: Map<number, boolean> } {
  const next = new Map(watched.map((p) => [p, listening.has(p)] as const))
  const changes: { port: number; up: boolean }[] = []
  if (prev) {
    for (const [p, up] of next) {
      const was = prev.get(p)
      if (was === undefined || was === up) continue
      changes.push({ port: p, up })
    }
  }
  return { changes, next }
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
