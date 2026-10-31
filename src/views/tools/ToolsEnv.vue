<script setup lang="ts">
// 环境：npm / Composer 镜像源切换 + npm 全局包列表
import { onMounted, ref, watch } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { errText } from '../../utils'
import { t } from '../../i18n'

const toasts = useToastStore()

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
})

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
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
        <div v-for="g in npmPkgs" :key="g.name" style="display: flex; gap: 10px; padding: 2px 0">
          <span style="font-weight: 600">{{ g.name }}</span>
          <span class="muted">{{ g.version }}</span>
        </div>
      </div>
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
