// tasks 统一长操作反馈：注册/注销、withTask 异常也清理、取消回调置位
import { describe, expect, it, beforeEach } from 'vitest'
import { beginTask, endTask, tasksState, withTask } from '../composables/tasks'

describe('tasks', () => {
  beforeEach(() => {
    tasksState.items.splice(0, tasksState.items.length)
  })

  it('begin/end 增删任务条目', () => {
    const id = beginTask('导出数据')
    expect(tasksState.items).toHaveLength(1)
    expect(tasksState.items[0].label).toBe('导出数据')
    endTask(id)
    expect(tasksState.items).toHaveLength(0)
  })

  it('withTask 正常完成自动清理', async () => {
    const r = await withTask('备份', async () => 'ok')
    expect(r).toBe('ok')
    expect(tasksState.items).toHaveLength(0)
  })

  it('withTask 抛错也清理（finally）且异常上抛', async () => {
    await expect(withTask('坏任务', async () => {
      throw new Error('boom')
    })).rejects.toThrow('boom')
    expect(tasksState.items).toHaveLength(0)
  })

  it('取消回调置位 isCancelled', async () => {
    let observed: boolean | undefined
    await withTask(
      '可取消',
      async (isCancelled) => {
        // 模拟外部点 ✕ 后 fn 内部读到取消态
        observed = isCancelled()
      },
      (setCancelled) => setCancelled()
    )
    expect(observed).toBe(true)
  })
})
