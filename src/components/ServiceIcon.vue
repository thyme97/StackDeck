<script setup lang="ts">
// 服务品牌图标：品牌色圆角块 + 简写（离线、无外部资源）
import { computed } from 'vue'

const props = withDefaults(
  defineProps<{ id: string; size?: number }>(),
  { size: 24 }
)

const BRAND: Record<string, { bg: string; fg?: string; label: string }> = {
  nginx: { bg: '#009639', label: 'N' },
  httpd: { bg: '#D22128', label: 'A' },
  caddy: { bg: '#00A6A6', label: 'C' },
  mysql: { bg: '#00618A', label: 'My' },
  mariadb: { bg: '#003545', label: 'Ma' },
  postgresql: { bg: '#336791', label: 'Pg' },
  mongodb: { bg: '#13AA52', label: 'Mo' },
  redis: { bg: '#DC382D', label: 'R' },
  memcached: { bg: '#4A90D9', label: 'Me' },
  rabbitmq: { bg: '#FF6600', label: 'Ra' },
  elasticsearch: { bg: '#FEC514', fg: '#1a1a1a', label: 'ES' },
  kafka: { bg: '#231F20', label: 'Ka' },
  minio: { bg: '#C72C48', label: 'Mi' },
  consul: { bg: '#E03875', label: 'Co' },
  etcd: { bg: '#419EDA', label: 'Et' },
  mailpit: { bg: '#5A67D8', label: 'Mp' },
  meilisearch: { bg: '#FF5CAA', label: 'Ms' },
  typesense: { bg: '#3B82F6', label: 'Ty' },
  php: { bg: '#777BB4', label: 'Ph' },
  node: { bg: '#339933', label: 'No' },
  python: { bg: '#3776AB', label: 'Py' },
  go: { bg: '#00ADD8', fg: '#0a2b33', label: 'Go' },
  java: { bg: '#E76F00', label: 'Ja' },
  composer: { bg: '#885630', label: 'Cp' }
}

// 未知服务回退：id 哈希出稳定色相（同 id 恒同色、可区分、两主题可读），标签取词首字母两枚
function fallbackFor(id: string) {
  let h = 0
  for (let i = 0; i < id.length; i++) h = (h * 31 + id.charCodeAt(i)) >>> 0
  const hue = h % 360
  const chunks = id.split(/[^a-z0-9]+/i).filter(Boolean)
  const label = chunks.length >= 2
    ? (chunks[0][0] + chunks[1][0]).toUpperCase()
    : (chunks[0]?.slice(0, 2) ?? id.slice(0, 2)).toUpperCase()
  return { bg: `hsl(${hue} 42% 42%)`, label }
}

const brand = computed(() => BRAND[props.id] ?? fallbackFor(props.id))
const fontSize = computed(() => Math.max(8, Math.round(props.size * 0.4)))
</script>

<template>
  <span
    class="svc-icon"
    :style="{
      width: size + 'px',
      height: size + 'px',
      borderRadius: Math.max(6, Math.round(size * 0.28)) + 'px',
      background: brand.bg,
      color: brand.fg ?? '#fff',
      fontSize: fontSize + 'px'
    }"
  >{{ brand.label }}</span>
</template>

<style scoped>
.svc-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-weight: 800;
  letter-spacing: -0.5px;
  flex: none;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.25);
}
</style>
