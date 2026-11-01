// i18n 完整性守卫（F15）：防「静默缺键」回归（round 131 教训固化）
// 1) ZH/EN 键集合完全相等（源码静态提取）
// 2) registry 全部 label()/desc() 运行时返回值不是键名字面量（t() 缺键返回键名）
import { describe, expect, it } from 'vitest'
import { TOOL_CATS } from '../toolsRegistry'
import i18nRaw from '../i18n/index.ts?raw'

function extractKeys(section: string): Set<string> {
  const keys = new Set<string>()
  const re = /^  '([^']+)':/gm
  let m: RegExpExecArray | null
  while ((m = re.exec(section))) keys.add(m[1])
  return keys
}

const zhSection = i18nRaw.slice(0, i18nRaw.indexOf('const en: Dict'))
const enSection = i18nRaw.slice(i18nRaw.indexOf('const en: Dict'))
const zhKeys = extractKeys(zhSection)
const enKeys = extractKeys(enSection)

describe('i18n integrity', () => {
  it('both sections parsed non-trivially', () => {
    expect(zhKeys.size).toBeGreaterThan(300)
    expect(enKeys.size).toBeGreaterThan(300)
  })

  it('ZH/EN key sets are identical', () => {
    const onlyZh = [...zhKeys].filter((k) => !enKeys.has(k))
    const onlyEn = [...enKeys].filter((k) => !zhKeys.has(k))
    expect(onlyZh, `keys missing in EN: ${onlyZh.join(', ')}`).toEqual([])
    expect(onlyEn, `keys missing in ZH: ${onlyEn.join(', ')}`).toEqual([])
  })

  it('registry labels/descs resolve to real translations (not key names)', () => {
    const bad: string[] = []
    for (const cat of TOOL_CATS) {
      const lbl = cat.label()
      if (!lbl || lbl.startsWith('tools.') || lbl.startsWith('la.') || lbl.startsWith('clip.') || lbl.startsWith('mock.') || lbl.startsWith('docker.') || lbl.startsWith('disk.')) {
        bad.push(`cat ${cat.id} label="${lbl}"`)
      }
      for (const st of cat.subs) {
        const d = st.desc()
        if (!d || d.startsWith('tools.')) {
          bad.push(`sub ${cat.id}/${st.key} desc="${d}"`)
        }
        const lb = st.label()
        if (!lb || lb === st.key || lb.startsWith('tools.') || lb.startsWith('clip.') || lb.startsWith('mock.') || lb.startsWith('docker.') || lb.startsWith('la.') || lb.startsWith('disk.')) {
          bad.push(`sub ${cat.id}/${st.key} label="${lb}"`)
        }
      }
    }
    expect(bad, bad.join('; ')).toEqual([])
  })
})

// 升级守卫（round 147）：扫描全部 .vue/.ts 源码里的 t('key') 字面量，断言键在 ZH/EN 都存在
import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join } from 'node:path'

function walk(dir: string, exts: string[], out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    if (name === 'node_modules' || name.startsWith('.')) continue
    const p = join(dir, name)
    const st = statSync(p)
    if (st.isDirectory()) walk(p, exts, out)
    else if (exts.some((e) => name.endsWith(e))) out.push(p)
  }
  return out
}

describe('i18n vue-usage guard', () => {
  it('every t(\'key\') literal in sources exists in both locales', () => {
    const roots = ['src/views', 'src/components', 'src/composables', 'src/api']
    const used = new Set<string>()
    for (const root of roots) {
      for (const f of walk(root, ['.vue', '.ts'])) {
        if (f.includes('__tests__')) continue
        const text = readFileSync(f, 'utf8')
        const re = /\bt\('([a-zA-Z0-9_.]+)'\s*\)/g
        let m: RegExpExecArray | null
        while ((m = re.exec(text))) {
          // 排除动态拼接：t('prefix' + var) 形式的 prefix（后随 + 号）跳过
          const after = text.slice(m.index + m[0].length, m.index + m[0].length + 4)
          if (after.trimStart().startsWith('+')) continue
          used.add(m[1])
        }
      }
    }
    expect(used.size).toBeGreaterThan(200)
    const missing = [...used].filter((k) => !zhKeys.has(k) || !enKeys.has(k))
    expect(missing, `missing in locales: ${missing.join(', ')}`).toEqual([])
  })
})
