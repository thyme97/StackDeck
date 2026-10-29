<script setup lang="ts">
// 迷你趋势线（SVG polyline，纯展示）
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{
    values: number[]
    /** 纵轴最大值（默认 100） */
    max?: number
    height?: number
    color?: string
  }>(),
  { max: 100, height: 28, color: 'var(--accent)' }
)

const points = computed(() => {
  const vals = props.values
  if (vals.length < 2) return ''
  const h = props.height
  return vals
    .map((v, i) => {
      const x = (i / (vals.length - 1)) * 100
      const y = h - Math.min(1, Math.max(0, v / props.max)) * h
      return `${x.toFixed(1)},${y.toFixed(1)}`
    })
    .join(' ')
})
</script>

<template>
  <svg
    viewBox="0 0 100 28"
    preserveAspectRatio="none"
    :style="`width: 100%; height: ${height}px; display: block`"
    aria-hidden="true"
  >
    <polyline
      v-if="points"
      :points="points"
      fill="none"
      :stroke="color"
      stroke-width="1.5"
      stroke-linejoin="round"
      stroke-linecap="round"
      vector-effect="non-scaling-stroke"
      opacity="0.85"
    />
  </svg>
</template>
