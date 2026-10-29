import { defineStore } from 'pinia'
import { invoke } from '../api/client'
import { useToastStore } from './services'
import { t } from '../i18n'
import type { MkcertInfo, Site } from '../types'

export const useSitesStore = defineStore('sites', {
  state: () => ({
    sites: [] as Site[],
    mkcert: {
      installed: false,
      path: null,
      caroot: null,
      certs: []
    } as MkcertInfo,
    loaded: false
  }),
  actions: {
    async load() {
      this.sites = await invoke<Site[]>('get_sites')
      this.mkcert = await invoke<MkcertInfo>('mkcert_info')
      this.loaded = true
    },
    async save(site: Site, syncHosts: boolean) {
      const toasts = useToastStore()
      const saved = await invoke<Site>('save_site', { site, syncHosts })
      toasts.success(t('sites.saved'))
      await this.load()
      return saved
    },
    async remove(id: string, syncHosts: boolean) {
      const toasts = useToastStore()
      await invoke('delete_site', { id, syncHosts })
      toasts.success(t('sites.deleted'))
      await this.load()
    },
    async toggle(id: string) {
      await invoke('toggle_site', { id })
      await this.load()
    },
    async reloadNginx() {
      const toasts = useToastStore()
      const out = await invoke<string>('reload_nginx')
      toasts.success(t('sites.reloaded', { out }))
    },
    async installCA() {
      const toasts = useToastStore()
      const out = await invoke<string>('mkcert_install_ca')
      toasts.success(t('sites.mkcertGenerated', { out }))
      await this.load()
    },
    async generateCert(domain: string) {
      const toasts = useToastStore()
      const out = await invoke<string>('mkcert_generate', { domain })
      toasts.success(t('sites.mkcertGenerated', { out }))
      await this.load()
    }
  }
})
