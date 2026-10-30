<script setup lang="ts">
// 统一长操作反馈：右下角悬浮任务条
import { tasksState } from '../composables/tasks'
</script>

<template>
  <transition name="taskbar-fade">
    <div v-if="tasksState.items.length" class="taskbar" role="status">
      <div v-for="t in tasksState.items" :key="t.id" class="taskbar-item">
        <span class="spin"></span>
        <span class="taskbar-label">{{ t.label }}</span>
        <button v-if="t.cancel" class="taskbar-cancel" title="取消" @click="t.cancel()">✕</button>
      </div>
    </div>
  </transition>
</template>

<style scoped>
.taskbar {
  position: fixed;
  right: 18px;
  bottom: 18px;
  z-index: 80;
  display: flex;
  flex-direction: column;
  gap: 6px;
  pointer-events: none;
}
.taskbar-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 14px;
  border-radius: 10px;
  background: var(--panel);
  border: 1px solid var(--border);
  box-shadow: var(--shadow-sm);
  font-size: 12px;
  color: var(--text-2);
}
.taskbar-label {
  white-space: nowrap;
}
.taskbar-cancel {
  border: none;
  background: transparent;
  color: var(--text-3);
  cursor: pointer;
  font-size: 11px;
  padding: 1px 4px;
  border-radius: 5px;
}
.taskbar-cancel:hover {
  color: var(--err);
  background: var(--panel-2);
}
.taskbar-fade-enter-active,
.taskbar-fade-leave-active {
  transition: opacity var(--dur-med) var(--ease-out), transform var(--dur-med) var(--ease-out);
}
.taskbar-fade-enter-from,
.taskbar-fade-leave-to {
  opacity: 0;
  transform: translateY(6px);
}
</style>
