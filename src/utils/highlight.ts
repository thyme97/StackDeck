// 轻量配置语法着色（G2）：零依赖，先转义再分词，span class 着色。
// 支持nginx（.conf）/ ini（.ini .env）/ yaml（.yml .yaml）；未知后缀用通用规则。
import { escapeHtml } from './markdown'

export type Lang = 'nginx' | 'ini' | 'yaml' | 'generic'

export function langForPath(path: string): Lang {
  const p = path.toLowerCase()
  if (p.endsWith('.conf')) return 'nginx'
  if (p.endsWith('.ini') || p.endsWith('.env') || p.includes('.env.')) return 'ini'
  if (p.endsWith('.yml') || p.endsWith('.yaml')) return 'yaml'
  return 'generic'
}

const NGINX_KEYWORDS =
  'server|location|http|events|upstream|listen|server_name|root|index|proxy_pass|include|return|rewrite|try_files|fastcgi_pass|ssl_certificate|access_log|error_log|worker_processes|autoindex|charset|client_max_body_size'
const INI_KEYWORDS =
  'Listen|Port|Socket|Bind|User|Group|MaxConnections|Timeout|LogLevel|DataDirectory|port|bind|requirepass|appendonly|maxmemory|dir|dbfilename'
const YAML_KEYWORDS = 'version|services|volumes|networks|environment|image|ports|depends_on|restart|container_name|build'

function span(cls: string, text: string): string {
  return `<span class="hl-${cls}">${text}</span>`
}

/** 行级着色（输入为单行转义后文本） */
function highlightLine(line: string, lang: Lang): string {
  if (!line.trim()) return line
  // 注释（# ; //）——nginx/ini/yaml 通用
  const cmt = line.match(/^(\s*)(#|;|\/\/)(.*)$/)
  if (cmt) return cmt[1] + span('comment', cmt[2] + cmt[3])
  const kw =
    lang === 'nginx' ? NGINX_KEYWORDS : lang === 'ini' ? INI_KEYWORDS : lang === 'yaml' ? YAML_KEYWORDS : ''
  // ini section [x]
  if (lang === 'ini' || lang === 'generic') {
    const sec = line.match(/^(\s*)(\[[^\]]+\])(.*)$/)
    if (sec) return sec[1] + span('kw', sec[2]) + sec[3]
  }
  // key: value / key = value / key value（nginx 指令）
  const kv = line.match(/^(\s*)([A-Za-z_][\w.-]*)(\s*[:=]\s*| +)(.*)$/)
  if (kv) {
    const [, indent, key, sep, rest] = kv
    const keyHtml = kw && new RegExp(`^(${kw})$`).test(key) ? span('kw', key) : span('key', key)
    let restHtml = rest
    // 字符串（单双引号）
    restHtml = restHtml.replace(/(&quot;.*?&quot;|&#39;.*?&#39;)/g, (m) => span('str', m))
    // 数字 + 单位
    restHtml = restHtml.replace(/\b(\d+(?:\.\d+)?(?:k|K|m|M|g|G|s|ms|h|d|B|KB|MB|GB)?\b)/g, (m) => span('num', m))
    return indent + keyHtml + sep + restHtml
  }
  return line
}

/** 配置文本 → 高亮 HTML（先全文转义，再逐行着色；纯函数） */
export function highlightConfig(text: string, lang: Lang): string {
  return escapeHtml(text)
    .split('\n')
    .map((l) => highlightLine(l, lang))
    .join('\n')
}
