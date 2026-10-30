// 统一长操作反馈：注册/注销进行中的任务，TaskBar 悬浮展示
// 用法：await withTask('导出数据', async () => { ... })
import { reactive } from 'vue'

export interface RunningTask {
  id: string
  label: string
  /** 取消回调（可选，TaskBar 显示 ✕ 按钮） */
  cancel?: () => void
}

export const tasksState = reactive<{ items: RunningTask[] }>({ items: [] })

let seq = 0

export function beginTask(label: string, cancel?: () => void): string {
  const id = 'task-' + ++seq
  tasksState.items.push({ id, label, cancel })
  return id
}

export function endTask(id: string) {
  const i = tasksState.items.findIndex((t) => t.id === id)
  if (i >= 0) tasksState.items.splice(i, 1)
}

export async function withTask<T>(
  label: string,
  fn: (isCancelled: () => boolean) => Promise<T>,
  onCancel?: (setCancelled: () => void) => void
): Promise<T> {
  let cancelled = false
  const id = beginTask(label, () => {
    cancelled = true
  })
  if (onCancel) onCancel(() => (cancelled = true))
  try {
    return await fn(() => cancelled)
  } finally {
    endTask(id)
  }
}
