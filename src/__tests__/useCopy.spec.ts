// useCopy：navigator.clipboard 优先、失败回退 invoke('copy_text')（WIN-COPY 契约）
// vitest node 环境：pinia 手动激活；invoke 走浏览器 mock 分支（copy_text case）
import { describe, expect, it, beforeEach } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { useCopy } from '../composables/useCopy'
import { useToastStore } from '../stores/services'

describe('useCopy', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('clipboard.writeText 成功时直接写入并弹成功 toast', async () => {
    const seen: string[] = []
    Object.assign(navigator, {
      clipboard: { writeText: async (t: string) => { seen.push(t) } }
    })
    const { copy } = useCopy()
    await copy('hello')
    expect(seen).toEqual(['hello'])
    expect(useToastStore().items.some((x) => x.kind === 'success')).toBe(true)
  })

  it('writeText 抛错回退 invoke copy_text，不中断且仍报成功', async () => {
    Object.assign(navigator, {
      clipboard: { writeText: async () => { throw new Error('denied') } }
    })
    const { copy } = useCopy()
    await expect(copy('fallback')).resolves.toBeUndefined()
    expect(useToastStore().items.some((x) => x.kind === 'success')).toBe(true)
  })
})
