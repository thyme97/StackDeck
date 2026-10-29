// 复制到剪贴板（WKWebView 失败时走 pbcopy 后端）
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { t } from '../i18n'

export function useCopy() {
  const toasts = useToastStore()
  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      await invoke('copy_text', { text })
    }
    toasts.success(t('common.copied'))
  }
  return { copy }
}
