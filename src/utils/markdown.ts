// Mini Markdown 渲染器（F7）：零依赖，先全文转义再按行转换，防 XSS。
// 支持：# 标题 / - 无序列表 / 1. 有序列表 / ``` 代码块 / > 引用 / **粗** *斜* `行内码` [文本](http(s)://链接) / 空行分段

export function escapeHtml(s: string): string {
  return s
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;')
}

/** 行内转换（输入已转义） */
function inline(s: string): string {
  return s
    .replace(/`([^`]+)`/g, '<code>$1</code>')
    .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
    .replace(/\*([^*]+)\*/g, '<em>$1</em>')
    .replace(/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, '<a href="$2" target="_blank" rel="noopener">$1</a>')
}

/** Markdown → HTML（纯函数） */
export function mdToHtml(src: string): string {
  const lines = escapeHtml(src).split('\n')
  const out: string[] = []
  let inCode = false
  let listMode: '' | 'ul' | 'ol' = ''
  const closeList = () => {
    if (listMode) {
      out.push(`</${listMode}>`)
      listMode = ''
    }
  }
  for (const raw of lines) {
    const line = raw.replace(/\s+$/, '')
    // 代码块围栏
    if (line.trimStart().startsWith('```')) {
      if (inCode) {
        out.push('</code></pre>')
        inCode = false
      } else {
        closeList()
        out.push('<pre><code>')
        inCode = true
      }
      continue
    }
    if (inCode) {
      out.push(line)
      continue
    }
    if (!line.trim()) {
      closeList()
      continue
    }
    const h = line.match(/^(#{1,6})\s+(.*)$/)
    if (h) {
      closeList()
      const n = h[1].length
      out.push(`<h${n}>${inline(h[2])}</h${n}>`)
      continue
    }
    if (/^\s*[-*]\s+/.test(line)) {
      if (listMode !== 'ul') {
        closeList()
        out.push('<ul>')
        listMode = 'ul'
      }
      out.push(`<li>${inline(line.replace(/^\s*[-*]\s+/, ''))}</li>`)
      continue
    }
    if (/^\s*\d+\.\s+/.test(line)) {
      if (listMode !== 'ol') {
        closeList()
        out.push('<ol>')
        listMode = 'ol'
      }
      out.push(`<li>${inline(line.replace(/^\s*\d+\.\s+/, ''))}</li>`)
      continue
    }
    if (/^&gt;\s?/.test(line)) {
      closeList()
      out.push(`<blockquote>${inline(line.replace(/^&gt;\s?/, ''))}</blockquote>`)
      continue
    }
    closeList()
    out.push(`<p>${inline(line)}</p>`)
  }
  closeList()
  if (inCode) out.push('</code></pre>')
  return out.join('\n')
}
