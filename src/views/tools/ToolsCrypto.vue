<script setup lang="ts">
// 摘要与加密：哈希 / HMAC / AES-256-GCM / 密码生成 / 随机密钥
import { ref, computed, watch } from 'vue'
import { invoke } from '../../api/client'
import { useToastStore } from '../../stores/services'
import { useCopy } from '../../composables/useCopy'
import { errText } from '../../utils'
import { t } from '../../i18n'

const toasts = useToastStore()
const { copy } = useCopy()

// 哈希
const hashIn = ref('')
const hashAlgo = ref('sha256')
const hashOut = ref('')
async function doHash() {
  try {
    hashOut.value = await invoke<string>('hash_text', { text: hashIn.value, algo: hashAlgo.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// HMAC
const hmacIn = ref('')
const hmacKey = ref('')
const hmacAlgo = ref('sha256')
const hmacOut = ref('')
async function doHmac() {
  try {
    hmacOut.value = await invoke<string>('hmac_text', {
      text: hmacIn.value,
      key: hmacKey.value,
      algo: hmacAlgo.value
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// AES-256-GCM
const aesIn = ref('')
const aesKey = ref('')
const aesOut = ref('')
async function aesEncrypt() {
  try {
    aesOut.value = await invoke<string>('aes_gcm_encrypt', { text: aesIn.value, key: aesKey.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function aesDecrypt() {
  try {
    aesOut.value = await invoke<string>('aes_gcm_decrypt', { cipherB64: aesIn.value, key: aesKey.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// AES-CBC / ECB（Key/IV 显式 hex 输入；CBC 密文自带 IV，可留空）
const cbcIn = ref('')
const cbcKey = ref('')
const cbcIv = ref('')
const cbcOut = ref('')
async function cbcEncrypt() {
  try {
    const kh = keyHexResolved.value
    if (!keyOk(kh)) {
      toasts.error(t('tools.symKeyBad', { n: symKeyBytes.value }))
      return
    }
    cbcOut.value = outFromB64(await invoke<string>('aes_cbc_encrypt', { text: cbcIn.value, keyHex: kh, ivHex: cbcIv.value }))
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function cbcDecrypt() {
  try {
    const kh = keyHexResolved.value
    const cb = cipherB64Resolved.value
    if (!keyOk(kh)) {
      toasts.error(t('tools.symKeyBad', { n: symKeyBytes.value }))
      return
    }
    if (!cb) {
      toasts.error(t('tools.symCipherBad'))
      return
    }
    cbcOut.value = await invoke<string>('aes_cbc_decrypt', { cipherB64: cb, keyHex: kh, ivHex: cbcIv.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function ecbEncrypt() {
  try {
    const kh = keyHexResolved.value
    if (!keyOk(kh)) {
      toasts.error(t('tools.symKeyBad', { n: symKeyBytes.value }))
      return
    }
    cbcOut.value = outFromB64(await invoke<string>('aes_ecb_encrypt', { text: cbcIn.value, keyHex: kh }))
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function ecbDecrypt() {
  try {
    const kh = keyHexResolved.value
    const cb = cipherB64Resolved.value
    if (!keyOk(kh)) {
      toasts.error(t('tools.symKeyBad', { n: symKeyBytes.value }))
      return
    }
    if (!cb) {
      toasts.error(t('tools.symCipherBad'))
      return
    }
    cbcOut.value = await invoke<string>('aes_ecb_decrypt', { cipherB64: cb, keyHex: kh })
  } catch (e) {
    toasts.error(errText(e))
  }
}
// M64：对称加密细配置（位数/编码）
const symBits = ref<'128' | '192' | '256'>('256')
const symKeyFmt = ref<'hex' | 'base64'>('hex')
const symOutFmt = ref<'base64' | 'hex'>('base64')
const symKeyBytes = computed(() => (symBits.value === '128' ? 16 : symBits.value === '192' ? 24 : 32))
const bytesToHex = (b: Uint8Array) => Array.from(b, (x) => x.toString(16).padStart(2, '0')).join('')
const keyHexResolved = computed(() => {
  const v = cbcKey.value.trim()
  if (!v) return ''
  try {
    if (symKeyFmt.value === 'hex') return v.toLowerCase()
    return bytesToHex(new Uint8Array(Array.from(atob(v), (ch) => ch.charCodeAt(0))))
  } catch {
    return ''
  }
})
const cipherB64Resolved = computed(() => {
  const v = cbcIn.value.trim()
  if (!v || symOutFmt.value === 'base64') return v
  try {
    if (v.length % 2 !== 0 || /[^0-9a-fA-F]/.test(v)) return ''
    let s = ''
    for (let i = 0; i < v.length; i += 2) s += String.fromCharCode(parseInt(v.slice(i, i + 2), 16))
    return btoa(s)
  } catch {
    return ''
  }
})
function outFromB64(b64: string): string {
  if (symOutFmt.value === 'base64') return b64
  return bytesToHex(new Uint8Array(Array.from(atob(b64), (ch) => ch.charCodeAt(0))))
}
function keyOk(kh: string): boolean {
  return kh.length === symKeyBytes.value * 2 && /^[0-9a-f]+$/.test(kh)
}
async function fillSymKey(target: 'key' | 'iv') {
  try {
    const hex = await invoke<string>('random_key_hex', { bytes: target === 'key' ? symKeyBytes.value : 16 })
    if (target === 'key') {
      cbcKey.value =
        symKeyFmt.value === 'hex' ? hex : btoa(String.fromCharCode(...new Uint8Array((hex.match(/../g) ?? []).map((h) => parseInt(h, 16)))))
    } else {
      cbcIv.value = hex
    }
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 密码生成
const pwLen = ref(20)
const pwUpper = ref(true)
const pwLower = ref(true)
const pwDigits = ref(true)
const pwSymbols = ref(true)
const pwNoAmbiguous = ref(false)
const pwOut = ref('')
async function doPassword() {
  try {
    pwOut.value = await invoke<string>('password_gen', {
      length: pwLen.value,
      upper: pwUpper.value,
      lower: pwLower.value,
      digits: pwDigits.value,
      symbols: pwSymbols.value,
      excludeAmbiguous: pwNoAmbiguous.value
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// 随机密钥
const keyBytes = ref(32)
const keyEnc = ref('hex')
const keyOut = ref('')
async function doRandomKey() {
  try {
    keyOut.value = await invoke<string>('random_bytes', {
      bytes: keyBytes.value,
      encoding: keyEnc.value
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// RSA 非对称加密（加密/验签用公钥，解密/签名用私钥）
const rsaBits = ref(2048)
const rsaPub = ref('')
const rsaPriv = ref('')
const rsaIn = ref('')
const rsaOut = ref('')
const rsaVerifyState = ref<boolean | null>(null)
const rsaBusy = ref(false)
async function rsaGen() {
  rsaBusy.value = true
  try {
    const [sk, pk] = await invoke<[string, string]>('rsa_generate', { bits: rsaBits.value })
    rsaPriv.value = sk
    rsaPub.value = pk
    toasts.success(t('tools.rsaGen') + ' ✓')
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    rsaBusy.value = false
  }
}
async function rsaEncrypt() {
  rsaVerifyState.value = null
  try {
    rsaOut.value = await invoke<string>('rsa_encrypt', { text: rsaIn.value, publicPem: rsaPub.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function rsaDecrypt() {
  rsaVerifyState.value = null
  try {
    rsaOut.value = await invoke<string>('rsa_decrypt', { cipherB64: rsaIn.value, privatePem: rsaPriv.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function rsaSign() {
  rsaVerifyState.value = null
  try {
    rsaOut.value = await invoke<string>('rsa_sign', { text: rsaIn.value, privatePem: rsaPriv.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function rsaVerifyNow() {
  try {
    rsaVerifyState.value = await invoke<boolean>('rsa_verify', {
      text: rsaIn.value,
      signatureB64: rsaOut.value,
      publicPem: rsaPub.value
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

const algos = ['md5', 'sha1', 'sha224', 'sha256', 'sha384', 'sha512']
const hmacAlgos = ['md5', 'sha1', 'sha256', 'sha512']

// JWT 解码（只解码不验签）
interface JwtInfo {
  header: string
  payload: string
  signature: string
  claimsTime: [string, string, boolean][]
  expired: boolean
}
const jwtIn = ref('')
const jwtInfo = ref<JwtInfo | null>(null)
const jwtErr = ref('')
async function doJwt() {
  jwtErr.value = ''
  jwtInfo.value = null
  try {
    jwtInfo.value = await invoke<JwtInfo>('jwt_decode', { token: jwtIn.value })
  } catch (e) {
    jwtErr.value = errText(e)
  }
}

// M65：JWT 签发（HS256/384/512，iat/exp 自动注入，签发即回验）
const jwtPayload = ref('{"sub":"1","role":"admin","name":"StackDeck"}')
const jwtSecret = ref('change-me-secret')
const jwtAlg = ref<'HS256' | 'HS384' | 'HS512'>('HS256')
const jwtTtl = ref<number>(3600)
const jwtToken = ref('')
const jwtSignErr = ref('')
async function doJwtSign() {
  jwtSignErr.value = ''
  try {
    const r = await invoke<{ token: string; iat: number; exp: number }>('jwt_sign', {
      payloadJson: jwtPayload.value,
      secret: jwtSecret.value,
      alg: jwtAlg.value,
      ttlSecs: Math.max(60, Math.round(jwtTtl.value || 3600))
    })
    jwtToken.value = r.token
    jwtIn.value = r.token
    await doJwt()
    toasts.success(t('tools.jwtSignOk'))
  } catch (e) {
    jwtSignErr.value = errText(e)
  }
}

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
// ---- Jasypt（PBEWITHHMACSHA512ANDAES_256 兼容）----
const jpPwd = ref('')
const jpIter = ref<number | null>(1000)
const jpPlain = ref('')
const jpOut = ref('')
const jpRunning = ref(false)
async function jasyptEncrypt() {
  jpRunning.value = true
  try {
    jpOut.value = await invoke<string>('jasypt_encrypt_text', {
      password: jpPwd.value, plain: jpPlain.value, iterations: jpIter.value ?? 1000
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    jpRunning.value = false
  }
}
async function jasyptDecrypt() {
  jpRunning.value = true
  try {
    jpPlain.value = await invoke<string>('jasypt_decrypt_text', {
      password: jpPwd.value, cipherB64: jpOut.value, iterations: jpIter.value ?? 1000
    })
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    jpRunning.value = false
  }
}

// JSON 字段级 Jasypt 加解密
const jfJson = ref('')
const jfPwd = ref('')
const jfFields = ref('password,secret,token')
const jfIter = ref(1000)
const jfOut = ref('')
const jfInfo = ref('')
const jfRunning = ref(false)

async function jsonFieldRun(mode: 'encrypt' | 'decrypt') {
  jfRunning.value = true
  jfInfo.value = ''
  try {
    const fields = jfFields.value.split(',').map((x) => x.trim()).filter(Boolean)
    const r = await invoke<{ result: string; processed: number; warnings: string[] }>(
      mode === 'encrypt' ? 'json_field_encrypt' : 'json_field_decrypt',
      { json: jfJson.value, password: jfPwd.value, fields, iterations: jfIter.value ?? 1000 }
    )
    jfOut.value = r.result
    jfInfo.value = t('tools.jfProcessed', { n: r.processed }) + (r.warnings.length ? ' · ' + r.warnings.join(' ; ') : '')
    if (r.warnings.length) toasts.error(t('tools.jfWarnings'))
  } catch (e) {
    toasts.error(errText(e))
  } finally {
    jfRunning.value = false
  }
}

// ---- SM3 ----
const sm3In = ref('')
const sm3Out = ref('')
async function sm3Hash() {
  sm3Out.value = await invoke<string>('sm3_text', { text: sm3In.value })
}

// ---- SM4-CBC（IV 前缀 base64，与 AES-CBC 卡同风格）----
const sm4Key = ref('')
const sm4Iv = ref('')
const sm4Text = ref('')
const sm4Out = ref('')
async function sm4Enc() {
  try {
    sm4Out.value = await invoke<string>('sm4_cbc_encrypt', { text: sm4Text.value, keyHex: sm4Key.value, ivHex: sm4Iv.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function sm4Dec() {
  try {
    sm4Text.value = await invoke<string>('sm4_cbc_decrypt', { cipherB64: sm4Out.value, keyHex: sm4Key.value, ivHex: sm4Iv.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}

// ---- SM2 签名/验签 ----
interface Sm2Kp {
  secretHex: string
  publicHex: string
}
const sm2Secret = ref('')
const sm2Public = ref('')
const sm2Msg = ref('')
const sm2Sig = ref('')
const sm2VerifyResult = ref<boolean | null>(null)
async function sm2Gen() {
  try {
    const kp = await invoke<Sm2Kp>('sm2_keygen')
    sm2Secret.value = kp.secretHex
    sm2Public.value = kp.publicHex
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function sm2Sign() {
  try {
    sm2Sig.value = await invoke<string>('sm2_sign', { secretHex: sm2Secret.value, message: sm2Msg.value })
    sm2VerifyResult.value = null
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function sm2Verify() {
  try {
    sm2VerifyResult.value = await invoke<boolean>('sm2_verify', {
      publicHex: sm2Public.value, message: sm2Msg.value, sigHex: sm2Sig.value
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}

const props = defineProps<{ sub?: string }>()
// F3：注册表并为 6 组，旧卡片键映射到组（面板内子导航 + 对称加密模式下拉）
const SECTIONS = [
  { k: 'hashHmac', label: () => t('tools.hash') + ' / HMAC', tabs: [{ k: 'hash', i: 'tools.hash' }, { k: 'hmac', i: 'tools.hmac' }, { k: 'sm3', i: 'tools.sm3' }] },
  { k: 'symmetric', label: () => t('tools.symCrypt') },
  { k: 'asymmetric', label: () => t('tools.asymCrypt'), tabs: [{ k: 'rsa', i: 'tools.rsa' }, { k: 'sm2', i: 'tools.sm2' }] },
  { k: 'keygen', label: () => t('tools.keygen'), tabs: [{ k: 'password', i: 'tools.password' }, { k: 'randomKey', i: 'tools.randomKey' }] },
  { k: 'jwt', label: () => t('tools.jwt') },
  { k: 'jasyptGroup', label: () => t('tools.jasyptGroup'), tabs: [{ k: 'jasypt', i: 'tools.jasypt' }, { k: 'jsonFields', i: 'tools.jsonFields' }] }
]
const KEY_TO_SECTION: Record<string, string> = {
  hash: 'hashHmac',
  sm3: 'hashHmac',
  hmac: 'hashHmac',
  aes: 'symmetric',
  aesModes: 'symmetric',
  sm4: 'symmetric',
  rsa: 'asymmetric',
  sm2: 'asymmetric',
  password: 'keygen',
  randomKey: 'keygen',
  jwt: 'jwt',
  jasypt: 'jasyptGroup',
  jsonFields: 'jasyptGroup',
  hashHmac: 'hashHmac',
  symmetric: 'symmetric',
  asymmetric: 'asymmetric',
  keygen: 'keygen',
  jasyptGroup: 'jasyptGroup'
}
const section = ref(KEY_TO_SECTION[props.sub ?? 'hashHmac'] ?? 'hashHmac')
const curTabs = computed(() => SECTIONS.find((s) => s.k === section.value)?.tabs ?? [])
const cardTab = ref(curTabs.value.some((x) => x.k === props.sub) ? (props.sub as string) : curTabs.value[0]?.k ?? '')
watch(
  () => props.sub,
  (sub) => {
    if (sub && KEY_TO_SECTION[sub]) {
      section.value = KEY_TO_SECTION[sub]
      if (curTabs.value.some((x) => x.k === sub)) cardTab.value = sub
    }
    if (!curTabs.value.some((x) => x.k === cardTab.value)) cardTab.value = curTabs.value[0]?.k ?? ''
  }
)
watch(section, () => {
  if (!curTabs.value.some((x) => x.k === cardTab.value)) cardTab.value = curTabs.value[0]?.k ?? ''
})
const pick = (k: string) => section.value === KEY_TO_SECTION[k] && (curTabs.value.length === 0 || cardTab.value === k)
const symMode = ref<'gcm' | 'cbc' | 'ecb' | 'sm4'>('gcm')
</script>

<template>
  <!-- F3：分组子导航 -->
  <div style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px">
    <button
      v-for="s in SECTIONS"
      :key="s.k"
      class="btn sm"
      :class="section === s.k ? 'primary' : ''"
      @click="section = s.k"
    >
      {{ s.label() }}
    </button>
  </div>
  <div v-if="curTabs.length" style="display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 12px">
    <button v-for="tb in curTabs" :key="tb.k" class="btn sm" :class="cardTab === tb.k ? 'primary' : ''" @click="cardTab = tb.k">{{ t(tb.i) }}</button>
  </div>
  <div class="grid-2" style="align-items: start">
    <!-- 对称加密模式选择（F3） -->
    <div v-if="section === 'symmetric'" class="card" style="grid-column: 1 / -1; padding: 10px 14px">
      <div style="display: flex; gap: 8px; align-items: center; flex-wrap: wrap">
        <span class="muted" style="font-size: 12px">{{ t('tools.symMode') }}</span>
        <select class="input" v-model="symMode" style="width: 220px">
          <option value="gcm">AES-256-GCM（{{ t('tools.symRec') }}）</option>
          <option value="cbc">AES-CBC</option>
          <option value="ecb">AES-ECB</option>
          <option value="sm4">SM4-CBC（国密）</option>
        </select>
      </div>
    </div>

    <!-- 哈希 -->
    <div v-if="pick('hash')" class="card">
      <h3>{{ t('tools.hash') }}</h3>
      <div style="display: flex; gap: 8px; margin-bottom: 8px; align-items: center">
        <span class="muted" style="font-size: 12px">{{ t('tools.algo') }}</span>
        <select class="input" v-model="hashAlgo" style="flex: 1">
          <option v-for="a in algos" :key="a" :value="a">{{ a.toUpperCase() }}</option>
        </select>
      </div>
      <textarea class="input mono" rows="3" v-model="hashIn" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="doHash">{{ t('tools.generate') }}</button>
        <button v-if="hashOut" class="btn sm" @click="copy(hashOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="hashOut" class="log-box" style="max-height: 100px">{{ hashOut }}</pre>
    </div>

    <!-- HMAC -->
    <div v-if="pick('hmac')" class="card">
      <h3>{{ t('tools.hmac') }}</h3>
      <div style="display: flex; gap: 8px; margin-bottom: 8px; align-items: center">
        <span class="muted" style="font-size: 12px">{{ t('tools.algo') }}</span>
        <select class="input" v-model="hmacAlgo" style="width: 110px">
          <option v-for="a in hmacAlgos" :key="a" :value="a">{{ a.toUpperCase() }}</option>
        </select>
        <input class="input mono" v-model="hmacKey" :placeholder="t('tools.hmacKey')" style="flex: 1" />
      </div>
      <textarea class="input mono" rows="3" v-model="hmacIn" :placeholder="t('tools.input')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="doHmac">{{ t('tools.generate') }}</button>
        <button v-if="hmacOut" class="btn sm" @click="copy(hmacOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="hmacOut" class="log-box" style="max-height: 100px">{{ hmacOut }}</pre>
    </div>

    <!-- AES -->
    <div v-if="pick('aes') && symMode === 'gcm'" class="card">
      <h3>{{ t('tools.aes') }}</h3>
      <input class="input mono" v-model="aesKey" :placeholder="t('tools.aesKey')" style="width: 100%; margin-bottom: 8px" />
      <textarea class="input mono" rows="3" v-model="aesIn" :placeholder="t('tools.input') + ' / ' + t('tools.cipherPlaceholder')" />
      <div class="btn-group" style="margin: 10px 0">
        <button class="btn sm primary" @click="aesEncrypt">{{ t('tools.encrypt') }}</button>
        <button class="btn sm" @click="aesDecrypt">{{ t('tools.decrypt') }}</button>
        <button v-if="aesOut" class="btn sm" @click="copy(aesOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="aesOut" class="log-box" style="max-height: 120px">{{ aesOut }}</pre>
    </div>

    <!-- AES-CBC / ECB -->
    <div v-if="pick('aesModes') && (symMode === 'cbc' || symMode === 'ecb')" class="card">
      <h3>{{ t('tools.aesModes') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.aesModesHint') }}</div>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 8px; flex-wrap: wrap">
        <span class="muted" style="font-size: 12px">{{ t('tools.symBits') }}</span>
        <select class="input" v-model="symBits" style="width: 108px">
          <option value="128">AES-128</option>
          <option value="192">AES-192</option>
          <option value="256">AES-256</option>
        </select>
        <span class="muted" style="font-size: 12px">{{ t('tools.symKeyEnc') }}</span>
        <select class="input" v-model="symKeyFmt" style="width: 96px">
          <option value="hex">Hex</option>
          <option value="base64">Base64</option>
        </select>
        <span class="muted" style="font-size: 12px">{{ t('tools.symOutEnc') }}</span>
        <select class="input" v-model="symOutFmt" style="width: 96px">
          <option value="base64">Base64</option>
          <option value="hex">Hex</option>
        </select>
        <span class="tag mono" :title="t('tools.symPadNote')" style="font-size: 10.5px">PKCS7</span>
      </div>
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input class="input mono" v-model="cbcKey" :placeholder="symKeyFmt === 'hex' ? t('tools.aesKeyHex') : t('tools.symKeyB64')" style="flex: 1" />
        <button class="btn sm" :title="t('tools.randKey')" @click="fillSymKey('key')">🎲</button>
      </div>
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input class="input mono" v-model="cbcIv" :placeholder="t('tools.aesIvHex')" style="flex: 1" />
        <button class="btn sm" :title="t('tools.randIv')" @click="fillSymKey('iv')">🎲</button>
      </div>
      <textarea class="input mono" rows="3" v-model="cbcIn" :placeholder="t('tools.input') + ' / ' + t('tools.cipherPlaceholder')" />
      <div class="btn-group" style="margin: 10px 0; flex-wrap: wrap">
        <button class="btn sm primary" @click="cbcEncrypt">CBC {{ t('tools.encrypt') }}</button>
        <button class="btn sm" @click="cbcDecrypt">CBC {{ t('tools.decrypt') }}</button>
        <button class="btn sm primary" @click="ecbEncrypt">ECB {{ t('tools.encrypt') }}</button>
        <button class="btn sm" @click="ecbDecrypt">ECB {{ t('tools.decrypt') }}</button>
        <button v-if="cbcOut" class="btn sm" @click="copy(cbcOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="cbcOut" class="log-box" style="max-height: 120px">{{ cbcOut }}</pre>
    </div>

    <!-- RSA -->
    <div v-if="pick('rsa')" class="card">
      <h3>{{ t('tools.rsa') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.rsaHint') }}</div>
      <!-- 密钥生成 -->
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 8px">
        <span class="muted" style="font-size: 12px">{{ t('tools.rsaBits') }}</span>
        <select class="input" v-model.number="rsaBits" style="width: 110px">
          <option :value="2048">2048</option>
          <option :value="4096">4096</option>
        </select>
        <button class="btn sm primary" :disabled="rsaBusy" @click="rsaGen">{{ t('tools.rsaGen') }}</button>
      </div>
      <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.rsaPub') }}</div>
      <textarea class="input mono" rows="4" v-model="rsaPub" placeholder="-----BEGIN PUBLIC KEY-----" style="margin-bottom: 8px" />
      <div class="muted" style="font-size: 11px; margin-bottom: 4px">{{ t('tools.rsaPriv') }}</div>
      <textarea class="input mono" rows="4" v-model="rsaPriv" placeholder="-----BEGIN PRIVATE KEY-----" style="margin-bottom: 8px" />
      <!-- 输入：明文或密文/签名 -->
      <textarea class="input mono" rows="3" v-model="rsaIn" :placeholder="t('tools.input') + ' / ' + t('tools.cipherPlaceholder')" />
      <div class="btn-group" style="margin: 10px 0; flex-wrap: wrap">
        <button class="btn sm primary" @click="rsaEncrypt">{{ t('tools.encrypt') }}</button>
        <button class="btn sm" @click="rsaDecrypt">{{ t('tools.decrypt') }}</button>
        <button class="btn sm primary" @click="rsaSign">{{ t('tools.sign') }}</button>
        <button class="btn sm" @click="rsaVerifyNow">{{ t('tools.verify') }}</button>
        <button v-if="rsaOut" class="btn sm" @click="copy(rsaOut)">{{ t('common.copy') }}</button>
      </div>
      <div v-if="rsaVerifyState !== null" style="margin-bottom: 8px">
        <span class="tag" :class="rsaVerifyState ? 'ok' : 'err'">{{ rsaVerifyState ? t('tools.rsaVerifyOk') : t('tools.rsaVerifyFail') }}</span>
      </div>
      <pre v-if="rsaOut" class="log-box" style="max-height: 140px; word-break: break-all">{{ rsaOut }}</pre>
    </div>

    <!-- 密码生成 -->
    <div v-if="pick('password')" class="card">
      <h3>{{ t('tools.password') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 8px">
        <span class="muted" style="font-size: 12px">{{ t('tools.passwordLen') }}</span>
        <input class="input mono" type="number" v-model.number="pwLen" style="width: 80px" />
      </div>
      <div style="display: flex; gap: 12px; flex-wrap: wrap; font-size: 12px; margin-bottom: 10px">
        <label class="muted" style="display: flex; gap: 4px; align-items: center"><input type="checkbox" v-model="pwUpper" />{{ t('tools.optUpper') }}</label>
        <label class="muted" style="display: flex; gap: 4px; align-items: center"><input type="checkbox" v-model="pwLower" />{{ t('tools.optLower') }}</label>
        <label class="muted" style="display: flex; gap: 4px; align-items: center"><input type="checkbox" v-model="pwDigits" />{{ t('tools.optDigits') }}</label>
        <label class="muted" style="display: flex; gap: 4px; align-items: center"><input type="checkbox" v-model="pwSymbols" />{{ t('tools.optSymbols') }}</label>
        <label class="muted" style="display: flex; gap: 4px; align-items: center"><input type="checkbox" v-model="pwNoAmbiguous" />{{ t('tools.optNoAmbiguous') }}</label>
      </div>
      <div class="btn-group">
        <button class="btn sm primary" @click="doPassword">{{ t('tools.generate') }}</button>
        <button v-if="pwOut" class="btn sm" @click="copy(pwOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="pwOut" class="log-box" style="max-height: 80px; margin-top: 10px">{{ pwOut }}</pre>
    </div>

    <!-- 随机密钥 -->
    <div v-if="pick('randomKey')" class="card">
      <h3>{{ t('tools.randomKey') }}</h3>
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 10px">
        <span class="muted" style="font-size: 12px">{{ t('tools.bytes') }}</span>
        <input class="input mono" type="number" v-model.number="keyBytes" style="width: 90px" />
        <select class="input" v-model="keyEnc" style="flex: 1">
          <option value="hex">Hex</option>
          <option value="base64">Base64</option>
        </select>
      </div>
      <div class="btn-group">
        <button class="btn sm primary" @click="doRandomKey">{{ t('tools.generate') }}</button>
        <button v-if="keyOut" class="btn sm" @click="copy(keyOut)">{{ t('common.copy') }}</button>
      </div>
      <pre v-if="keyOut" class="log-box" style="max-height: 80px; margin-top: 10px">{{ keyOut }}</pre>
    </div>

    <!-- JWT 解码 -->
    <div v-if="pick('jwt')" class="card" style="grid-column: 1 / -1">
      <div style="display: flex; align-items: center; gap: 8px; margin-bottom: 4px">
        <h3 style="margin: 0">{{ t('tools.jwt') }}</h3>
        <span class="chip-missing" style="flex-shrink: 0">🔓 {{ t('tools.jwtNoVerify') }}</span>
      </div>
      <textarea
        class="input mono"
        rows="3"
        v-model="jwtIn"
        placeholder="eyJhbGciOi..."
        style="margin-bottom: 10px"
      />
      <div class="btn-group" style="margin-bottom: 10px">
        <button class="btn sm primary" :disabled="!jwtIn.trim()" @click="doJwt">{{ t('tools.jwtDecode') }}</button>
        <button v-if="jwtInfo" class="btn sm" @click="copy(jwtInfo.payload)">{{ t('common.copy') }}</button>
      </div>
      <div v-if="jwtErr" class="tag err">{{ jwtErr }}</div>
      <template v-if="jwtInfo">
        <div v-if="jwtInfo.expired" class="tag err" style="margin-bottom: 8px">{{ t('tools.jwtExpired') }}</div>
        <div v-for="(c, i) in jwtInfo.claimsTime" :key="i" class="muted" style="font-size: 11.5px; margin-bottom: 4px">
          <span class="mono">{{ c[0] }}</span> → {{ c[1] }}
          <span v-if="c[2]" style="color: var(--err)">（已过期）</span>
        </div>
        <div class="muted" style="font-size: 11px; margin: 8px 0 4px">Header</div>
        <pre class="log-box" style="max-height: 120px">{{ jwtInfo.header }}</pre>
        <div class="muted" style="font-size: 11px; margin: 8px 0 4px">Payload</div>
        <pre class="log-box" style="max-height: 200px">{{ jwtInfo.payload }}</pre>
      </template>
      <!-- M65：签发区 -->
      <div style="display: flex; align-items: center; gap: 8px; margin: 16px 0 8px">
        <h3 style="margin: 0; font-size: 13px">{{ t('tools.jwtSign') }}</h3>
        <span class="muted mono" style="font-size: 11px">HS256 · HS384 · HS512</span>
      </div>
      <textarea class="input mono" rows="3" v-model="jwtPayload" :placeholder="t('tools.jwtPayload')" style="margin-bottom: 8px" />
      <div style="display: flex; gap: 8px; align-items: center; margin-bottom: 8px; flex-wrap: wrap">
        <input class="input mono" v-model="jwtSecret" :placeholder="t('tools.jwtSecret')" style="flex: 1; min-width: 160px" />
        <select class="input" v-model="jwtAlg" style="width: 104px">
          <option value="HS256">HS256</option>
          <option value="HS384">HS384</option>
          <option value="HS512">HS512</option>
        </select>
        <span class="muted" style="font-size: 12px">{{ t('tools.jwtTtl') }}</span>
        <input class="input mono" type="number" v-model.number="jwtTtl" min="60" style="width: 90px" />
        <button class="btn sm primary" @click="doJwtSign">{{ t('tools.jwtSignBtn') }}</button>
        <button v-if="jwtToken" class="btn sm" @click="copy(jwtToken)">{{ t('common.copy') }}</button>
      </div>
      <div v-if="jwtSignErr" class="tag err" style="margin-bottom: 8px">{{ jwtSignErr }}</div>
      <pre v-if="jwtToken" class="log-box" style="max-height: 110px">{{ jwtToken }}</pre>
    </div>
  </div>

    <!-- Jasypt -->
    <div v-if="pick('jasypt')" class="card">
      <h3>{{ t('tools.jasypt') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.jasyptHint') }}</div>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
        <input class="input mono" v-model="jpPwd" :placeholder="t('tools.jasyptPwd')" style="flex: 1; min-width: 160px" />
        <input class="input mono" type="number" v-model.number="jpIter" min="1" style="width: 90px" :title="t('tools.jasyptIter')" />
      </div>
      <textarea class="input mono" rows="2" v-model="jpPlain" :placeholder="t('tools.jasyptPlainPh')" style="width: 100%; margin-bottom: 8px; font-size: 12px"></textarea>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
        <button class="btn sm primary" :disabled="jpRunning || !jpPwd || !jpPlain" @click="jasyptEncrypt">{{ t('tools.jasyptEncrypt') }}</button>
        <button class="btn sm" :disabled="jpRunning || !jpPwd || !jpOut" @click="jasyptDecrypt">{{ t('tools.jasyptDecrypt') }}</button>
        <button v-if="jpOut" class="btn sm" @click="copy(jpOut)">{{ t('common.copy') }}</button>
      </div>
      <div class="log-box mono" style="padding: 10px; word-break: break-all">{{ jpOut || '—' }}</div>
    </div>

    <!-- JSON 字段加解密 -->
    <div v-if="pick('jsonFields')" class="card">
      <h3>{{ t('tools.jsonFields') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.jfHint') }}</div>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
        <input class="input mono" v-model="jfPwd" :placeholder="t('tools.jasyptPwd')" style="flex: 1; min-width: 140px" />
        <input class="input mono" v-model="jfFields" :placeholder="t('tools.jfFieldsPh')" style="flex: 1; min-width: 180px" />
        <input class="input mono" type="number" v-model.number="jfIter" min="1" style="width: 90px" :title="t('tools.jasyptIter')" />
      </div>
      <textarea class="input mono" rows="5" v-model="jfJson" :placeholder="t('tools.jfJsonPh')" style="width: 100%; margin-bottom: 8px; font-size: 12px"></textarea>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
        <button class="btn sm primary" :disabled="jfRunning || !jfPwd || !jfJson" @click="jsonFieldRun('encrypt')">{{ t('tools.jasyptEncrypt') }}</button>
        <button class="btn sm" :disabled="jfRunning || !jfPwd || !jfJson" @click="jsonFieldRun('decrypt')">{{ t('tools.jasyptDecrypt') }}</button>
        <button v-if="jfOut" class="btn sm" @click="copy(jfOut)">{{ t('common.copy') }}</button>
      </div>
      <div v-if="jfInfo" class="muted" style="font-size: 11px; margin-bottom: 6px">{{ jfInfo }}</div>
      <div class="log-box mono" style="padding: 10px; white-space: pre-wrap; word-break: break-all; max-height: 280px; overflow: auto">{{ jfOut || '—' }}</div>
    </div>

    <!-- SM3 -->
    <div v-if="pick('sm3')" class="card">
      <h3>{{ t('tools.sm3') }}</h3>
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input class="input mono" v-model="sm3In" :placeholder="t('tools.sm3Ph')" style="flex: 1" @keyup.enter="sm3Hash" />
        <button class="btn sm primary" :disabled="!sm3In" @click="sm3Hash">{{ t('tools.generate') }}</button>
      </div>
      <div class="log-box mono" style="padding: 10px; word-break: break-all">{{ sm3Out || '—' }}</div>
      <div v-if="sm3Out" class="btn-group" style="margin-top: 8px">
        <button class="btn sm" @click="copy(sm3Out)">{{ t('common.copy') }}</button>
      </div>
    </div>

    <!-- SM4 -->
    <div v-if="pick('sm4') && symMode === 'sm4'" class="card">
      <h3>{{ t('tools.sm4') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.sm4Hint') }}</div>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
        <input class="input mono" v-model="sm4Key" style="flex: 1; min-width: 220px" :placeholder="t('tools.sm4Key')" />
        <input class="input mono" v-model="sm4Iv" style="flex: 1; min-width: 220px" :placeholder="t('tools.sm4Iv')" />
      </div>
      <textarea class="input mono" rows="2" v-model="sm4Text" :placeholder="t('tools.sm4PlainPh')" style="width: 100%; margin-bottom: 8px; font-size: 12px"></textarea>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
        <button class="btn sm primary" :disabled="!sm4Key || !sm4Iv || !sm4Text" @click="sm4Enc">{{ t('tools.sm4Encrypt') }}</button>
        <button class="btn sm" :disabled="!sm4Key || !sm4Iv || !sm4Out" @click="sm4Dec">{{ t('tools.sm4Decrypt') }}</button>
        <button v-if="sm4Out" class="btn sm" @click="copy(sm4Out)">{{ t('common.copy') }}</button>
      </div>
      <div class="log-box mono" style="padding: 10px; word-break: break-all">{{ sm4Out || '—' }}</div>
    </div>

    <!-- SM2 -->
    <div v-if="pick('sm2')" class="card">
      <h3>{{ t('tools.sm2') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.sm2Hint') }}</div>
      <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
        <button class="btn sm primary" @click="sm2Gen">{{ t('tools.sm2Gen') }}</button>
        <span v-if="sm2Public" class="tag ok" style="font-size: 10px">{{ t('tools.sm2KeyReady') }}</span>
      </div>
      <template v-if="sm2Secret">
        <div class="kv" style="display: flex; gap: 10px; padding: 3px 0; font-size: 11.5px">
          <span class="muted" style="width: 48px; flex: none">{{ t('tools.sm2Priv') }}</span>
          <span class="mono" style="word-break: break-all; user-select: text">{{ sm2Secret }}</span>
        </div>
        <div class="kv" style="display: flex; gap: 10px; padding: 3px 0; font-size: 11.5px">
          <span class="muted" style="width: 48px; flex: none">{{ t('tools.sm2Pub') }}</span>
          <span class="mono" style="word-break: break-all; user-select: text">{{ sm2Public }}</span>
        </div>
        <textarea class="input mono" rows="2" v-model="sm2Msg" :placeholder="t('tools.sm2MsgPh')" style="width: 100%; margin: 8px 0; font-size: 12px"></textarea>
        <div style="display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 8px">
          <button class="btn sm primary" :disabled="!sm2Msg" @click="sm2Sign">{{ t('tools.sm2Sign') }}</button>
          <button class="btn sm" :disabled="!sm2Sig || !sm2Msg" @click="sm2Verify">{{ t('tools.sm2Verify') }}</button>
          <button v-if="sm2Sig" class="btn sm" @click="copy(sm2Sig)">{{ t('common.copy') }}</button>
        </div>
        <div v-if="sm2Sig" class="log-box mono" style="padding: 10px; word-break: break-all; margin-bottom: 8px">{{ sm2Sig }}</div>
        <div v-if="sm2VerifyResult !== null">
          <span class="tag" :class="sm2VerifyResult ? 'ok' : 'err'" style="font-size: 11px">
            {{ sm2VerifyResult ? '✓ ' + t('tools.sm2Valid') : '✕ ' + t('tools.sm2Invalid') }}
          </span>
        </div>
      </template>
    </div>
</template>