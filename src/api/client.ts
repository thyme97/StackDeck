// API 封装：在 Tauri WebView 中走真实 IPC；在纯浏览器中走 mock（方便前端开发与 UI 验证）
import { invoke as tauriInvoke } from '@tauri-apps/api/core'
import { listen as tauriListen } from '@tauri-apps/api/event'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { mockInvoke } from './mock'

export const isTauri =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

export async function invoke<T>(
  cmd: string,
  args?: Record<string, unknown>
): Promise<T> {
  if (isTauri) {
    return tauriInvoke<T>(cmd, args ?? {})
  }
  return mockInvoke<T>(cmd, args ?? {})
}

export async function listen(
  event: string,
  handler: (payload: unknown) => void
): Promise<UnlistenFn> {
  if (isTauri) {
    return tauriListen(event, (e) => handler(e.payload))
  }
  return () => {}
}
