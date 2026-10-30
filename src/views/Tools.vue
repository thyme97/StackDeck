<script setup lang="ts">
// 工具箱：两级导航（分类 → 子工具），单一功能全宽展示
import { markRaw, ref, watch } from 'vue'
import { t } from '../i18n'
import ToolsEncode from './tools/ToolsEncode.vue'
import ToolsCrypto from './tools/ToolsCrypto.vue'
import ToolsGenerate from './tools/ToolsGenerate.vue'
import ToolsConvert from './tools/ToolsConvert.vue'
import ToolsNetwork from './tools/ToolsNetwork.vue'
import ToolsFile from './tools/ToolsFile.vue'
import ToolsEnv from './tools/ToolsEnv.vue'

type Cat = 'encode' | 'crypto' | 'generate' | 'convert' | 'network' | 'file' | 'env'
const cat = ref<Cat>('encode')
const sub = ref('')

interface SubTool {
  key: string
  label: () => string
}
const cats: { id: Cat; label: () => string; comp: unknown; subs: SubTool[] }[] = [
  {
    id: 'encode',
    label: () => t('tools.catEncode'),
    comp: markRaw(ToolsEncode),
    subs: [
      { key: 'base64', label: () => t('tools.base64') },
      { key: 'hex', label: () => t('tools.hex') },
      { key: 'url', label: () => t('tools.url') },
      { key: 'jsonEscape', label: () => t('tools.jsonEscape') }
    ]
  },
  {
    id: 'crypto',
    label: () => t('tools.catCrypto'),
    comp: markRaw(ToolsCrypto),
    subs: [
      { key: 'hash', label: () => t('tools.hash') },
      { key: 'hmac', label: () => t('tools.hmac') },
      { key: 'aes', label: () => t('tools.aesGcmShort') },
      { key: 'aesModes', label: () => t('tools.aesModesShort') },
      { key: 'password', label: () => t('tools.password') },
      { key: 'randomKey', label: () => t('tools.randomKey') }
    ]
  },
  {
    id: 'generate',
    label: () => t('tools.catGenerate'),
    comp: markRaw(ToolsGenerate),
    subs: [
      { key: 'uuid', label: () => t('tools.uuid') },
      { key: 'snowflake', label: () => t('tools.snowflake') },
      { key: 'fake', label: () => t('tools.fake') },
      { key: 'qrcode', label: () => t('tools.qrcode') }
    ]
  },
  {
    id: 'convert',
    label: () => t('tools.catConvert'),
    comp: markRaw(ToolsConvert),
    subs: [
      { key: 'timestamp', label: () => t('tools.timestamp') },
      { key: 'base', label: () => t('tools.base') },
      { key: 'color', label: () => t('tools.color') }
    ]
  },
  {
    id: 'network',
    label: () => t('tools.catNetwork'),
    comp: markRaw(ToolsNetwork),
    subs: [
      { key: 'ping', label: () => t('tools.ping') },
      { key: 'dns', label: () => t('tools.dns') }
    ]
  },
  {
    id: 'file',
    label: () => t('tools.catFile'),
    comp: markRaw(ToolsFile),
    subs: [
      { key: 'regex', label: () => t('tools.catFile') },
      { key: 'fileHash', label: () => t('tools.fileHash') },
      { key: 'batchCheck', label: () => t('tools.batchCheck') },
      { key: 'fileB64', label: () => t('tools.fileB64') }
    ]
  },
  {
    id: 'env',
    label: () => t('tools.catEnv'),
    comp: markRaw(ToolsEnv),
    subs: [
      { key: 'npmRegistry', label: () => 'npm 镜像源' },
      { key: 'composerRegistry', label: () => 'Composer 镜像源' }
    ]
  }
]

const current = () => cats.find((c) => c.id === cat.value)!
watch(cat, () => {
  sub.value = current().subs[0]?.key ?? ''
}, { immediate: true })
</script>

<template>
  <div class="page-head">
    <h1>{{ t('nav.tools') }}</h1>
  </div>

  <div class="seg-tabs" style="flex-wrap: wrap">
    <button
      v-for="c in cats"
      :key="c.id"
      class="seg-tab"
      :class="{ active: cat === c.id }"
      @click="cat = c.id"
    >
      {{ c.label() }}
    </button>
  </div>

  <!-- 二级子工具导航 -->
  <div v-if="current().subs.length > 1" class="seg-tabs tools-subtabs" style="flex-wrap: wrap">
    <button
      v-for="st in current().subs"
      :key="st.key"
      class="seg-tab sub"
      :class="{ active: sub === st.key }"
      @click="sub = st.key"
    >
      {{ st.label() }}
    </button>
  </div>

  <component :is="current().comp" :sub="sub" />
</template>

<style scoped>
.tools-subtabs {
  margin-top: -6px;
}
.seg-tab.sub {
  font-size: 11.5px;
  padding: 4px 12px;
  opacity: 0.85;
}
.seg-tab.sub.active {
  opacity: 1;
}
</style>
