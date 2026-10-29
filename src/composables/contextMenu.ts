// 轻量右键菜单（应用内实现，WKWebView 无原生菜单）
import { reactive } from 'vue'

export interface ContextMenuItem {
  label: string
  danger?: boolean
  action: () => void | Promise<void>
}

interface CtxState {
  open: boolean
  x: number
  y: number
  items: ContextMenuItem[]
}

export const ctxState = reactive<CtxState>({
  open: false,
  x: 0,
  y: 0,
  items: []
})

export function showContextMenu(e: MouseEvent, items: ContextMenuItem[]) {
  e.preventDefault()
  e.stopPropagation()
  ctxState.x = e.clientX
  ctxState.y = e.clientY
  ctxState.items = items
  ctxState.open = true
}

export function closeContextMenu() {
  ctxState.open = false
  ctxState.items = []
}

export async function runContextItem(item: ContextMenuItem) {
  closeContextMenu()
  await item.action()
}
