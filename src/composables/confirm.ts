// 全局确认弹窗（Tauri WKWebView 不支持 window.confirm，统一用应用内弹窗）
import { reactive } from 'vue'

interface ConfirmState {
  open: boolean
  message: string
  resolve: ((v: boolean) => void) | null
}

export const confirmState = reactive<ConfirmState>({
  open: false,
  message: '',
  resolve: null
})

/** 展示确认弹窗，resolve 用户选择 */
export function confirmDialog(message: string): Promise<boolean> {
  return new Promise((resolve) => {
    // 若已有弹窗未关闭，先按取消处理
    confirmState.resolve?.(false)
    confirmState.message = message
    confirmState.open = true
    confirmState.resolve = resolve
  })
}

export function resolveConfirm(value: boolean) {
  const r = confirmState.resolve
  confirmState.open = false
  confirmState.resolve = null
  r?.(value)
}
