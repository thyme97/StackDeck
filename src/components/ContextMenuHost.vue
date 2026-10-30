<script setup lang="ts">
// 右键菜单宿主（挂 App 根部）
import { computed, onBeforeUnmount, onMounted } from 'vue'
import { closeContextMenu, ctxState, runContextItem } from '../composables/contextMenu'

const menuStyle = computed(() => ({
  left: Math.min(ctxState.x, window.innerWidth - 190) + 'px',
  top: Math.min(ctxState.y, window.innerHeight - 40 - ctxState.items.length * 30) + 'px'
}))

function onGlobalClick() {
  if (ctxState.open) closeContextMenu()
}
function onEsc(e: KeyboardEvent) {
  if (e.key === 'Escape' && ctxState.open) closeContextMenu()
}
onMounted(() => {
  window.addEventListener('click', onGlobalClick)
  window.addEventListener('keydown', onEsc)
})
onBeforeUnmount(() => {
  window.removeEventListener('click', onGlobalClick)
  window.removeEventListener('keydown', onEsc)
})
</script>

<template>
  <div
    v-if="ctxState.open"
    class="ctx-menu"
    :style="menuStyle"
    @click.stop
  >
    <button
      v-for="item in ctxState.items"
      :key="item.label"
      class="ctx-item"
      :class="{ danger: item.danger }"
      @click="runContextItem(item)"
    >
      {{ item.label }}
    </button>
  </div>
</template>

<style scoped>
.ctx-menu {
  position: fixed;
  z-index: 120;
  min-width: 168px;
  background: var(--panel);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: var(--shadow);
  padding: 5px;
  animation: ctx-in var(--dur-fast) var(--ease-out);
}
@keyframes ctx-in {
  from {
    opacity: 0;
    transform: scale(0.97);
  }
  to {
    opacity: 1;
    transform: none;
  }
}
.ctx-item {
  display: block;
  width: 100%;
  text-align: left;
  background: none;
  border: none;
  color: var(--text);
  font-size: 12.5px;
  padding: 6px 11px;
  border-radius: 7px;
  cursor: pointer;
}
.ctx-item:hover {
  background: var(--panel-2);
  color: var(--accent);
}
.ctx-item.danger:hover {
  color: var(--err);
}
</style>
