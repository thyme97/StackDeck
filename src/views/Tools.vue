<script setup lang="ts">
// 工具箱：左侧工具树（分类 → 子工具）+ 右侧全宽工作区
import { computed, markRaw, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { t } from '../i18n'
import { TOOL_CATS, type ToolCat, type ToolSub } from '../toolsRegistry'
import { useSettingsStore } from '../stores/settings'
import ToolsEncode from './tools/ToolsEncode.vue'
import ToolsCrypto from './tools/ToolsCrypto.vue'
import ToolsGenerate from './tools/ToolsGenerate.vue'
import ToolsConvert from './tools/ToolsConvert.vue'
import ToolsNetwork from './tools/ToolsNetwork.vue'
import ToolsFile from './tools/ToolsFile.vue'
import ToolsSqlite from './tools/ToolsSqlite.vue'
import ToolsEnv from './tools/ToolsEnv.vue'
import ToolsDotenv from './tools/ToolsDotenv.vue'
import ToolsBrew from './tools/ToolsBrew.vue'
import ToolsCache from './tools/ToolsCache.vue'
import ToolsClipboard from './tools/ToolsClipboard.vue'
import ToolsDocker from './tools/ToolsDocker.vue'
import ToolsHttp from './tools/ToolsHttp.vue'
import ToolsDiff from './tools/ToolsDiff.vue'
import ToolsJsonYaml from './tools/ToolsJsonYaml.vue'
import ToolsJson2Ts from './tools/ToolsJson2Ts.vue'
import ToolsContrast from './tools/ToolsContrast.vue'
import ToolsTextStats from './tools/ToolsTextStats.vue'
import ToolsShare from './tools/ToolsShare.vue'

type Cat = string
const cat = ref<Cat>('encode')
const sub = ref('')

// 密度偏好（UI 层面，localStorage 即可；wide=单列全宽，comfort=双栏）
const density = ref<'wide' | 'comfort'>(
  (localStorage.getItem('toolsDensity') as 'wide' | 'comfort') || 'wide'
)
function toggleDensity() {
  density.value = density.value === 'wide' ? 'comfort' : 'wide'
  localStorage.setItem('toolsDensity', density.value)
}

const COMP: Record<string, unknown> = {
  encode: markRaw(ToolsEncode),
  crypto: markRaw(ToolsCrypto),
  generate: markRaw(ToolsGenerate),
  convert: markRaw(ToolsConvert),
  network: markRaw(ToolsNetwork),
  file: markRaw(ToolsFile),
  env: markRaw(ToolsEnv),
  clipboard: markRaw(ToolsClipboard),
  containers: markRaw(ToolsDocker)
}
type ToolCatView = ToolCat & { comp: unknown }
const settings = useSettingsStore()
// WIN-W6：Windows 隐藏 macOnly 子工具（brew 维护等），侧边栏/搜索/深链一并过滤
const isWin = computed(() => settings.appInfo?.os === 'windows')
const cats = computed<ToolCatView[]>(() =>
  TOOL_CATS.map((c) => ({
    ...c,
    subs: c.subs.filter((s) => !(isWin.value && s.macOnly)),
    comp: COMP[c.id] ?? ToolsEncode
  }))
)

const route = useRoute()
const router = useRouter()
const current = () => cats.value.find((c) => c.id === cat.value)!
const activeSubLabel = () => current().subs.find((x) => x.key === sub.value)?.label() ?? ''
const activeSubDesc = () => current().subs.find((x) => x.key === sub.value)?.desc() ?? ''
function select(c: Cat, key: string) {
  cat.value = c
  sub.value = key
  // 深链回写（?cat=&sub=），供 ⌘K/浏览器直达
  router.replace({ query: { cat: c, sub: key } }).catch(() => {})
}
watch(cat, () => {
  if (!sub.value) {
    sub.value = current().subs[0]?.key ?? ''
  }
})
// WIN-W6：appInfo 晚到使 macOnly 过滤生效时，若当前 sub 已被滤掉则回落首个可用子项
watch(isWin, () => {
  const c = current()
  if (c && !c.subs.some((x) => x.key === sub.value)) {
    sub.value = c.subs[0]?.key ?? ''
  }
})
// 初始化与外部跳转：query 优先，非法回落第一个分类
function applyQuery() {
  const qc = route.query.cat as string | undefined
  const qs = route.query.sub as string | undefined
  const c = cats.value.find((x) => x.id === qc)
  if (c) {
    cat.value = c.id
    const s = qs || c.subs[0]?.key || ''
    // 深链子项可能被平台过滤（WIN-W6 macOnly），非法时回落该分类首个可用子项
    sub.value = c.subs.some((x) => x.key === s) ? s : (c.subs[0]?.key ?? '')
  } else if (qc === undefined) {
    cat.value = cats.value[0].id
    sub.value = cats.value[0].subs[0]?.key ?? ''
  }
}
watch(() => route.query, applyQuery, { immediate: true })

// 搜索过滤：跨分类匹配工具名/描述，命中分类自动展开
const query = ref('')
const hit = (st: ToolSub) => {
  const q = query.value.trim().toLowerCase()
  if (!q) return true
  return st.label().toLowerCase().includes(q) || st.desc().toLowerCase().includes(q)
}
const visibleCats = () => {
  if (!query.value.trim()) return cats.value
  return cats.value.filter((c) => c.subs.some(hit))
}
const visibleSubs = (c: ToolCatView) => (query.value.trim() ? c.subs.filter(hit) : c.subs)
watch(query, (q) => {
  // 搜索时自动跳到第一个命中项，避免留在被过滤掉的分类上
  if (q.trim() && !visibleCats().some((c) => c.id === cat.value)) {
    const first = visibleCats()[0]
    if (first) select(first.id, first.subs.find(hit)?.key ?? first.subs[0]?.key ?? '')
  }
})
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.tools') }}</h1>
  </div>

  <div class="tools-layout">
    <!-- 左侧工具树 -->
    <aside class="tools-nav">
      <input
        v-model="query"
        class="input"
        style="width: 100%; font-size: 12px; padding: 6px 10px; margin-bottom: 8px"
        :placeholder="t('tools.search') + '…'"
      />
      <div v-if="!visibleCats().length" class="muted" style="font-size: 11.5px; padding: 6px 4px">
        {{ t('tools.searchNone') }}
      </div>
      <!-- 分类快切 chips（A3：42 子项快速定位） -->
      <div style="display: flex; gap: 4px; flex-wrap: wrap; padding: 2px 0 8px">
        <button
          v-for="c in cats"
          :key="c.id"
          class="tools-cat-chip"
          :class="{ on: cat === c.id }"
          :title="c.label()"
          @click="select(c.id, '')"
        >{{ c.label().slice(0, 2) }}</button>
      </div>
      <div v-for="c in visibleCats()" :key="c.id" class="tools-cat">
        <div class="tools-cat-name" :class="{ open: cat === c.id }" @click="select(c.id, '')">
          <span>{{ c.label() }}</span>
          <span class="tools-cat-count">{{ visibleSubs(c).length }}</span>
        </div>
      </div>
    </aside>

    <!-- 右侧工作区 -->
    <div class="tools-main" :class="`density-${density}`">
      <div class="tools-crumb">
        <button class="btn sm" style="margin-right: 8px; font-size: 10.5px" :title="t('tools.densityTitle')" @click="toggleDensity">
          {{ density === 'wide' ? '◻ 1×' : '▦ 2×' }}
        </button>
        <span>{{ current().label() }}</span>
        <span class="tools-crumb-sep">/</span>
        <b>{{ activeSubLabel() }}</b>
      </div>
      <p class="tools-desc">{{ activeSubDesc() }}</p>
      <ToolsSqlite v-if="cat === 'file' && sub === 'sqlite'" />
      <ToolsDiff v-else-if="cat === 'file' && sub === 'diff'" />
      <ToolsShare v-else-if="cat === 'file' && sub === 'share'" />
      <div v-else-if="cat === 'convert' && sub === 'jsonConv'" style="display: grid; gap: 12px">
        <ToolsJsonYaml />
        <ToolsJson2Ts />
      </div>
      <div v-else-if="cat === 'convert' && sub === 'colorTools'" style="display: grid; gap: 12px">
        <ToolsConvert sub="color" />
        <ToolsContrast />
      </div>
      <ToolsTextStats v-else-if="cat === 'encode' && sub === 'textStats'" />
      <ToolsHttp v-else-if="cat === 'network' && sub === 'http'" />
      <ToolsDotenv v-else-if="cat === 'env' && sub === 'dotenv'" />
      <ToolsBrew v-else-if="cat === 'env' && sub === 'brewMaintain'" />
      <ToolsCache v-else-if="cat === 'env' && sub === 'cacheClean'" />
      <component :is="current().comp" v-else :key="cat" :sub="sub" />
    </div>
  </div>
</template>

<style scoped>
.tools-cat-chip {
  font-size: 10px;
  padding: 2px 7px;
  border-radius: 6px;
  border: 1px solid var(--border-soft);
  background: var(--panel-2);
  color: var(--text-3);
  cursor: pointer;
  transition: all var(--dur-fast) var(--ease-out);
}
.tools-cat-chip.on {
  border-color: var(--accent);
  color: var(--accent);
  font-weight: 700;
}

.tools-main.density-wide :deep(.grid-2) {
  grid-template-columns: 1fr;
}
.tools-main.density-wide :deep(.grid-2 > .card) {
  max-width: none;
}

.tools-layout {
  display: grid;
  grid-template-columns: 216px minmax(0, 1fr);
  gap: 16px;
  align-items: start;
}
.tools-nav {
  position: sticky;
  top: 10px;
  display: flex;
  flex-direction: column;
  gap: 2px;
  padding: 8px;
  border: 1px solid var(--border-soft);
  border-radius: 12px;
  background: var(--panel);
}
.tools-cat-name {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  padding: 7px 10px;
  border-radius: 8px;
  font-size: 12.5px;
  font-weight: 700;
  color: var(--text-2);
  cursor: pointer;
  transition: background var(--dur-fast) var(--ease-out);
}
.tools-cat-count {
  font-size: 10px;
  font-weight: 600;
  color: var(--text-3);
  background: var(--panel-2);
  border-radius: 9px;
  padding: 1px 7px;
}
.tools-cat-name.open .tools-cat-count {
  color: var(--accent);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}
.tools-cat-name:hover {
  background: var(--panel-2);
}
.tools-cat-name.open {
  color: var(--text);
  background: color-mix(in srgb, var(--accent) 9%, transparent);
}
.tools-sub-item {
  padding: 5px 10px 5px 22px;
  border-radius: 7px;
  font-size: 12px;
  color: var(--text-2);
  cursor: pointer;
  position: relative;
  transition: background var(--dur-fast) var(--ease-out), color var(--dur-fast) var(--ease-out);
}
.tools-sub-item::before {
  content: '';
  position: absolute;
  left: 12px;
  top: 50%;
  width: 4px;
  height: 4px;
  border-radius: 50%;
  background: var(--text-3);
  transform: translateY(-50%);
}
.tools-sub-item:hover {
  background: var(--panel-2);
  color: var(--text);
}
.tools-sub-item.active {
  background: color-mix(in srgb, var(--accent) 13%, transparent);
  color: var(--accent);
  font-weight: 600;
}
.tools-sub-item.active::before {
  background: var(--accent);
}
.tools-crumb {
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 12px;
  color: var(--text-3);
  margin-bottom: 10px;
}
.tools-crumb b {
  color: var(--text);
  font-weight: 600;
}
.tools-crumb-sep {
  opacity: 0.5;
}
.tools-desc {
  font-size: 12px;
  color: var(--text-3);
  margin: -4px 0 12px;
  max-width: 640px;
}
@media (max-width: 900px) {
  .tools-layout {
    grid-template-columns: 1fr;
  }
  .tools-nav {
    position: static;
    flex-direction: row;
    flex-wrap: wrap;
  }
  .tools-cat {
    display: contents;
  }
  .tools-cat-name {
    font-size: 12px;
    padding: 5px 10px;
  }
  .tools-sub-item {
    padding: 5px 10px;
  }
  .tools-sub-item::before {
    display: none;
  }
}
</style>
