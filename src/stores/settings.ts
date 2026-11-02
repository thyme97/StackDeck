import { defineStore } from 'pinia'
import { invoke } from '../api/client'
import { setLocale } from '../i18n'
import type { AppInfo, AppSettings } from '../types'

export const useSettingsStore = defineStore('settings', {
  state: () => ({
    settings: { theme: 'dark', locale: 'zh', refreshSec: 5 } as AppSettings,
    appInfo: null as AppInfo | null,
    loaded: false
  }),
  actions: {
    async init() {
      this.settings = await invoke<AppSettings>('get_settings')
      this.applyTheme()
      setLocale(this.settings.locale)
      this.loaded = true
      invoke<AppInfo>('app_info').then((info) => (this.appInfo = info))
      // 跟随系统主题
      window
        .matchMedia('(prefers-color-scheme: dark)')
        .addEventListener('change', () => {
          if (this.settings.theme === 'system') this.applyTheme()
        })
    },
    // 导入配置后重拉（不重复注册 matchMedia 监听）
    async reload() {
      this.settings = await invoke<AppSettings>('get_settings')
      this.applyTheme()
      setLocale(this.settings.locale)
    },
    async save(patch: Partial<AppSettings>) {
      this.settings = { ...this.settings, ...patch }
      await invoke('save_settings', { settings: this.settings })
      this.applyTheme()
      setLocale(this.settings.locale)
    },
    applyTheme() {
      const t = this.settings.theme
      const dark =
        t === 'dark' ||
        (t === 'system' &&
          window.matchMedia('(prefers-color-scheme: dark)').matches)
      document.documentElement.dataset.theme = dark ? 'dark' : 'light'
      document.documentElement.dataset.uiScale = this.settings.uiScale || 'standard'
      const accent = (this.settings.accentColor || '').trim()
      const root = document.documentElement
      if (/^#[0-9a-fA-F]{6}$/.test(accent)) root.style.setProperty('--accent', accent)
      else root.style.removeProperty('--accent')
    }
  }
})
