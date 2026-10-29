<script setup lang="ts">
// 服务卡片选择器：现代卡片网格多选（替代原生 checkbox 列表）
import type { ServiceInfo } from '../types'
import ServiceIcon from './ServiceIcon.vue'

const props = defineProps<{
  services: ServiceInfo[]
  modelValue: string[]
}>()
const emit = defineEmits<{ 'update:modelValue': [string[]] }>()

function toggle(id: string) {
  const cur = new Set(props.modelValue)
  if (cur.has(id)) cur.delete(id)
  else cur.add(id)
  emit('update:modelValue', [...cur])
}
</script>

<template>
  <div class="svc-grid">
    <div
      v-for="s in services"
      :key="s.id"
      class="svc-card"
      :class="{ on: modelValue.includes(s.id) }"
      @click="toggle(s.id)"
    >
      <span v-if="modelValue.includes(s.id)" class="pick-check">✓</span>
      <ServiceIcon :id="s.id" :size="26" />
      <div style="flex: 1; min-width: 0">
        <div class="svc-card-name">{{ s.id }}</div>
        <div class="svc-card-ver mono">{{ s.version ?? '—' }}</div>
      </div>
    </div>
    <div v-if="!services.length" class="muted" style="font-size: 12px; grid-column: 1 / -1">
      —
    </div>
  </div>
</template>
