// 通用小工具

/// 统一的错误文案：剥掉 Tauri invoke 错误的 "Error: " 前缀
export const errText = (e: unknown): string =>
  String(e).replace(/^Error:\s*/, '')
