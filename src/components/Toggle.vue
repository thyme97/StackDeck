<script setup lang="ts">
// iOS 风格开关
const props = withDefaults(
  defineProps<{ modelValue: boolean; disabled?: boolean; size?: 'sm' | 'md' }>(),
  { disabled: false, size: 'md' }
)
const emit = defineEmits<{ 'update:modelValue': [boolean] }>()
</script>

<template>
  <button
    type="button"
    class="toggle"
    :class="[{ on: props.modelValue, disabled: props.disabled }, `size-${props.size}`]"
    :disabled="props.disabled"
    role="switch"
    :aria-checked="props.modelValue"
    @click.stop="emit('update:modelValue', !props.modelValue)"
  >
    <span class="knob"></span>
  </button>
</template>

<style scoped>
.toggle {
  width: 36px;
  height: 21px;
  flex: none;
  border-radius: 21px;
  border: 1px solid var(--border);
  background: var(--panel-2);
  position: relative;
  cursor: pointer;
  transition: background var(--dur-med) var(--ease-out), border-color var(--dur-med) var(--ease-out);
  padding: 0;
}
.toggle.size-sm {
  width: 30px;
  height: 18px;
}
.toggle.on {
  background: var(--accent);
  border-color: transparent;
}
.toggle:disabled {
  opacity: 0.4;
  cursor: not-allowed;
}
.knob {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 15px;
  height: 15px;
  border-radius: 50%;
  background: #fff;
  transition: transform 0.22s var(--ease-spring, ease);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.35);
}
.size-sm .knob {
  width: 12px;
  height: 12px;
}
.toggle.on .knob {
  transform: translateX(15px);
}
.toggle.on.size-sm .knob {
  transform: translateX(12px);
}
</style>
