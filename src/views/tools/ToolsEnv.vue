<script setup lang="ts">
// 环境：npm / Composer 镜像源切换 + npm 全局包列表
import { computed, onMounted, ref, watch } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { confirmDialog } from '../../composables/confirm'
import { t } from '../../i18n'

const toasts = useToastStore()
import { useSettingsStore } from '../../stores/settings'
const settingsStore = useSettingsStore()
const isWin = computed(() => settingsStore.appInfo?.os === 'windows')

const NPM_PRESETS = [
  { label: '官方', url: 'https://registry.npmjs.org/' },
  { label: '淘宝 npmmirror', url: 'https://registry.npmmirror.com' },
  { label: '腾讯云', url: 'https://mirrors.cloud.tencent.com/npm/' }
]
const COMPOSER_PRESETS = [
  { label: '官方 Packagist', url: 'https://packagist.org' },
  { label: '阿里云', url: 'https://mirrors.aliyun.com/composer/' },
  { label: '腾讯云', url: 'https://mirrors.cloud.tencent.com/composer/' }
]

const npmCurrent = ref('')
const composerCurrent = ref('')
const npmMissing = ref(false)
const composerMissing = ref(false)
const busy = ref(false)

async function load() {
  busy.value = true
  try {
    const npm = await invoke<{ current: string }>('registry_current_cmd', { tool: 'npm' })
    npmCurrent.value = npm.current
  } catch (e) {
    npmMissing.value = errText(e).includes('未找到')
    npmCurrent.value = ''
  }
  try {
    const composer = await invoke<{ current: string }>('registry_current_cmd', { tool: 'composer' })
    composerCurrent.value = composer.current
  } catch (e) {
    composerMissing.value = errText(e).includes('未找到')
    composerCurrent.value = ''
  } finally {
    busy.value = false
  }
}

// 一键组切换：国内全家桶（npm 淘宝 + Composer 阿里）/ 官方组
const GROUP_CN = { npm: 'https://registry.npmmirror.com', composer: 'https://mirrors.aliyun.com/composer/' }
const GROUP_OFFICIAL = { npm: 'https://registry.npmjs.org/', composer: 'https://packagist.org' }
async function switchGroup(kind: 'cn' | 'official') {
  const group = kind === 'cn' ? GROUP_CN : GROUP_OFFICIAL
  busy.value = true
  try {
    await invoke('registry_set_cmd', { tool: 'npm', url: group.npm })
    await invoke('registry_set_cmd', { tool: 'composer', url: group.composer })
    toasts.success(`✓ ${t(kind === 'cn' ? 'tools.groupCn' : 'tools.groupOfficial')}`)
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

async function setRegistry(tool: 'npm' | 'composer', url: string) {
  const current = tool === 'npm' ? npmCurrent.value : composerCurrent.value
  if (current === url) {
    toasts.push(t('tools.alreadyCurrent'), 'info')
    return
  }
  busy.value = true
  try {
    await invoke('registry_set_cmd', { tool, url })
    toasts.success(`✓ ${tool} → ${url}`)
    await load()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    busy.value = false
  }
}

onMounted(() => {
  load()
  if (!props.sub || props.sub === 'npmGlobals') loadGlobals()
  laLoad()
})

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
// LaunchAgents 自启动清单（F10）
interface LaInfo {
  label: string
  path: string
  scope: string
  program: string
  run_at_load: boolean
  keep_alive: boolean
  running_pid: number | null
  last_exit: number | null
}
const laAgents = ref<LaInfo[]>([])
const laLoading = ref(false)

async function laLoad() {
  laLoading.value = true
  try {
    laAgents.value = await invoke<LaInfo[]>('launch_agents')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    laLoading.value = false
  }
}

const pick = (k: string) => !props.sub || props.sub === k
// sub 切到 npmGlobals 时懒加载（组件实例复用，onMounted 不会重跑）
watch(() => props.sub, (sub) => {
  if (sub === 'npmGlobals' && !npmPkgs.value.length && !globalsLoading.value) loadGlobals()
})


// 全局包（npm + Composer）
interface PkgInfo {
  name: string
  version: string
}
const npmPkgs = ref<PkgInfo[]>([])
const npmPkgsMissing = ref(false)
const composerPkgs = ref<PkgInfo[]>([])
const composerPkgMissing = ref(false)
const globalsLoading = ref(false)
const npmUpBusy = ref<string>('')
const npmUpOut = ref('')

async function npmUpgrade(name: string) {
  if (!(await confirmDialog(t('env.upgradeConfirm', { name })))) return
  npmUpBusy.value = name
  try {
    npmUpOut.value = await invoke<string>('npm_globals_upgrade', { names: [name] })
    toasts.success(t('env.upgraded', { name }))
    await loadGlobals()
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    npmUpBusy.value = ''
  }
}


async function loadGlobals() {
  globalsLoading.value = true
  try {
    npmPkgs.value = await invoke<PkgInfo[]>('npm_globals_cmd')
    npmPkgsMissing.value = false
  } catch (e) {
    npmPkgsMissing.value = true
    if (!/未找到 npm/.test(errText(e))) toasts.error(errText(e))
  }
  try {
    composerPkgs.value = await invoke<PkgInfo[]>('composer_globals_cmd')
    composerPkgMissing.value = false
  } catch (e) {
    composerPkgMissing.value = true
    if (!/未找到 Composer/.test(errText(e))) toasts.error(errText(e))
  } finally {
    globalsLoading.value = false
  }
}
</script>

<template>
  <div class="grid-2" style="align-items: start">
    <div v-if="pick('npmRegistry')" class="card">
      <h3>npm 镜像源</h3>
      <div style="display: flex; gap: 8px; margin-bottom: 10px; flex-wrap: wrap">
        <button class="btn sm primary" :disabled="busy" @click="switchGroup('cn')">{{ t('tools.groupCn') }}</button>
        <button class="btn sm" :disabled="busy" @click="switchGroup('official')">{{ t('tools.groupOfficial') }}</button>
      </div>
      <div v-if="npmMissing" class="muted" style="font-size: 12px">{{ t('tools.deskOnly') }}（未找到 npm）</div>
      <template v-else>
        <div class="mono muted" style="font-size: 11.5px; margin-bottom: 8px; word-break: break-all">
          {{ npmCurrent || '—' }}
        </div>
        <div style="display: flex; flex-direction: column; gap: 6px">
          <button
            v-for="p in NPM_PRESETS"
            :key="p.url"
            class="btn sm"
            :class="npmCurrent === p.url ? 'primary' : ''"
            :disabled="busy"
            style="justify-content: flex-start; text-align: left"
            @click="setRegistry('npm', p.url)"
          >
            {{ p.label }}
            <span v-if="npmCurrent === p.url" class="tag ok" style="font-size: 10px">✓ {{ t('tools.inUse') }}</span>
            <span class="mono muted" style="font-size: 10px; margin-left: 6px">{{ p.url }}</span>
          </button>
        </div>
      </template>
    </div>

    <div v-if="pick('composerRegistry')" class="card">
      <h3>Composer 镜像源</h3>
      <div v-if="composerMissing" class="muted" style="font-size: 12px">未找到 Composer</div>
      <template v-else>
        <div class="mono muted" style="font-size: 11.5px; margin-bottom: 8px; word-break: break-all">
          {{ composerCurrent || '—' }}
        </div>
        <div style="display: flex; flex-direction: column; gap: 6px">
          <button
            v-for="p in COMPOSER_PRESETS"
            :key="p.url"
            class="btn sm"
            :class="composerCurrent === p.url ? 'primary' : ''"
            :disabled="busy"
            style="justify-content: flex-start; text-align: left"
            @click="setRegistry('composer', p.url)"
          >
            {{ p.label }}
            <span v-if="composerCurrent === p.url" class="tag ok" style="font-size: 10px">✓ {{ t('tools.inUse') }}</span>
            <span class="mono muted" style="font-size: 10px; margin-left: 6px">{{ p.url }}</span>
          </button>
        </div>
      </template>
    </div>

    <!-- LaunchAgents 清单（F10） -->
    <div v-if="pick('launchAgents') && !isWin" class="card" style="grid-column: 1 / -1">
      <h3>{{ t('la.title') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('la.hint') }}</div>
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <button class="btn sm primary" :disabled="laLoading" @click="laLoad">
          <span v-if="laLoading" class="spin"></span>
          {{ t('common.refresh') }}
        </button>
        <span class="muted" style="font-size: 11px; align-self: center">{{ laAgents.length }} {{ t('la.count') }}</span>
      </div>
      <div v-if="laAgents.length" class="log-box mono" style="padding: 0; max-height: 360px; overflow: auto">
        <div v-for="a in laAgents" :key="a.path" style="display: flex; gap: 8px; align-items: center; padding: 5px 10px; border-bottom: 1px solid color-mix(in srgb, var(--line) 45%, transparent); font-size: 11px">
          <span class="tag" :class="a.scope === 'user' ? 'info' : ''" style="font-size: 9px; padding: 1px 6px; flex-shrink: 0">{{ a.scope }}</span>
          <span style="flex-shrink: 0">{{ a.label }}</span>
          <span class="muted" style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap" :title="a.program">{{ a.program || '—' }}</span>
          <span style="flex: 1"></span>
          <span v-if="a.keep_alive" class="tag" style="font-size: 9px; padding: 1px 6px">KeepAlive</span>
          <span v-if="a.run_at_load" class="tag" style="font-size: 9px; padding: 1px 6px">RunAtLoad</span>
          <span v-if="a.running_pid" class="tag ok" style="font-size: 9px; padding: 1px 6px">pid {{ a.running_pid }}</span>
          <span v-else-if="a.last_exit !== null && a.last_exit !== 0" class="tag danger" style="font-size: 9px; padding: 1px 6px">exit {{ a.last_exit }}</span>
        </div>
      </div>
      <div v-else class="muted" style="font-size: 11px; padding: 10px 0">{{ laLoading ? t('common.loading') : t('la.empty') }}</div>
    </div>

    <div v-if="pick('npmGlobals')" class="card" style="grid-column: 1 / -1">
      <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 4px">
        <h3 style="margin: 0">{{ t('tools.globals') }}</h3>
        <span style="flex: 1"></span>
        <button class="btn sm" :disabled="globalsLoading" @click="loadGlobals">
          <span v-if="globalsLoading" class="spin"></span>
          {{ t('common.refresh') }}
        </button>
      </div>
      <div class="section-label">npm</div>
      <div v-if="npmPkgsMissing" class="muted" style="font-size: 12px">未找到 npm（nvm 安装需登录 shell PATH 支持）</div>
      <div v-else-if="!npmPkgs.length && !globalsLoading" class="empty" style="padding: 10px 0">{{ t('common.none') }}</div>
      <div v-else class="log-box mono" style="max-height: 200px; font-size: 12px">
        <div v-for="g in npmPkgs" :key="g.name" style="display: flex; gap: 10px; padding: 2px 0; align-items: center">
          <span style="font-weight: 600">{{ g.name }}</span>
          <span class="muted">{{ g.version }}</span>
          <span style="flex: 1"></span>
          <button class="btn sm" style="font-size: 9px; padding: 1px 8px" :disabled="npmUpBusy !== ''" @click="npmUpgrade(g.name)">
            <span v-if="npmUpBusy === g.name" class="spin"></span>
            ↑ {{ t('env.upgrade') }}
          </button>
        </div>
      </div>
      <div v-if="npmUpOut" class="log-box mono" style="max-height: 140px; font-size: 11px; margin-top: 6px; white-space: pre-wrap; word-break: break-all">{{ npmUpOut }}</div>
      <div class="section-label" style="margin-top: 12px">Composer</div>
      <div v-if="composerPkgMissing" class="muted" style="font-size: 12px">未找到 Composer</div>
      <div v-else-if="!composerPkgs.length && !globalsLoading" class="empty" style="padding: 10px 0">{{ t('common.none') }}</div>
      <div v-else class="log-box mono" style="max-height: 200px; font-size: 12px">
        <div v-for="g in composerPkgs" :key="g.name" style="display: flex; gap: 10px; padding: 2px 0">
          <span style="font-weight: 600">{{ g.name }}</span>
          <span class="muted">{{ g.version }}</span>
        </div>
      </div>
    </div>
  </div>
</template>
