<script setup lang="ts">
// 全局命令面板（⌘K）：服务启停 / 页面导航 / 站点打开 / 主题切换
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import { invoke } from '../api/client'
import { useServicesStore } from '../stores/services'
import { useSitesStore } from '../stores/sites'
import { useSettingsStore } from '../stores/settings'
import { useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'
import { TOOL_CATS } from '../toolsRegistry'

const emit = defineEmits<{ close: [] }>()
const router = useRouter()
const services = useServicesStore()
const sitesStore = useSitesStore()
const settings = useSettingsStore()
const toasts = useToastStore()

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

// M51：项目条目（懒加载；运行中=停止，未运行=启动）
const projectItems = ref<Item[]>([])
onMounted(async () => {
  try {
    const list = await invoke<{ id: string; name: string; path: string; running: { pid: number } | null }[]>('get_projects')
    const out: Item[] = []
    for (const p of list) {
      out.push({
        id: 'proj:' + p.id,
        icon: '▶',
        label: p.running ? `${p.name}（运行中 · 停止）` : p.name,
        category: t('palette.catProjects'),
        keywords: `project 项目 dev ${p.name} ${p.path}`,
        run: async () => {
          try {
            if (p.running) {
              await invoke('stop_project', { id: p.id })
              toasts.success(t('projects.stopped') + ': ' + p.name)
            } else {
              await invoke('start_project', { id: p.id })
              toasts.success(t('projects.started') + ': ' + p.name)
            }
          } catch (e) {
            toasts.error(errText(e))
          }
        }
      })
    }
    projectItems.value = out
  } catch {
    /* 项目目录不可用时静默 */
  }
})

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
  list.push(...projectItems.value)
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
          // r17-49：启动/停止/重启结果提示（原静默执行——用户无从知晓成败）
          try {
            await services.act(s.id, act)
            toasts.success(`${label} ${s.id} ✓`)
          } catch (e) {
            toasts.error(errText(e))
          }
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
  // 工具箱子项（36 工具直达，URL 深链 ?cat=&sub=）
  const win = settings.appInfo?.os === 'windows'
  for (const c of TOOL_CATS) {
    for (const st of c.subs) {
      if (win && st.macOnly) continue // WIN-W6：与工具箱侧边栏同策略
      list.push({
        id: `tool:${c.id}:${st.key}`,
        icon: 'wrench',
        label: st.label(),
        category: t('palette.catTools'),
        keywords: `${st.label()} ${st.desc()} ${c.label()} tool ${c.id} ${st.key}`,
        run: () => router.push({ path: '/tools', query: { cat: c.id, sub: st.key } })
      })
    }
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
    id: 'act:checkup',
    icon: '🩺',
    label: t('palette.runCheckup'),
    category: t('palette.catActions'),
    keywords: 'checkup health score 体检 健康分 立即',
    run: async () => {
      try {
        const r = await invoke<{ score: number }>('run_diagnostics')
        toasts.success(t('palette.checkupDone', { score: r.score }))
      } catch {
        toasts.error(t('palette.checkupFail'))
      }
      router.push('/checkup')
    }
  })
  list.push({
    id: 'act:bundle',
    icon: '📦',
    label: t('palette.supportBundle'),
    category: t('palette.catActions'),
    keywords: 'support bundle diagnostic 诊断包 支持 排障 log',
    run: async () => {
      try {
        await invoke<string>('support_bundle')
        toasts.success(t('checkup.bundleDone'))
      } catch {
        toasts.error(t('palette.checkupFail'))
      }
      router.push('/checkup')
    }
  })
  list.push({
    id: 'act:aggBundle',
    icon: '🧬',
    label: t('checkup.aggBundle'),
    category: t('palette.catActions'),
    keywords: 'aggregate bundle diagnostic json 聚合 诊断 AI',
    run: async () => {
      try {
        const path = await invoke<string>('diagnostic_bundle')
        toasts.success(`${t('checkup.aggBundleDone')}: ${path.split('/').pop()}`)
      } catch {
        toasts.error(t('palette.checkupFail'))
      }
      router.push('/checkup')
    }
  })
  list.push({
    id: 'act:dataDir',
    icon: '📂',
    label: t('settings.openDataDir'),
    category: t('palette.catActions'),
    keywords: 'data directory folder 数据目录 打开 finder',
    run: async () => {
      try {
        await invoke('open_data_dir')
      } catch (e) {
        toasts.error(errText(e))
      }
    }
  })
  list.push({
    id: 'act:cleanReports',
    icon: '🧹',
    label: t('checkup.cleanOld'),
    category: t('palette.catActions'),
    keywords: 'clean reports cleanup 清理 旧报告 体检',
    run: async () => {
      try {
        const r = await invoke<{ removed: number; freedBytes: number }>('cleanup_old_reports')
        toasts.success(t('checkup.cleanOldDone', { n: r.removed, mb: (r.freedBytes / 1024 / 1024).toFixed(1) }))
      } catch (e) {
        toasts.error(errText(e))
      }
    }
  })
  list.push({
    id: 'act:weekly',
    icon: '📈',
    label: t('palette.weekly'),
    category: t('palette.catActions'),
    keywords: 'weekly report health 周报 健康 报告',
    run: async () => {
      try {
        const p = await invoke<string>('health_weekly_export')
        toasts.success(t('checkup.weeklyExported') + ': ' + p)
      } catch (e) {
        toasts.error(errText(e))
      }
      router.push('/checkup')
    }
  })
  list.push({
    id: 'act:copyMcp',
    icon: '🤖',
    label: t('palette.copyMcp'),
    category: t('palette.catActions'),
    keywords: 'mcp config copy ai 配置 复制',
    run: async () => {
      const cfg = JSON.stringify(
        { mcpServers: { stackdeck: { command: settings.appInfo?.mcpCommand ?? '/Applications/StackDeck.app/Contents/MacOS/stackdeck', args: ['--mcp'] } } },
        null,
        2
      )
      try {
        await navigator.clipboard.writeText(cfg)
      } catch {
        await invoke('copy_text', { text: cfg })
      }
      toasts.success(t('settings.mcpCopied'))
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
  const hits = items.value.filter((it) => {
    const hay = (it.label + ' ' + it.keywords + ' ' + it.category).toLowerCase()
    return terms.every((term) => hay.includes(term))
  })
  // 最近使用优先（稳定排序：命中顺序内，recent 的排前面）
  const recent = recentIds()
  return [...hits].sort(
    (a, b) => Number(recent.includes(b.id)) - Number(recent.includes(a.id))
  )
})

// ---- 分组渲染：按 category 聚合，保持过滤后的顺序 ----
interface Group {
  label: string
  items: Item[]
  // 组内第一项在扁平列表中的下标（键盘导航用）
  offset: number
}
const grouped = computed<Group[]>(() => {
  const out: Group[] = []
  let cur: Group | null = null
  filtered.value.forEach((it, i) => {
    if (!cur || cur.label !== it.category) {
      cur = { label: it.category, items: [], offset: i }
      out.push(cur)
    }
    cur.items.push(it)
  })
  return out
})

// ---- 最近使用（localStorage，最多 8 条）----
const RECENT_KEY = 'stackdeck.paletteRecent'
function recentIds(): string[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY)
    const arr = raw ? (JSON.parse(raw) as string[]) : []
    return Array.isArray(arr) ? arr : []
  } catch {
    return []
  }
}
function pushRecent(id: string) {
  try {
    const next = [id, ...recentIds().filter((x) => x !== id)].slice(0, 8)
    localStorage.setItem(RECENT_KEY, JSON.stringify(next))
  } catch {
    /* localStorage 不可用则跳过 */
  }
}
const recentItems = computed<Item[]>(() => {
  if (query.value.trim()) return []
  const byId = new Map(items.value.map((it) => [it.id, it]))
  return recentIds()
    .map((id) => byId.get(id))
    .filter((it): it is Item => !!it)
    .slice(0, 5)
})

watch(filtered, () => (active.value = 0))
watch(query, () => {
  // 首次搜索时懒加载站点数据
  if (sitesStore.sites.length === 0 && !sitesStore.loaded) {
    sitesStore.load().catch(() => {})
  }
})

function runItem(it: Item) {
  pushRecent(it.id)
  emit('close')
  // r17-49：调色板动作失败不再静默（console.warn 用户不可见）——统一 toast 报错
  Promise.resolve(it.run()).catch((e) => toasts.error(errText(e)))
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
        <!-- 最近使用（仅空查询时展示） -->
        <template v-if="recentItems.length && !query.trim()">
          <div class="pal-group">🕘 {{ t('palette.recent') }}</div>
          <button
            v-for="it in recentItems"
            :key="'r-' + it.id"
            class="pal-item"
            :class="{ active: filtered.indexOf(it) === active }"
            @mouseenter="active = filtered.indexOf(it)"
            @click="runItem(it)"
          >
            <span class="pal-icon">{{ it.icon }}</span>
            <span class="pal-label">{{ it.label }}</span>
            <span class="pal-cat">{{ it.category }}</span>
          </button>
        </template>
        <template v-for="g in grouped" :key="g.label">
          <div class="pal-group">{{ g.label }}</div>
          <button
            v-for="it in g.items"
            :key="it.id"
            class="pal-item"
            :class="{ active: filtered.indexOf(it) === active }"
            @mouseenter="active = filtered.indexOf(it)"
            @click="runItem(it)"
          >
            <span class="pal-icon">{{ it.icon }}</span>
            <span class="pal-label">{{ it.label }}</span>
            <span class="pal-cat">{{ it.category }}</span>
          </button>
        </template>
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
.pal-group {
  padding: 7px 14px 3px;
  font-size: 10.5px;
  font-weight: 700;
  color: var(--text-3);
  letter-spacing: 0.3px;
}
</style>
