<script setup lang="ts">
// SVG 插画式空态（替代 emoji），可带主行动按钮插槽
defineProps<{
  kind: 'globe' | 'folder' | 'plug' | 'check' | 'search' | 'key' | 'box'
  title: string
  hint?: string
}>()
</script>

<template>
  <div class="es">
    <svg class="es-art" viewBox="0 0 96 96" width="86" height="86" aria-hidden="true">
      <circle cx="48" cy="50" r="38" fill="var(--accent)" opacity="0.08" />
      <circle cx="78" cy="24" r="9" fill="var(--accent-2)" opacity="0.14" />
      <g fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round">
        <!-- 站点：地球 -->
        <template v-if="kind === 'globe'">
          <circle cx="44" cy="46" r="22" />
          <ellipse cx="44" cy="46" rx="10" ry="22" />
          <path d="M23 40h42M23 52h42" />
        </template>
        <!-- 项目：文件夹 -->
        <template v-else-if="kind === 'folder'">
          <path d="M22 34a4 4 0 0 1 4-4h14l6 7h24a4 4 0 0 1 4 4v25a4 4 0 0 1-4 4H26a4 4 0 0 1-4-4z" />
          <path d="M40 56l6-6 6 6M46 50v12" />
        </template>
        <!-- 端口：插头 -->
        <template v-else-if="kind === 'plug'">
          <path d="M38 30v12M56 30v12" />
          <path d="M32 42h30v6a15 15 0 0 1-30 0z" />
          <path d="M47 63v9" />
          <path d="M36 76c4-3 18-3 22 0" />
        </template>
        <!-- 体检通过：盾 + 对勾 -->
        <template v-else-if="kind === 'check'">
          <path d="M46 22l20 8v14c0 14-9 23-20 28-11-5-20-14-20-28V30z" />
          <path d="M38 47l6 6 12-13" />
        </template>
        <!-- 搜索：放大镜 -->
        <template v-else-if="kind === 'search'">
          <circle cx="43" cy="43" r="17" />
          <path d="M56 56l14 14" />
          <path d="M36 43h14M43 36v14" opacity="0.45" />
        </template>
        <!-- Redis：钥匙 -->
        <template v-else-if="kind === 'key'">
          <circle cx="36" cy="40" r="12" />
          <circle cx="36" cy="40" r="4" />
          <path d="M45 49l20 20M58 62l5-5M65 69l5-5" />
        </template>
        <!-- 通用：盒子 -->
        <template v-else>
          <path d="M26 38l22-11 22 11v24L48 73 26 62z" />
          <path d="M26 38l22 11 22-11M48 49v24" />
        </template>
      </g>
    </svg>
    <div class="es-title">{{ title }}</div>
    <div v-if="hint" class="es-hint">{{ hint }}</div>
    <div v-if="$slots.default" class="es-actions">
      <slot />
    </div>
  </div>
</template>

<style scoped>
.es {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 34px 16px 26px;
  text-align: center;
}
.es-art {
  color: var(--text-3);
  margin-bottom: 4px;
}
.es-title {
  font-size: 13.5px;
  font-weight: 600;
  color: var(--text-2);
}
.es-hint {
  font-size: 12px;
  color: var(--text-3);
  max-width: 340px;
}
.es-actions {
  margin-top: 10px;
  display: flex;
  gap: 8px;
}
</style>
