// confirm composable：确认/输入弹窗的 promise resolve 语义与重叠弹窗防悬挂
import { describe, expect, it } from 'vitest'
import { confirmDialog, confirmState, promptDialog, promptState, resolveConfirm, resolvePrompt } from '../composables/confirm'

describe('confirmDialog', () => {
  it('resolveConfirm(true) 兑现 true 并关弹窗', async () => {
    const p = confirmDialog('确定删除？')
    expect(confirmState.open).toBe(true)
    expect(confirmState.message).toBe('确定删除？')
    resolveConfirm(true)
    await expect(p).resolves.toBe(true)
    expect(confirmState.open).toBe(false)
  })

  it('resolveConfirm(false) 兑现 false', async () => {
    const p = confirmDialog('覆盖？')
    resolveConfirm(false)
    await expect(p).resolves.toBe(false)
  })

  it('重叠弹窗：旧 promise 立即按取消兑现（防悬挂）', async () => {
    const p1 = confirmDialog('第一问')
    const p2 = confirmDialog('第二问')
    await expect(p1).resolves.toBe(false)
    expect(confirmState.message).toBe('第二问')
    resolveConfirm(true)
    await expect(p2).resolves.toBe(true)
  })
})

describe('promptDialog', () => {
  it('resolvePrompt 传递输入并关弹窗', async () => {
    const p = promptDialog('输入名称')
    expect(promptState.open).toBe(true)
    expect(promptState.value).toBe('')
    promptState.value = 'abc'
    resolvePrompt('abc')
    await expect(p).resolves.toBe('abc')
    expect(promptState.open).toBe(false)
  })

  it('取消 = null', async () => {
    const p = promptDialog('再输入')
    resolvePrompt(null)
    await expect(p).resolves.toBeNull()
  })

  it('重叠输入弹窗：旧 promise 立即 null', async () => {
    const p1 = promptDialog('第一问')
    const p2 = promptDialog('第二问')
    await expect(p1).resolves.toBeNull()
    resolvePrompt('x')
    await expect(p2).resolves.toBe('x')
  })
})
