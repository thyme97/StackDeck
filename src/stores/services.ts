import { defineStore } from 'pinia'
import { invoke } from '../api/client'
import type { ActionResult, CatalogGroup, ServiceInfo } from '../types'

export const useServicesStore = defineStore('services', {
  state: () => ({
    groups: [] as CatalogGroup[],
    loading: false,
    lastUpdated: 0,
    busy: {} as Record<string, boolean>,
    // 健康历史：每次目录轮询记录各服务 running 采样（最新在右，最多 40 次）
    health: {} as Record<string, boolean[]>
  }),
  getters: {
    flat(): ServiceInfo[] {
      return this.groups.flatMap((g) => g.services)
    },
    byId(): (id: string) => ServiceInfo | undefined {
      return (id: string) => this.flat.find((s) => s.id === id)
    },
    runningCount(): number {
      return this.flat.filter((s) => s.running).length
    },
    serviceCount(): number {
      return this.flat.length
    },
    brewAvailable(): boolean {
      return this.flat.some((s) => s.brewState !== 'no_brew')
    },
    listeningCount(): number {
      return new Set(this.flat.flatMap((s) => s.listeningPorts)).size
    }
  },
  actions: {
    async load() {
      this.loading = true
      try {
        this.groups = await invoke<CatalogGroup[]>('get_catalog')
        this.lastUpdated = Date.now()
        for (const s of this.flat) {
          const arr = this.health[s.id] ?? (this.health[s.id] = [])
          arr.push(s.running)
          if (arr.length > 40) arr.shift()
        }
      } finally {
        this.loading = false
      }
    },
    async refreshVersions() {
      await invoke('refresh_versions')
      await this.load()
    },
    async act(id: string, action: 'start' | 'stop' | 'restart') {
      this.busy[id] = true
      try {
        const r = await invoke<ActionResult>('service_action', { id, action })
        if (!r.ok) throw new Error(r.output || 'action failed')
        await this.load()
        return r.output
      } finally {
        delete this.busy[id]
      }
    }
  }
})

export interface ToastAction {
  label: string
  run: () => void | Promise<void>
}

export const useToastStore = defineStore('toast', {
  state: () => ({
    items: [] as { id: number; text: string; kind: string; action?: ToastAction }[]
  }),
  actions: {
    push(text: string, kind = 'info', action?: ToastAction) {
      const id = Date.now() + Math.random()
      this.items.push({ id, text, kind, action })
      setTimeout(
        () => {
          this.items = this.items.filter((x) => x.id !== id)
        },
        action ? 6000 : 4200
      )
    },
    success(text: string) {
      this.push(text, 'success')
    },
    error(text: string) {
      this.push(text, 'error')
    }
  }
})
