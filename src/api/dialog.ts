// 原生文件/目录对话框封装（浏览器 mock 模式返回 null）
import { open, save } from '@tauri-apps/plugin-dialog'
import { isTauri } from './client'

export async function pickDirectory(): Promise<string | null> {
  if (!isTauri) return null
  const r = await open({ directory: true, multiple: false, title: '选择目录' })
  return typeof r === 'string' ? r : null
}

export async function pickFile(): Promise<string | null> {
  if (!isTauri) return null
  const r = await open({ directory: false, multiple: false, title: '选择文件' })
  return typeof r === 'string' ? r : null
}

export async function saveFileDialog(defaultName: string, filters?: { name: string; extensions: string[] }[]): Promise<string | null> {
  if (!isTauri) return null
  const r = await save({ defaultPath: defaultName, filters })
  return typeof r === 'string' ? r : null
}
