// 工具箱注册表（无组件依赖）：Tools.vue 渲染 + CommandPalette 搜索共用。
// 新增工具：此处加一条 + 对应分类组件内实现卡片（Tools.vue 的 comp 映射不用动）。
import { t } from './i18n'

export interface ToolSub {
  key: string
  label: () => string
  desc: () => string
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
      { key: 'base64', label: () => t('tools.base64'), desc: () => D('base64') },
      { key: 'hex', label: () => t('tools.hex'), desc: () => D('hex') },
      { key: 'url', label: () => t('tools.url'), desc: () => D('url') },
      { key: 'jsonEscape', label: () => t('tools.jsonEscape'), desc: () => D('jsonEscape') },
      { key: 'json', label: () => t('tools.jsonFmt'), desc: () => D('json') },
      { key: 'textStats', label: () => t('tools.textStats'), desc: () => D('textStats') }
    ]
  },
  {
    id: 'crypto',
    label: () => t('tools.catCrypto'),
    subs: [
      { key: 'hash', label: () => t('tools.hash'), desc: () => D('hash') },
      { key: 'hmac', label: () => t('tools.hmac'), desc: () => D('hmac') },
      { key: 'aes', label: () => t('tools.aes'), desc: () => D('aes') },
      { key: 'aesModes', label: () => t('tools.aesModes'), desc: () => D('aesModes') },
      { key: 'rsa', label: () => t('tools.rsa'), desc: () => D('rsa') },
      { key: 'password', label: () => t('tools.password'), desc: () => D('password') },
      { key: 'randomKey', label: () => t('tools.randomKey'), desc: () => D('randomKey') },
      { key: 'jwt', label: () => t('tools.jwt'), desc: () => D('jwt') },
      { key: 'jasypt', label: () => t('tools.jasypt'), desc: () => D('jasypt') },
      { key: 'jsonFields', label: () => t('tools.jsonFields'), desc: () => D('jsonFields') },
      { key: 'sm3', label: () => t('tools.sm3'), desc: () => D('sm3') },
      { key: 'sm4', label: () => t('tools.sm4'), desc: () => D('sm4') },
      { key: 'sm2', label: () => t('tools.sm2'), desc: () => D('sm2') }
    ]
  },
  {
    id: 'generate',
    label: () => t('tools.catGenerate'),
    subs: [
      { key: 'uuid', label: () => t('tools.uuid'), desc: () => D('uuid') },
      { key: 'snowflake', label: () => t('tools.snowflake'), desc: () => D('snowflake') },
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
      { key: 'color', label: () => t('tools.color'), desc: () => D('color') },
      { key: 'contrast', label: () => t('tools.contrast'), desc: () => D('contrast') },
      { key: 'case', label: () => t('tools.case'), desc: () => D('case') },
      { key: 'jsonYaml', label: () => t('tools.jsonYaml'), desc: () => D('jsonYaml') },
      { key: 'json2ts', label: () => t('tools.json2ts'), desc: () => D('json2ts') }
    ]
  },
  {
    id: 'network',
    label: () => t('tools.catNetwork'),
    subs: [
      { key: 'ping', label: () => t('tools.ping'), desc: () => D('ping') },
      { key: 'dns', label: () => t('tools.dns'), desc: () => D('dns') },
      { key: 'http', label: () => t('tools.http'), desc: () => D('http') },
      { key: 'proxy', label: () => t('tools.proxy'), desc: () => D('proxy') },
      { key: 'dnsWild', label: () => t('tools.dnsWild'), desc: () => D('dnsWild') },
      { key: 'urlParse', label: () => t('tools.urlParse'), desc: () => D('urlParse') },
      { key: 'ipCalc', label: () => t('tools.ipCalc'), desc: () => D('ipCalc') },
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
      { key: 'fileHash', label: () => t('tools.fileHash'), desc: () => D('fileHash') },
      { key: 'batchCheck', label: () => t('tools.batchCheck'), desc: () => D('batchCheck') },
      { key: 'fileB64', label: () => t('tools.fileB64'), desc: () => D('fileB64') },
      { key: 'sqlite', label: () => t('tools.sqlite'), desc: () => D('sqlite') },
      { key: 'diff', label: () => t('tools.diff'), desc: () => D('diff') },
      { key: 'share', label: () => t('tools.share'), desc: () => D('share') },
      { key: 'textStats', label: () => t('tools.textStats'), desc: () => D('textStats') }
    ]
  },
  {
    id: 'env',
    label: () => t('tools.catEnv'),
    subs: [
      { key: 'npmRegistry', label: () => 'npm 镜像源', desc: () => D('npmRegistry') },
      { key: 'composerRegistry', label: () => 'Composer 镜像源', desc: () => D('composerRegistry') },
      { key: 'dotenv', label: () => t('tools.dotenv'), desc: () => D('dotenv') },
      { key: 'brewMaintain', label: () => t('tools.brewMaintain'), desc: () => D('brewMaintain') },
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
