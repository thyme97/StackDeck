// JSON → TypeScript 接口生成（H16）：零依赖纯函数。
// 嵌套对象展开为独立 interface；同形对象合并复用（数组元素不产生冗余 union）；
// 混合原始类型数组输出 union；非法 JSON 返回 error。

interface EmitResult {
  code: string
  error: string
}

export function jsonToTs(rootName: string, src: string): EmitResult {
  let data: unknown
  try {
    data = JSON.parse(src)
  } catch (e) {
    return { code: '', error: `JSON 解析失败: ${String(e).replace(/^SyntaxError:\s*/, '')}` }
  }

  const lines: string[] = []
  const usedNames = new Set<string>()
  const shapeToName = new Map<string, string>()

  const pascal = (s: string) => {
    const out = s
      .replace(/[^a-zA-Z0-9]+(.)?/g, (_, c: string | undefined) => (c ? c.toUpperCase() : ''))
      .replace(/^./, (c) => c.toUpperCase())
    return out || 'Root'
  }
  const safeKey = (k: string) => (/^[A-Za-z_$][A-Za-z0-9_$]*$/.test(k) ? k : JSON.stringify(k))
  const uniqueName = (base: string) => {
    let n = base
    let i = 2
    while (usedNames.has(n)) n = base + i++
    usedNames.add(n)
    return n
  }

  const tsType = (v: unknown, hint: string): string => {
    if (v === null) return 'null'
    if (Array.isArray(v)) {
      if (v.length === 0) return 'unknown[]'
      const t = [...new Set(v.map((x) => tsType(x, hint)))]
      return t.length === 1 ? `${t[0]}[]` : `(${t.join(' | ')})[]`
    }
    if (typeof v === 'object') {
      const obj = v as Record<string, unknown>
      const fields = Object.keys(obj)
        .map((k) => `${safeKey(k)}: ${tsType(obj[k], hint + '_' + k)}`)
        .map((l) => '  ' + l)
      const sig = fields.join(';')
      const seen = shapeToName.get(sig)
      if (seen) return seen
      const name = uniqueName(pascal(hint))
      shapeToName.set(sig, name)
      lines.push(`export interface ${name} {`)
      lines.push(...fields)
      lines.push('}')
      return name
    }
    if (typeof v === 'number') return 'number'
    if (typeof v === 'boolean') return 'boolean'
    return 'string'
  }

  const root = pascal(rootName.trim() || 'Root')
  if (data !== null && typeof data === 'object' && !Array.isArray(data)) {
    tsType(data, root)
  } else {
    // 根为原始值/数组：输出 type 别名
    lines.push(`export type ${root} = ${tsType(data, root)}`)
  }
  return { code: lines.join('\n'), error: '' }
}
