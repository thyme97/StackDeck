<script setup lang="ts">
// 全局命令面板（⌘K）：服务启停 / 页面导航 / 站点打开 / 主题切换
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { invoke } from '../api/client'
import { useServicesStore } from '../stores/services'
import { useSitesStore } from '../stores/sites'
import { useSettingsStore } from '../stores/settings'
import { t } from '../i18n'

const emit = defineEmits<{ close: [] }>()
const router = useRouter()
const services = useServicesStore()
const sitesStore = useSitesStore()
const settings = useSettingsStore()

const query = ref('')
const active = ref(0)
const listEl = ref<HTMLElement | null>(null)

interface Item {
  id: string
  icon: string
  label: string
  category: string
  keywords: string
  run: () => unknown
}

const items = computed<Item[]>(() => {
  const list: Item[] = []
  // 页面
  const pages: Array<[string, string, string, string]> = [
    ['/', 'grid', t('nav.overview'), 'overview dashboard 总览'],
    ['/services', 'stack', t('nav.services'), 'services 服务 nginx mysql redis'],
    ['/sites', 'site', t('nav.sites'), 'sites 站点 vhost domain'],
    ['/ports', 'port', t('nav.ports'), 'ports 端口 port kill'],
    ['/hosts', 'globe', t('nav.hosts'), 'hosts 域名解析'],
    ['/crontab', 'clock', t('nav.crontab'), 'crontab 计划任务 定时'],
    ['/tools', 'wrench', t('nav.tools'), 'tools 工具 json uuid base64 regex'],
    ['/settings', 'gear', t('nav.settings'), 'settings 设置 theme theme language']
  ]
  for (const [path, icon, label, kw] of pages) {
    list.push({
      id: 'nav' + path,
      icon,
      label,
      category: t('palette.catNavigate'),
      keywords: kw,
      run: () => router.push(path)
    })
  }
  // 服务操作（遵循设置里的可见性：null = 全部）
  const visible = settings.settings.enabledServices
  for (const s of services.flat) {
    if (s.kind !== 'service') continue
    if (visible != null && !visible.includes(s.id)) continue
    const acts: Array<['start' | 'stop' | 'restart', string, string]> = [
      ['start', t('svc.start'), '▶'],
      ['stop', t('svc.stop'), '■'],
      ['restart', t('svc.restart'), '↻']
    ]
    for (const [act, label, icon] of acts) {
      list.push({
        id: `svc:${act}:${s.id}`,
        icon,
        label: `${label} ${s.id}`,
        category: t('palette.catServices'),
        keywords: `${s.id} ${act} service brew`,
        run: async () => {
          await services.act(s.id, act)
        }
      })
    }
  }
  // 站点
  for (const s of sitesStore.sites) {
    list.push({
      id: 'site:' + s.id,
      icon: '🌐',
      label: `${t('sites.open')} ${s.domain}`,
      category: t('palette.catSites'),
      keywords: `${s.domain} site open 站点`,
      run: () => invoke('open_site_url', { domain: s.domain, port: s.port, ssl: s.ssl })
    })
  }
  // 全局操作
  list.push({
    id: 'act:theme',
    icon: '🌓',
    label: t('palette.toggleTheme'),
    category: t('palette.catActions'),
    keywords: 'theme dark light 主题 深色 浅色 toggle',
    run: () =>
      settings.save({ theme: settings.settings.theme === 'dark' ? 'light' : 'dark' })
  })
  list.push({
    id: 'act:refresh',
    icon: '⟳',
    label: t('palette.refreshAll'),
    category: t('palette.catActions'),
    keywords: 'refresh 刷新 reload',
    run: async () => {
      await services.load()
      await sitesStore.load()
    }
  })
  list.push({
    id: 'act:datadir',
    icon: '📂',
    label: t('settings.dataDir'),
    category: t('palette.catActions'),
    keywords: 'data dir 数据目录 finder',
    run: () => invoke('open_data_dir')
  })
  return list
})

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase()
  if (!q) return items.value
  const terms = q.split(/\s+/)
  return items.value.filter((it) => {
    const hay = (it.label + ' ' + it.keywords + ' ' + it.category).toLowerCase()
    return terms.every((term) => hay.includes(term))
  })
})

watch(filtered, () => (active.value = 0))
watch(query, () => {
  // 首次搜索时懒加载站点数据
  if (sitesStore.sites.length === 0 && !sitesStore.loaded) {
    sitesStore.load().catch(() => {})
  }
})

function runItem(it: Item) {
  emit('close')
  Promise.resolve(it.run()).catch((e) => console.warn('palette action failed', e))
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    emit('close')
  } else if (e.key === 'ArrowDown') {
    e.preventDefault()
    active.value = Math.min(active.value + 1, filtered.value.length - 1)
    scrollActive()
  } else if (e.key === 'ArrowUp') {
    e.preventDefault()
    active.value = Math.max(active.value - 1, 0)
    scrollActive()
  } else if (e.key === 'Enter') {
    const it = filtered.value[active.value]
    if (it) runItem(it)
  }
}

function scrollActive() {
  requestAnimationFrame(() => {
    const el = listEl.value?.querySelector('.pal-item.active')
    el?.scrollIntoView({ block: 'nearest' })
  })
}

const inputEl = ref<HTMLInputElement | null>(null)
onMounted(() => inputEl.value?.focus())
</script>

<template>
  <div class="pal-mask" @click.self="emit('close')" @keydown="onKey">
    <div class="pal">
      <input
        ref="inputEl"
        class="pal-input"
        v-model="query"
        :placeholder="t('palette.placeholder')"
        spellcheck="false"
      />
      <div class="pal-list" ref="listEl">
        <button
          v-for="(it, i) in filtered"
          :key="it.id"
          class="pal-item"
          :class="{ active: i === active }"
          @mouseenter="active = i"
          @click="runItem(it)"
        >
          <span class="pal-icon">{{ it.icon }}</span>
          <span class="pal-label">{{ it.label }}</span>
          <span class="pal-cat">{{ it.category }}</span>
        </button>
        <div v-if="!filtered.length" class="empty" style="padding: 20px 0">
          {{ t('palette.noResults') }}
        </div>
      </div>
      <div class="pal-foot">
        <kbd>↑↓</kbd> <kbd>↵</kbd> <kbd>esc</kbd>
      </div>
    </div>
  </div>
</template>

<style scoped>
.pal-mask {
  position: fixed;
  inset: 0;
  background: rgba(4, 6, 12, 0.55);
  backdrop-filter: blur(3px);
  z-index: 90;
  display: flex;
  justify-content: center;
  align-items: flex-start;
  padding-top: 12vh;
}
.pal {
  width: min(620px, 92vw);
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 14px;
  box-shadow: var(--shadow);
  overflow: hidden;
  display: flex;
  flex-direction: column;
}
.pal-input {
  border: none;
  outline: none;
  background: transparent;
  color: var(--text);
  font-size: 15px;
  padding: 15px 18px;
  border-bottom: 1px solid var(--border-soft);
}
.pal-list {
  max-height: 46vh;
  overflow-y: auto;
  padding: 6px;
}
.pal-item {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
  text-align: left;
  background: none;
  border: none;
  border-radius: 8px;
  padding: 8px 12px;
  cursor: pointer;
  color: var(--text);
  font-size: 13px;
}
.pal-item.active {
  background: color-mix(in srgb, var(--accent) 16%, transparent);
}
.pal-icon {
  width: 20px;
  text-align: center;
  flex: none;
}
.pal-label {
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pal-cat {
  font-size: 10.5px;
  color: var(--text-3);
  border: 1px solid var(--border);
  border-radius: 5px;
  padding: 1px 6px;
  flex: none;
}
.pal-foot {
  padding: 8px 14px;
  border-top: 1px solid var(--border-soft);
  display: flex;
  gap: 8px;
  font-size: 10.5px;
  color: var(--text-3);
}
kbd {
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 0 5px;
  font-size: 10px;
  font-family: inherit;
}
</style>
