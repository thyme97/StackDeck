<script setup lang="ts">
// 迷你趋势线（SVG polyline）：面积渐变填充 + hover 数值点
import { computed, ref } from 'vue'

const props = withDefaults(
  defineProps<{
    values: number[]
    /** 纵轴最大值（默认 100） */
    max?: number
    height?: number
    color?: string
    /** 常显最新值（右上角小数字，F31） */
    showLatest?: boolean
  }>(),
  { max: 100, height: 28, color: 'var(--accent)', showLatest: false }
)

const N = 100
const H = 28

const pts = computed(() => {
  const vals = props.values
  if (vals.length < 2) return []
  return vals.map((v, i) => {
    const x = (i / (vals.length - 1)) * N
    const y = H - Math.min(1, Math.max(0, v / props.max)) * H
    return { x, y, v }
  })
})

const points = computed(() => pts.value.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' '))
// 面积路径：折线 + 底边闭合
const areaPath = computed(() => {
  const ps = pts.value
  if (ps.length < 2) return ''
  const line = ps.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' L')
  return `M${line} L${N},${H} L0,${H} Z`
})

// hover：按 x 比例取最近点
const hover = ref<{ x: number; y: number; v: number } | null>(null)
function onMove(e: MouseEvent) {
  const ps = pts.value
  if (ps.length < 2) return
  const rect = (e.currentTarget as SVGElement).getBoundingClientRect()
  const fx = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width))
  const idx = Math.round(fx * (ps.length - 1))
  const p = ps[idx]
  hover.value = { x: p.x, y: p.y, v: p.v }
}
function onLeave() {
  hover.value = null
}

// 渐变 id 需唯一（同页多实例）
const uid = `sl${Math.random().toString(36).slice(2, 8)}`
</script>

<template>
  <svg
    viewBox="0 0 100 28"
    preserveAspectRatio="none"
    :style="`width: 100%; height: ${height}px; display: block`"
    aria-hidden="true"
    @mousemove="onMove"
    @mouseleave="onLeave"
  >
    <defs>
      <linearGradient :id="uid" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" :stop-color="color" stop-opacity="0.28" />
        <stop offset="100%" :stop-color="color" stop-opacity="0.02" />
      </linearGradient>
    </defs>
    <path v-if="areaPath" :d="areaPath" :fill="`url(#${uid})`" />
    <polyline
      v-if="points"
      :points="points"
      fill="none"
      :stroke="color"
      stroke-width="1.5"
      stroke-linejoin="round"
      stroke-linecap="round"
      vector-effect="non-scaling-stroke"
      opacity="0.9"
    />
    <!-- hover 数值点（preserveAspectRatio=none 会拉伸圆，用固定 viewBox 比例补偿） -->
    <g v-if="hover">
      <line
        :x1="hover.x" :x2="hover.x" :y1="0" :y2="H"
        :stroke="color" stroke-width="1" stroke-dasharray="2 2"
        vector-effect="non-scaling-stroke" opacity="0.5"
      />
      <circle
        :cx="hover.x" :cy="hover.y" r="2.2"
        :fill="color" stroke="var(--panel)" stroke-width="1"
        :style="`vector-effect: non-scaling-stroke`"
      />
    </g>
    <!-- 常显最新值（F31） -->
    <text
      v-if="showLatest && values.length"
      x="99" y="8"
      text-anchor="end"
      :fill="color"
      style="font-size: 7px; font-weight: 700; paint-order: stroke; stroke: var(--panel); stroke-width: 2.5px"
    >{{ Math.round(values[values.length - 1] * 10) / 10 }}</text>
    <!-- hover 数值气泡：HTML 层由父级 title 承担太弱，直接画 SVG text -->
    <text
      v-if="hover"
      :x="Math.min(86, Math.max(14, hover.x))"
      :y="Math.max(8, hover.y - 3.5)"
      text-anchor="middle"
      :fill="color"
      style="font-size: 7.5px; font-weight: 700; paint-order: stroke; stroke: var(--panel); stroke-width: 2.5px"
    >{{ Math.round(hover.v * 10) / 10 }}</text>
  </svg>
</template>
