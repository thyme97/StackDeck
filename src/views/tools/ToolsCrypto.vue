<script setup lang="ts">
// 摘要与加密：哈希 / HMAC / AES-256-GCM / 密码生成 / 随机密钥
import { ref } from 'vue'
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
    cbcOut.value = await invoke<string>('aes_cbc_encrypt', {
      text: cbcIn.value,
      keyHex: cbcKey.value,
      ivHex: cbcIv.value
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function cbcDecrypt() {
  try {
    cbcOut.value = await invoke<string>('aes_cbc_decrypt', {
      cipherB64: cbcIn.value,
      keyHex: cbcKey.value,
      ivHex: cbcIv.value
    })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function ecbEncrypt() {
  try {
    cbcOut.value = await invoke<string>('aes_ecb_encrypt', { text: cbcIn.value, keyHex: cbcKey.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function ecbDecrypt() {
  try {
    cbcOut.value = await invoke<string>('aes_ecb_decrypt', { cipherB64: cbcIn.value, keyHex: cbcKey.value })
  } catch (e) {
    toasts.error(errText(e))
  }
}
async function fillKey(bytes: number, target: 'key' | 'iv') {
  try {
    const hex = await invoke<string>('random_key_hex', { bytes })
    if (target === 'key') cbcKey.value = hex
    else cbcIv.value = hex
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

// 二级导航：sub 为空或与 key 匹配时显示（Tools.vue 传入）
const props = defineProps<{ sub?: string }>()
const pick = (k: string) => !props.sub || props.sub === k
</script>

<template>
  <div class="grid-2" style="align-items: start">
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
    <div v-if="pick('aes')" class="card">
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
    <div v-if="pick('aesModes')" class="card">
      <h3>{{ t('tools.aesModes') }}</h3>
      <div class="muted" style="font-size: 11.5px; margin-bottom: 8px">{{ t('tools.aesModesHint') }}</div>
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input class="input mono" v-model="cbcKey" :placeholder="t('tools.aesKeyHex')" style="flex: 1" />
        <button class="btn sm" :title="t('tools.randKey')" @click="fillKey(32, 'key')">🎲</button>
      </div>
      <div style="display: flex; gap: 8px; margin-bottom: 8px">
        <input class="input mono" v-model="cbcIv" :placeholder="t('tools.aesIvHex')" style="flex: 1" />
        <button class="btn sm" :title="t('tools.randIv')" @click="fillKey(16, 'iv')">🎲</button>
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
    </div>
  </div>
</template>
