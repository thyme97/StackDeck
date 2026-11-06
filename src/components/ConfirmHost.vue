<script setup lang="ts">
// 全局确认弹窗宿主（挂在 App 根部）；FB4 增加文本输入弹窗（替代 window.prompt）
import { confirmState, promptState, resolveConfirm, resolvePrompt } from '../composables/confirm'
import { t } from '../i18n'
</script>

<template>
  <div v-if="promptState.open" class="modal-mask" style="z-index: 95" @click.self="resolvePrompt(null)">
    <div class="modal" style="width: min(440px, 90vw)">
      <div class="modal-body" style="padding: 20px 22px; white-space: pre-wrap">
        {{ promptState.message }}
      </div>
      <div style="padding: 0 22px">
        <input v-model="promptState.value" class="input mono" style="width: 100%" spellcheck="false" @keydown.enter="resolvePrompt(promptState.value)" />
      </div>
      <div class="modal-foot" style="padding: 12px 18px">
        <button class="btn" @click="resolvePrompt(null)">{{ t('common.cancel') }}</button>
        <button class="btn primary" @click="resolvePrompt(promptState.value)">{{ t('common.confirm') }}</button>
      </div>
    </div>
  </div>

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
