// 统一长操作反馈：注册/注销进行中的任务，TaskBar 悬浮展示
// 用法：await withTask('导出数据', async () => { ... })
import { reactive } from 'vue'

export interface RunningTask {
  id: string
  label: string
}

export const tasksState = reactive<{ items: RunningTask[] }>({ items: [] })

let seq = 0

export function beginTask(label: string): string {
  const id = 'task-' + ++seq
  tasksState.items.push({ id, label })
  return id
}

export function endTask(id: string) {
  const i = tasksState.items.findIndex((t) => t.id === id)
  if (i >= 0) tasksState.items.splice(i, 1)
}

export async function withTask<T>(label: string, fn: () => Promise<T>): Promise<T> {
  const id = beginTask(label)
  try {
    return await fn()
  } finally {
    endTask(id)
  }
}
