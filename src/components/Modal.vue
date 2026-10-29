<script setup lang="ts">
defineProps<{
  title: string
  subtitle?: string
  width?: string
}>()
const emit = defineEmits<{ close: [] }>()
</script>

<template>
  <div class="modal-mask" @click.self="emit('close')">
    <div class="modal" :style="width ? { width } : undefined">
      <div class="modal-head">
        <span>{{ title }}</span>
        <span v-if="subtitle" class="path">{{ subtitle }}</span>
        <span style="flex: 1"></span>
        <button class="btn sm" @click="emit('close')">✕</button>
      </div>
      <div class="modal-body">
        <slot />
      </div>
      <div v-if="$slots.footer" class="modal-foot">
        <slot name="footer" />
      </div>
    </div>
  </div>
</template>
