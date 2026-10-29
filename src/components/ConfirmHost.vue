<script setup lang="ts">
// 全局确认弹窗宿主（挂在 App 根部）
import { confirmState, resolveConfirm } from '../composables/confirm'
import { t } from '../i18n'
</script>

<template>
  <div v-if="confirmState.open" class="modal-mask" style="z-index: 95" @click.self="resolveConfirm(false)">
    <div class="modal" style="width: min(440px, 90vw)">
      <div class="modal-body" style="padding: 20px 22px; white-space: pre-wrap">
        {{ confirmState.message }}
      </div>
      <div class="modal-foot" style="padding: 12px 18px">
        <button class="btn" @click="resolveConfirm(false)">{{ t('common.cancel') }}</button>
        <button class="btn primary" @click="resolveConfirm(true)">{{ t('common.confirm') }}</button>
      </div>
    </div>
  </div>
</template>
