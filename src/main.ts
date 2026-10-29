import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import router from './router'
import './styles/main.css'

const app = createApp(App).use(createPinia()).use(router)

// 全局错误收集：巡检与排障用（window.__appErrors 最近 20 条）
const appErrors: string[] = []
;(window as any).__appErrors = appErrors
app.config.errorHandler = (err, _instance, info) => {
  appErrors.push(`[${info}] ${err}`)
  if (appErrors.length > 20) appErrors.shift()
  console.error(err)
}
window.addEventListener('unhandledrejection', (e) => {
  appErrors.push(`[unhandledrejection] ${e.reason}`)
  if (appErrors.length > 20) appErrors.shift()
})

app.mount('#app')
