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

interface PromptState {
  open: boolean
  message: string
  value: string
  resolve: ((v: string | null) => void) | null
}

// FB4：文本输入弹窗（WKWebView 不支持 window.prompt——静默返回 null）
export const promptState = reactive<PromptState>({
  open: false,
  message: '',
  value: '',
  resolve: null
})

/** 展示输入弹窗，resolve 输入内容；取消/关闭 = null */
export function promptDialog(message: string): Promise<string | null> {
  return new Promise((resolve) => {
    promptState.resolve?.(null)
    promptState.message = message
    promptState.value = ''
    promptState.open = true
    promptState.resolve = resolve
  })
}

export function resolvePrompt(value: string | null) {
  const r = promptState.resolve
  promptState.open = false
  promptState.resolve = null
  r?.(value)
}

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
