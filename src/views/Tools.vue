<script setup lang="ts">
// 工具箱：左侧工具树（分类 → 子工具）+ 右侧全宽工作区
import { markRaw, ref, watch } from 'vue'
import { t } from '../i18n'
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
import ToolsHttp from './tools/ToolsHttp.vue'
import ToolsDiff from './tools/ToolsDiff.vue'
import ToolsJsonYaml from './tools/ToolsJsonYaml.vue'

type Cat = 'encode' | 'crypto' | 'generate' | 'convert' | 'network' | 'file' | 'env'
const cat = ref<Cat>('encode')
const sub = ref('')

interface SubTool {
  key: string
  label: () => string
  desc: () => string
}
const D = (k: string) => t('tools.desc.' + k)
const cats: { id: Cat; label: () => string; comp: unknown; subs: SubTool[] }[] = [
  {
    id: 'encode',
    label: () => t('tools.catEncode'),
    comp: markRaw(ToolsEncode),
    subs: [
      { key: 'base64', label: () => t('tools.base64'), desc: () => D('base64') },
      { key: 'hex', label: () => t('tools.hex'), desc: () => D('hex') },
      { key: 'url', label: () => t('tools.url'), desc: () => D('url') },
      { key: 'jsonEscape', label: () => t('tools.jsonEscape'), desc: () => D('jsonEscape') },
      { key: 'json', label: () => t('tools.jsonFmt'), desc: () => D('json') }
    ]
  },
  {
    id: 'crypto',
    label: () => t('tools.catCrypto'),
    comp: markRaw(ToolsCrypto),
    subs: [
      { key: 'hash', label: () => t('tools.hash'), desc: () => D('hash') },
      { key: 'hmac', label: () => t('tools.hmac'), desc: () => D('hmac') },
      { key: 'aes', label: () => t('tools.aes'), desc: () => D('aes') },
      { key: 'aesModes', label: () => t('tools.aesModes'), desc: () => D('aesModes') },
      { key: 'rsa', label: () => t('tools.rsa'), desc: () => D('rsa') },
      { key: 'password', label: () => t('tools.password'), desc: () => D('password') },
      { key: 'randomKey', label: () => t('tools.randomKey'), desc: () => D('randomKey') },
      { key: 'jwt', label: () => t('tools.jwt'), desc: () => D('jwt') }
    ]
  },
  {
    id: 'generate',
    label: () => t('tools.catGenerate'),
    comp: markRaw(ToolsGenerate),
    subs: [
      { key: 'uuid', label: () => t('tools.uuid'), desc: () => D('uuid') },
      { key: 'snowflake', label: () => t('tools.snowflake'), desc: () => D('snowflake') },
      { key: 'fake', label: () => t('tools.fake'), desc: () => D('fake') },
      { key: 'qrcode', label: () => t('tools.qrcode'), desc: () => D('qrcode') }
    ]
  },
  {
    id: 'convert',
    label: () => t('tools.catConvert'),
    comp: markRaw(ToolsConvert),
    subs: [
      { key: 'timestamp', label: () => t('tools.timestamp'), desc: () => D('timestamp') },
      { key: 'base', label: () => t('tools.base'), desc: () => D('base') },
      { key: 'color', label: () => t('tools.color'), desc: () => D('color') },
      { key: 'jsonYaml', label: () => t('tools.jsonYaml'), desc: () => D('jsonYaml') }
    ]
  },
  {
    id: 'network',
    label: () => t('tools.catNetwork'),
    comp: markRaw(ToolsNetwork),
    subs: [
      { key: 'ping', label: () => t('tools.ping'), desc: () => D('ping') },
      { key: 'dns', label: () => t('tools.dns'), desc: () => D('dns') },
      { key: 'http', label: () => t('tools.http'), desc: () => D('http') },
      { key: 'proxy', label: () => t('tools.proxy'), desc: () => D('proxy') },
      { key: 'dnsWild', label: () => t('tools.dnsWild'), desc: () => D('dnsWild') }
    ]
  },
  {
    id: 'file',
    label: () => t('tools.catFile'),
    comp: markRaw(ToolsFile),
    subs: [
      { key: 'regex', label: () => t('tools.catFile'), desc: () => D('regex') },
      { key: 'fileHash', label: () => t('tools.fileHash'), desc: () => D('fileHash') },
      { key: 'batchCheck', label: () => t('tools.batchCheck'), desc: () => D('batchCheck') },
      { key: 'fileB64', label: () => t('tools.fileB64'), desc: () => D('fileB64') },
      { key: 'sqlite', label: () => t('tools.sqlite'), desc: () => D('sqlite') },
      { key: 'diff', label: () => t('tools.diff'), desc: () => D('diff') }
    ]
  },
  {
    id: 'env',
    label: () => t('tools.catEnv'),
    comp: markRaw(ToolsEnv),
    subs: [
      { key: 'npmRegistry', label: () => 'npm 镜像源', desc: () => D('npmRegistry') },
      { key: 'composerRegistry', label: () => 'Composer 镜像源', desc: () => D('composerRegistry') },
      { key: 'dotenv', label: () => t('tools.dotenv'), desc: () => D('dotenv') },
      { key: 'brewMaintain', label: () => t('tools.brewMaintain'), desc: () => D('brewMaintain') },
      { key: 'npmGlobals', label: () => t('tools.npmGlobals'), desc: () => D('npmGlobals') }
    ]
  }
]

const current = () => cats.find((c) => c.id === cat.value)!
const activeSubLabel = () => current().subs.find((x) => x.key === sub.value)?.label() ?? ''
const activeSubDesc = () => current().subs.find((x) => x.key === sub.value)?.desc() ?? ''
function select(c: Cat, key: string) {
  cat.value = c
  sub.value = key
}
watch(cat, () => {
  sub.value = current().subs[0]?.key ?? ''
}, { immediate: true })

// 搜索过滤：跨分类匹配工具名/描述，命中分类自动展开
const query = ref('')
const hit = (st: SubTool) => {
  const q = query.value.trim().toLowerCase()
  if (!q) return true
  return st.label().toLowerCase().includes(q) || st.desc().toLowerCase().includes(q)
}
const visibleCats = () => {
  if (!query.value.trim()) return cats
  return cats.filter((c) => c.subs.some(hit))
}
const visibleSubs = (c: (typeof cats)[number]) => (query.value.trim() ? c.subs.filter(hit) : c.subs)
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
      <div v-for="c in visibleCats()" :key="c.id" class="tools-cat">
        <div class="tools-cat-name" :class="{ open: cat === c.id }" @click="select(c.id, visibleSubs(c)[0]?.key ?? '')">
          <span>{{ c.label() }}</span>
          <span class="tools-cat-count">{{ visibleSubs(c).length }}</span>
        </div>
        <template v-if="cat === c.id">
          <div
            v-for="st in visibleSubs(c)"
            :key="st.key"
            class="tools-sub-item"
            :class="{ active: sub === st.key }"
            @click="select(c.id, st.key)"
          >
            {{ st.label() }}
          </div>
        </template>
      </div>
    </aside>

    <!-- 右侧工作区 -->
    <div class="tools-main">
      <div class="tools-crumb">
        <span>{{ current().label() }}</span>
        <span class="tools-crumb-sep">/</span>
        <b>{{ activeSubLabel() }}</b>
      </div>
      <p class="tools-desc">{{ activeSubDesc() }}</p>
      <ToolsSqlite v-if="cat === 'file' && sub === 'sqlite'" />
      <ToolsDiff v-else-if="cat === 'file' && sub === 'diff'" />
      <ToolsJsonYaml v-else-if="cat === 'convert' && sub === 'jsonYaml'" />
      <ToolsHttp v-else-if="cat === 'network' && sub === 'http'" />
      <ToolsDotenv v-else-if="cat === 'env' && sub === 'dotenv'" />
      <ToolsBrew v-else-if="cat === 'env' && sub === 'brewMaintain'" />
      <component :is="current().comp" v-else :sub="sub" />
    </div>
  </div>
</template>

<style scoped>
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
