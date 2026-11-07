// 工具箱注册表（无组件依赖）：Tools.vue 渲染 + CommandPalette 搜索共用。
// 新增工具：此处加一条 + 对应分类组件内实现卡片（Tools.vue 的 comp 映射不用动）。
import { t } from './i18n'

export interface ToolSub {
  key: string
  label: () => string
  desc: () => string
  /** WIN-W6：仅 macOS 可用（如 brew 维护），Windows 侧边栏隐藏 */
  macOnly?: true
}

export interface ToolCat {
  id: string
  label: () => string
  subs: ToolSub[]
}

const D = (k: string) => t('tools.desc.' + k)

export const TOOL_CATS: ToolCat[] = [
  {
    id: 'encode',
    label: () => t('tools.catEncode'),
    subs: [
      { key: 'codec', label: () => t('tools.codec'), desc: () => D('base64') },
      { key: 'jsonTools', label: () => t('tools.jsonTools'), desc: () => D('json') },
    ]
  },
  {
    id: 'crypto',
    label: () => t('tools.catCrypto'),
    subs: [
      { key: 'hashHmac', label: () => t('tools.hash') + ' / HMAC', desc: () => D('hash') },
      { key: 'symmetric', label: () => t('tools.symCrypt'), desc: () => D('aesModes') },
      { key: 'asymmetric', label: () => t('tools.asymCrypt'), desc: () => D('rsa') },
      { key: 'keygen', label: () => t('tools.keygen'), desc: () => D('randomKey') },
      { key: 'jwt', label: () => t('tools.jwt'), desc: () => D('jwt') },
      { key: 'jasyptGroup', label: () => t('tools.jasyptGroup'), desc: () => D('jasypt') }
    ]
  },
  {
    id: 'generate',
    label: () => t('tools.catGenerate'),
    subs: [
      { key: 'ids', label: () => t('tools.idsGen'), desc: () => D('uuid') },
      { key: 'fake', label: () => t('tools.fake'), desc: () => D('fake') },
      { key: 'qrcode', label: () => t('tools.qrcode'), desc: () => D('qrcode') }
    ]
  },
  {
    id: 'convert',
    label: () => t('tools.catConvert'),
    subs: [
      { key: 'timestamp', label: () => t('tools.timestamp'), desc: () => D('timestamp') },
      { key: 'cron', label: () => t('tools.cron'), desc: () => D('cron') },
      { key: 'base', label: () => t('tools.base'), desc: () => D('base') },
      { key: 'colorTools', label: () => t('tools.colorTools'), desc: () => D('color') },
      { key: 'case', label: () => t('tools.case'), desc: () => D('case') },
      { key: 'jsonConv', label: () => t('tools.jsonConv'), desc: () => D('jsonYaml') }
    ]
  },
  {
    id: 'network',
    label: () => t('tools.catNetwork'),
    subs: [
      { key: 'netDiag', label: () => t('tools.netDiag'), desc: () => D('ping') },
      { key: 'parseCalc', label: () => t('tools.parseCalc'), desc: () => D('urlParse') },
      { key: 'proxy', label: () => t('tools.proxy'), desc: () => D('proxy') },
      { key: 'mockServer', label: () => t('mock.title'), desc: () => D('mock') }
    ]
  },
  {
    id: 'file',
    label: () => t('tools.catFile'),
    subs: [
      { key: 'regex', label: () => t('tools.regex'), desc: () => D('regex') },
      { key: 'diskScan', label: () => t('disk.title'), desc: () => D('diskScan') },
      { key: 'markdown', label: () => t('tools.markdown'), desc: () => D('markdown') },
      { key: 'htmlPrev', label: () => t('tools.htmlPrev'), desc: () => D('htmlPrev') },
      { key: 'fileConv', label: () => t('tools.fileConv'), desc: () => D('fileHash') },
      { key: 'batchCheck', label: () => t('tools.batchCheck'), desc: () => D('batchCheck') },
      { key: 'sqlite', label: () => t('tools.sqlite'), desc: () => D('sqlite') },
      { key: 'diff', label: () => t('tools.diff'), desc: () => D('diff') },
      { key: 'share', label: () => t('tools.share'), desc: () => D('share') }
    ]
  },
  {
    id: 'env',
    label: () => t('tools.catEnv'),
    subs: [
      { key: 'npmRegistry', label: () => 'npm 镜像源', desc: () => D('npmRegistry') },
      { key: 'composerRegistry', label: () => 'Composer 镜像源', desc: () => D('composerRegistry') },
      { key: 'dotenv', label: () => t('tools.dotenv'), desc: () => D('dotenv') },
      { key: 'brewMaintain', label: () => t('tools.brewMaintain'), desc: () => D('brewMaintain'), macOnly: true },
      { key: 'cacheClean', label: () => t('tools.cacheClean'), desc: () => D('cacheClean') },
      { key: 'npmGlobals', label: () => t('tools.npmGlobals'), desc: () => D('npmGlobals') },
      { key: 'launchAgents', label: () => t('la.title'), desc: () => D('launchAgents') }
    ]
  },
  {
    id: 'clipboard',
    label: () => t('tools.catClipboard'),
    subs: [{ key: 'clipboard', label: () => t('clip.title'), desc: () => D('clipboard') }]
  },
  {
    id: 'containers',
    label: () => t('tools.catContainers'),
    subs: [{ key: 'docker', label: () => t('docker.title'), desc: () => D('docker') }]
  }
]

export const TOOL_COUNT = TOOL_CATS.reduce((n, c) => n + c.subs.length, 0)
