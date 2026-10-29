<script setup lang="ts">
// 工具箱：分类导航（参考 KitBox 的工具分组）
import { markRaw, ref } from 'vue'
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

const cats: { id: Cat; label: () => string; comp: unknown }[] = [
  { id: 'encode', label: () => t('tools.catEncode'), comp: markRaw(ToolsEncode) },
  { id: 'crypto', label: () => t('tools.catCrypto'), comp: markRaw(ToolsCrypto) },
  { id: 'generate', label: () => t('tools.catGenerate'), comp: markRaw(ToolsGenerate) },
  { id: 'convert', label: () => t('tools.catConvert'), comp: markRaw(ToolsConvert) },
  { id: 'network', label: () => t('tools.catNetwork'), comp: markRaw(ToolsNetwork) },
  { id: 'file', label: () => t('tools.catFile'), comp: markRaw(ToolsFile) },
  { id: 'env', label: () => t('tools.catEnv'), comp: markRaw(ToolsEnv) }
]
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

  <component :is="cats.find((c) => c.id === cat)!.comp" />
</template>
