<script setup lang="ts">
// 首次启动向导（G1）：欢迎 → 主题/语言 → 环境检测；完成落盘默认设置
import { onMounted, ref } from 'vue'
import { invoke } from '../api/client'
import { useToastStore } from '../stores/services'
import { errText } from '../utils'
import { t } from '../i18n'

const toasts = useToastStore()
const emit = defineEmits<{ (e: 'done'): void }>()

const step = ref(1)
const theme = ref<'dark' | 'light'>('dark')
const locale = ref<'zh' | 'en'>('zh')
const brewInfo = ref<{ ok: boolean; text: string }>({ ok: false, text: '…' })
const finishing = ref(false)

const steps = 3

async function detectBrew() {
  try {
    const info = await invoke<{ brewVersion: string | null }>('app_info')
    brewInfo.value = info.brewVersion
      ? { ok: true, text: info.brewVersion }
      : { ok: false, text: '未检测到 Homebrew（仍可使用端口/Hosts/工具箱等功能）' }
  } catch {
    brewInfo.value = { ok: false, text: '检测失败（不影响使用）' }
  }
}

async function finish() {
  finishing.value = true
  try {
    await invoke('finish_first_run', { theme: theme.value, locale: locale.value })
    if (theme.value !== 'dark') {
      document.documentElement.setAttribute('data-theme', theme.value)
    }
    toasts.success('设置已保存，欢迎使用 StackDeck！')
    emit('done')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    finishing.value = false
  }
}

onMounted(detectBrew)
</script>

<template>
  <div class="frw-mask">
    <div class="frw-card">
      <!-- 步骤条 -->
      <div class="frw-steps">
        <span v-for="i in steps" :key="i" class="frw-dot" :class="{ on: i <= step }"></span>
        <span class="frw-progress mono">{{ step }} / {{ steps }}</span>
      </div>

      <!-- 1 欢迎 -->
      <template v-if="step === 1">
        <h2>🎉 {{ '欢迎使用 StackDeck' }}</h2>
        <p class="frw-lead">macOS 本地开发环境管理台：服务 / 站点 / 数据库 / 工具箱 / 体检看护，一站式。</p>
        <ul class="frw-list">
          <li>🚦 服务一键启停 · 多版本切换 · 崩溃自动恢复</li>
          <li>🗄️ MySQL / Redis / MongoDB / S3 数据浏览</li>
          <li>🧰 9 类 50+ 开发工具（含国密 / Jasypt）</li>
          <li>🩺 体检中心 + 看护告警（webhook 可外送）</li>
        </ul>
      </template>

      <!-- 2 主题/语言 -->
      <template v-if="step === 2">
        <h2>🎨 {{ '外观偏好' }}</h2>
        <div class="frw-row">
          <span class="frw-label">主题</span>
          <button class="btn sm" :class="{ primary: theme === 'dark' }" @click="theme = 'dark'">🌙 深色</button>
          <button class="btn sm" :class="{ primary: theme === 'light' }" @click="theme = 'light'">☀️ 浅色</button>
        </div>
        <div class="frw-row">
          <span class="frw-label">语言</span>
          <button class="btn sm" :class="{ primary: locale === 'zh' }" @click="locale = 'zh'">中文</button>
          <button class="btn sm" :class="{ primary: locale === 'en' }" @click="locale = 'en'">English</button>
        </div>
        <p class="muted" style="font-size: 11.5px">之后可在「设置」随时修改。</p>
      </template>

      <!-- 3 环境检测 -->
      <template v-if="step === 3">
        <h2>🔍 {{ '环境检测' }}</h2>
        <div class="frw-row" style="align-items: center">
          <span class="tag" :class="brewInfo.ok ? 'ok' : 'warn'" style="font-size: 11px">
            {{ brewInfo.ok ? '✓' : '!' }}
          </span>
          <span style="font-size: 12.5px">{{ brewInfo.text }}</span>
        </div>
        <p class="muted" style="font-size: 11.5px">
          Homebrew 用于服务安装与管理；未安装时核心功能（端口 / Hosts / 工具箱 / 站点）全部可用。
        </p>
      </template>

      <!-- 导航 -->
      <div class="frw-nav">
        <button v-if="step > 1" class="btn sm" @click="step--">←</button>
        <span style="flex: 1"></span>
        <button class="btn sm" :disabled="finishing" @click="finish">{{ t('wizard.skip') }}</button>
        <button v-if="step < steps" class="btn sm primary" @click="step++">{{ t('wizard.next') }}</button>
        <button v-else class="btn sm primary" :disabled="finishing" @click="finish">
          <span v-if="finishing" class="spin"></span>
          {{ t('wizard.done') }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.frw-mask {
  position: fixed;
  inset: 0;
  background: color-mix(in srgb, var(--bg-0, #000) 70%, transparent);
  backdrop-filter: blur(6px);
  z-index: 200;
  display: flex;
  align-items: center;
  justify-content: center;
}
.frw-card {
  width: min(520px, 92vw);
  background: var(--panel);
  border: 1px solid var(--line);
  border-radius: 16px;
  padding: 22px 24px;
  box-shadow: 0 18px 60px rgb(0 0 0 / 35%);
}
.frw-steps {
  display: flex;
  align-items: center;
  gap: 6px;
  margin-bottom: 16px;
}
.frw-dot {
  width: 22px;
  height: 4px;
  border-radius: 2px;
  background: var(--bg-3);
  transition: background var(--dur-fast) var(--ease-out);
}
.frw-dot.on {
  background: var(--accent);
}
.frw-progress {
  margin-left: auto;
  font-size: 10px;
  color: var(--text-3);
}
.frw-card h2 {
  margin: 0 0 10px;
  font-size: 18px;
}
.frw-lead {
  font-size: 13px;
  margin: 0 0 12px;
}
.frw-list {
  margin: 0;
  padding-left: 4px;
  list-style: none;
  font-size: 12.5px;
  display: grid;
  gap: 6px;
}
.frw-row {
  display: flex;
  gap: 8px;
  align-items: center;
  margin-bottom: 10px;
}
.frw-label {
  font-size: 12.5px;
  min-width: 40px;
  color: var(--text-3);
}
.frw-nav {
  display: flex;
  gap: 8px;
  margin-top: 18px;
  align-items: center;
}
</style>
