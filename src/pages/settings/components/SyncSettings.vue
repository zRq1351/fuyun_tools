<template>
  <div class="sync-page">
    <div class="bar">
      <div class="bar-state">
        <span
          class="dot"
          :class="{ on: form.phoneEnabled }"
        />
        {{ form.phoneEnabled ? t('settings.sync.stateOn') : t('settings.sync.stateOff') }}
      </div>
      <el-switch
        :model-value="form.phoneEnabled"
        :loading="!!pendingToggles.phoneEnabled || switching"
        @update:model-value="onPhoneMasterToggle"
      />
    </div>


    <template v-if="form.phoneEnabled">
      <section class="panel">
        <header class="panel-head">
          <span class="panel-title">{{ t('settings.sync.devicePanel') }}</span>
          <el-button
            size="small"
            circle
            :title="t('settings.sync.pairHelp')"
            @click="syncHelpOpen = true"
          >
            ?
          </el-button>
        </header>

        <div
          v-if="status.paired"
          class="dev"
        >
          <div class="dev-line">
            <span
              class="dot"
              :class="{ on: status.deviceOnline }"
            />
            <strong>{{ status.deviceName || t('settings.sync.pairedPhone') }}</strong>
            <span class="muted">{{ status.deviceIp || t('settings.sync.addressUnknown') }}</span>
          </div>
          <div class="dev-actions">
            <el-button
              size="small"
              @click="showPairBox = true"
            >
              {{ t('settings.sync.reauthorize') }}
            </el-button>
            <el-button
              size="small"
              @click="onUnpair"
            >
              {{ t('settings.sync.unbind') }}
            </el-button>
          </div>
        </div>

        <div
          v-else
          class="dev-empty"
        >
          <el-button
            type="primary"
            @click="showPairBox = true"
          >
            {{ t('settings.sync.scanAuthorize') }}
          </el-button>
        </div>

        <div
          v-if="status.running && (!status.paired || showPairBox)"
          class="qr"
        >
          <img
            v-if="pairQr"
            :src="pairQr"
            :alt="t('settings.sync.qrAlt')"
          >
          <div class="qr-side">
            <div class="qr-code">
              {{ status.pairingCode || '------' }}
            </div>
            <div class="qr-meta">
              <span v-if="status.pairingCode && status.pairingExpiresInSecs > 0">
                {{ $t('settings.sync.expiresIn', {secs: status.pairingExpiresInSecs}) }}
              </span>
              <span v-else>{{ $t('settings.sync.codeExpired') }}</span>
              <el-button
                link
                size="small"
                @click="onRegenerate"
              >
                {{ t('settings.sync.regenerateAnother') }}
              </el-button>
            </div>
          </div>
        </div>
      </section>

      <section class="panel">
        <header class="panel-head">
          <span class="panel-title">{{ t('settings.sync.mirrorPanel') }}</span>
          <div class="head-right">
            <span
              v-if="mirrorSession.running"
              class="pill ok"
            >{{ t('settings.sync.mirrorOn') }}</span>
            <el-button
              size="small"
              circle
              :title="t('settings.sync.mirrorHelp')"
              @click="mirrorHelpOpen = true"
            >
              ?
            </el-button>
          </div>
        </header>

        <div
          v-if="mirrorLocked"
          class="warn"
        >
          {{ t('settings.sync.mirrorDisabledOnPhone') }}
        </div>

        <div class="big-actions">
          <el-button
            type="primary"
            :disabled="mirrorLocked"
            :loading="mirrorStarting"
            @click="onStartMirror"
          >
            {{ t('settings.sync.connectUsb') }}
          </el-button>
          <el-button
            :disabled="mirrorLocked"
            :loading="wirelessStarting"
            @click="onEnableWireless"
          >
            {{ t('settings.sync.usbToWireless') }}
          </el-button>
          <el-button
            :disabled="mirrorLocked"
            :loading="wirelessConnecting"
            @click="onConnectWireless"
          >
            {{ t('settings.sync.wirelessPair') }}
          </el-button>
        </div>

        <div class="quality">
          <span
            class="q-label"
            :title="qualityHint"
          >{{ t('settings.sync.quality') }}</span>
          <el-radio-group
            v-model="qualityMode"
            size="small"
            @change="onQualityChange"
          >
            <el-radio-button value="smooth">
              {{ t('settings.sync.qualitySmooth') }}
            </el-radio-button>
            <el-radio-button value="balanced">
              {{ t('settings.sync.qualityBalanced') }}
            </el-radio-button>
            <el-radio-button value="hd">
              {{ t('settings.sync.qualityHd') }}
            </el-radio-button>
            <el-radio-button value="native">
              {{ t('settings.sync.qualityNative') }}
            </el-radio-button>
          </el-radio-group>
        </div>

        <div
          v-if="mirrorSession.running"
          class="session"
        >
          <span class="muted">{{ t('settings.sync.deviceMirroring', {name: mirrorSession.deviceName || t('settings.sync.devicePanel')}) }}</span>
          <el-button
            size="small"
            type="danger"
            plain
            :loading="mirrorStopping"
            @click="onStopMirror"
          >
            {{ t('settings.sync.stop') }}
          </el-button>
        </div>

        <div
          v-if="deviceHistory.length"
          class="history"
        >
          <div class="history-head">
            <span class="history-label">{{ t('settings.sync.recentTitle') }}</span>
            <span class="history-count">{{ t('settings.sync.recentCount', {n: deviceHistory.length}) }}</span>
          </div>
          <div class="hist-list">
            <button
              v-for="d in deviceHistory"
              :key="d.serial"
              class="hist-item"
              :class="{ online: d.online, busy: reconnecting === d.serial }"
              :title="t('settings.sync.deviceTip', {serial: d.serial, state: d.online ? t('settings.sync.online') : t('settings.sync.offline')})"
              @click="onReconnectDevice(d)"
            >
              <span
                class="dot"
                :class="{ on: d.online }"
              />
              <span class="hist-name">{{ d.name }}</span>
              <span
                class="hist-tag"
                :class="connLabel(d) === 'WiFi' ? 'wifi' : 'usb'"
              >{{ connLabel(d) }}</span>
              <span class="hist-time">{{ lastUsedLabel(d.lastUsedMs) }}</span>
              <span
                v-if="reconnecting === d.serial"
                class="hist-spin"
              />
            </button>
          </div>
        </div>
      </section>

      <div class="service">
        <span class="muted">
          <span
            class="dot"
            :class="{ on: status.running }"
          />
          {{ t('settings.sync.service') }} {{ status.running ? t('settings.sync.statusRunning') : t('settings.sync.statusStopped') }} · {{ status.port }}
        </span>
        <el-button
          v-if="address"
          link
          size="small"
          @click="copyAddress"
        >
          {{ t('settings.sync.copyAddress') }}
        </el-button>
      </div>
    </template>

    <el-dialog
      v-model="syncHelpOpen"
      :title="t('settings.sync.pairDialogTitle')"
      width="480px"
      append-to-body
    >
      <ol class="help-list">
        <li>{{ t('settings.sync.pairStep1') }}</li>
        <li>{{ t('settings.sync.pairStep2') }}</li>
        <li>{{ t('settings.sync.pairStep3') }}</li>
      </ol>
    </el-dialog>

    <el-dialog
      v-model="mirrorHelpOpen"
      :title="t('settings.sync.mirrorDialogTitle')"
      width="480px"
      append-to-body
    >
      <ol class="help-list">
        <li>{{ t('settings.sync.mirrorStep1') }}</li>
        <li>{{ t('settings.sync.mirrorStep2') }}</li>
        <li>{{ t('settings.sync.mirrorStep3') }}</li>
      </ol>
      <p class="help-note">
        {{ t('settings.sync.mirrorNote') }}
      </p>
    </el-dialog>
  </div>
</template>


<script setup>
import {computed, onMounted, onUnmounted, reactive, ref, watch} from 'vue'
import QRCode from 'qrcode'
import {useI18n} from 'vue-i18n'
import {ElMessage, ElMessageBox} from 'element-plus'
import {SyncService, MirrorService} from '../../../services/ipc'
import {parseErrorMessage} from '../../../utils/errorHandler'

const {t} = useI18n()

const props = defineProps({
  form: {type: Object, required: true},
  onFeatureToggle: {type: Function, default: null},
})
// 总开关的启用/停用中间态（与其它功能设置页一致的交互反馈）
const pendingToggles = ref({})

/** 手机连接总开关：开启时顺带启动连接服务，关闭时后端会一并停服务 */
const onPhoneMasterToggle = async (value) => {
  await toggleFeature('phoneEnabled', value)
  if (value) {
    if (!status.running) await onToggle(true)
  } else {
    Object.assign(status, {...DEFAULT_STATUS})
    enabled.value = false
  }
}

const toggleFeature = async (fieldName, value) => {
  if (pendingToggles.value[fieldName]) return
  if (!props.onFeatureToggle) {
    props.form[fieldName] = value
    return
  }
  pendingToggles.value = {...pendingToggles.value, [fieldName]: value ? 'enabling' : 'disabling'}
  await props.onFeatureToggle(fieldName, value)
  pendingToggles.value = {...pendingToggles.value, [fieldName]: undefined}
  // 关闭后同步服务已被后端停止，刷新页面状态显示
  if (fieldName === 'phoneEnabled') {
    await refreshStatus()
    refreshLinkStatus()
  }
}

const mirrorStarting = ref(false)
const wirelessStarting = ref(false)
const wirelessConnecting = ref(false)
const deviceHistory = ref([])
const reconnecting = ref('')
const qualityMode = ref('balanced')
// 统一连接状态：ADB 设备（投屏通道）
const adbStatus = ref({connected: false, serial: ''})
const linkRefreshing = ref(false)
// 使用帮助弹窗 / 配对二维码折叠
const syncHelpOpen = ref(false)
const mirrorHelpOpen = ref(false)
const showPairBox = ref(false)
// 当前投屏会话（用于「停止投屏/注销」）
const mirrorSession = ref({running: false, deviceName: ''})
// 已配对但手机未打开「投屏」开关 → 电脑端硬拦截（与服务是否运行无关；纯 adb 未配对场景不受限）
const mirrorLocked = computed(() => status.paired && !status.mirrorAuthorized)
const mirrorStopping = ref(false)
let mirrorTimer = null

async function refreshMirrorSession() {
    try {
        const r = await MirrorService.getStatus()
        mirrorSession.value = {running: !!r.running, deviceName: r.deviceName || ''}
    } catch {
        mirrorSession.value = {running: false, deviceName: ''}
    }
}

async function onStopMirror() {
    mirrorStopping.value = true
    try {
        await MirrorService.stop()
        ElMessage.success(t('settings.sync.mirrorStoppedToast'))
    } catch (e) {
        ElMessage.error({message: parseErrorMessage(e) || String(e), duration: 5000})
    } finally {
        mirrorStopping.value = false
        refreshMirrorSession()
        refreshLinkStatus()
    }
}

async function refreshLinkStatus() {
  linkRefreshing.value = true
  try {
    const r = await MirrorService.adbStatus()
    adbStatus.value = {connected: !!r.connected, serial: r.serial || ''}
  } catch {
    adbStatus.value = {connected: false, serial: ''}
  } finally {
    linkRefreshing.value = false
  }
}

const QUALITY_HINT_KEYS = {
  smooth: 'settings.sync.qualityHintSmooth',
  balanced: 'settings.sync.qualityHintBalanced',
  hd: 'settings.sync.qualityHintHd',
  native: 'settings.sync.qualityHintNative',
}
const qualityHint = computed(() => {
  const key = QUALITY_HINT_KEYS[qualityMode.value]
  return key ? t(key) : ''
})

// 保存画质模式（后端持久化，下次开启投屏生效）
async function onQualityChange(mode) {
  try {
    await MirrorService.setQuality(mode)
    ElMessage.success(t('settings.sync.qualitySavedToast'))
  } catch (e) {
    ElMessage.error({message: parseErrorMessage(e) || String(e), duration: 5000})
  }
}

async function loadQuality() {
  try {
    const r = await MirrorService.getQuality()
    if (r && r.mode) qualityMode.value = r.mode
  } catch { /* 读取失败保持默认 */ }
}

// 拉取历史设备（含在线标记）
async function refreshDeviceHistory() {
  try {
    const r = await MirrorService.deviceHistory()
    deviceHistory.value = r.devices || []
  } catch { /* 忽略：历史不可用不影响主流程 */ }
}

// 连接方式徽标：WiFi / USB（兼容旧记录的 wireless 字段）
function connLabel(d) {
  return (d.connType === 'wireless' || d.wireless) ? 'WiFi' : 'USB'
}

// 最近使用时间（相对时间，如「5 分钟前」）
function lastUsedLabel(ms) {
  if (!ms) return ''
  const min = Math.floor((Date.now() - ms) / 60000)
  if (min < 1) return t('settings.sync.justNow')
  if (min < 60) return t('settings.sync.minutesAgo', {n: min})
  const h = Math.floor(min / 60)
  if (h < 24) return t('settings.sync.hoursAgo', {n: h})
  return t('settings.sync.daysAgo', {n: Math.floor(h / 24)})
}

// 历史设备一键重连：无线先 adb connect（幂等），再开启投屏
async function onReconnectDevice(d) {
  reconnecting.value = d.serial
  try {
    await MirrorService.reconnectDevice(d.serial)
    await startMirrorWithSerial(d.serial)
    refreshDeviceHistory()
    refreshMirrorSession()
  } catch (e) {
    ElMessage.error({message: parseErrorMessage(e) || String(e), duration: 6000})
  } finally {
    reconnecting.value = ''
  }
}

async function startMirrorWithSerial(serial) {
  mirrorStarting.value = true
  try {
    await MirrorService.start(serial || undefined)
    ElMessage.success(t('settings.sync.mirrorStartedToast'))
    refreshDeviceHistory()
    refreshMirrorSession()
  } catch (e) {
    ElMessage.error({message: String(e), duration: 5000})
  } finally {
    mirrorStarting.value = false
  }
}

async function onStartMirror() {
  await startMirrorWithSerial(null)
}

// USB 一键切换无线：tcpip 5555 + 读手机 WiFi IP + connect，随后直接开投屏
async function onEnableWireless() {
  wirelessStarting.value = true
  try {
    const r = await MirrorService.enableWireless()
    ElMessage.success(t('settings.sync.wirelessConnectedToast', {serial: r.serial}))
    await startMirrorWithSerial(r.serial)
  } catch (e) {
    ElMessage.error({message: parseErrorMessage(e) || String(e), duration: 6000})
  } finally {
    wirelessStarting.value = false
  }
}

// 手动 IP 连接：先尝试直连 5555，失败引导走无线调试配对（Android 11+）
async function onConnectWireless() {
  const knownIp = status.deviceIp || ''
  let ip
  try {
    const r = await ElMessageBox.prompt(
      knownIp
        ? t('settings.sync.ipKnownHint', {ip: knownIp})
        : t('settings.sync.ipHint'),
      t('settings.sync.ipDialogTitle'),
      {inputValue: knownIp, inputPattern: /^\d{1,3}(\.\d{1,3}){3}$/, inputErrorMessage: t('settings.sync.ipInvalid')},
    )
    ip = r.value.trim()
  } catch { return }

  wirelessConnecting.value = true
  try {
    let r
    try {
      r = await MirrorService.connectWireless({ip})
    } catch {
      // 直连失败 → 引导配对流程（无线调试端口随机，需配对后按显示端口连接）
      ElMessage.info({message: t('settings.sync.directFailedHint'), duration: 8000})
      const pr = await ElMessageBox.prompt(
        t('settings.sync.pairAddrPrompt'),
        t('settings.sync.wirelessPair'),
        {inputPattern: /^\d{1,3}(\.\d{1,3}){3}:\d+$/, inputErrorMessage: t('settings.sync.ipPortInvalid')},
      )
      const pc = await ElMessageBox.prompt(t('settings.sync.pairCodePrompt'), t('settings.sync.wirelessPair'), {inputPattern: /^\d{6}$/, inputErrorMessage: t('settings.sync.pairCodeInvalid')})
      const cr = await ElMessageBox.prompt(
        t('settings.sync.wirelessAddrPrompt'),
        t('settings.sync.connectWirelessTitle'),
        {inputPattern: /^\d{1,3}(\.\d{1,3}){3}:\d+$/, inputErrorMessage: t('settings.sync.ipPortInvalid')},
      )
      const [pairIp, pairPort] = pr.value.trim().split(':')
      const [cIp, cPort] = cr.value.trim().split(':')
      if (cIp !== ip) {
        ElMessage.warning(t('settings.sync.ipDiffWarning'))
      }
      r = await MirrorService.connectWireless({
        ip: cIp,
        connectPort: Number(cPort),
        pairAddress: `${pairIp}:${pairPort}`,
        pairCode: pc.value.trim(),
      })
    }
    ElMessage.success(t('settings.sync.wirelessConnectedShort', {serial: r.serial}))
    await startMirrorWithSerial(r.serial)
  } catch (e) {
    ElMessage.error({message: parseErrorMessage(e) || String(e), duration: 6000})
  } finally {
    wirelessConnecting.value = false
  }
}

const DEFAULT_STATUS = {
    running: false,
    port: 45817,
    localIp: null,
    pcName: '',
    paired: false,
    pairingCode: null,
    pairingExpiresInSecs: 0,
    protocolVersion: '1',
    lastError: null,
    deviceIp: null,
}

const status = reactive({...DEFAULT_STATUS})
const enabled = ref(false)
const switching = ref(false)
let pollTimer = null

/** 手动连接地址（IP 由后端探测） */
const address = computed(() => {
    if (!status.running || !status.localIp) return ''
    return `http://${status.localIp}:${status.port}`
})

/**
 * 配对二维码：手机端「浮云」扫码后自动填入地址与配对码。
 * 内容格式 fuyun://pair?host=<ip:port>&code=<6位>，手机端用正则解析，兼容纯文本。
 */
const pairQr = ref('')

watch(
    [address, () => status.pairingCode],
    async () => {
        const hostPort = address.value.replace(/^https?:\/\//, '')
        if (!hostPort || !status.pairingCode) {
            pairQr.value = ''
            return
        }
        try {
            pairQr.value = await QRCode.toDataURL(
                `fuyun://pair?host=${hostPort}&code=${status.pairingCode}`,
                {margin: 1, width: 360, errorCorrectionLevel: 'M'},
            )
        } catch {
            pairQr.value = ''
        }
    },
    {immediate: true},
)

async function refreshStatus() {
    try {
        const snapshot = await SyncService.getStatus()
        Object.assign(status, snapshot)
        enabled.value = snapshot.running
    } catch {
        // 轮询失败不打扰用户（如服务刚停止的瞬间）
    }
}

async function onToggle(val) {
    switching.value = true
    try {
        if (val) {
            const snapshot = await SyncService.start()
            Object.assign(status, snapshot)
            enabled.value = snapshot.running
        } else {
            await SyncService.stop()
            Object.assign(status, {...DEFAULT_STATUS})
        }
        localStorage.setItem('fuyun-sync-enabled', val ? '1' : '0')
    } catch (e) {
        enabled.value = !val
        const key = val ? 'startFailed' : 'stopFailed'
        ElMessage.error(t(`settings.sync.${key}`, {error: parseErrorMessage(e)}))
    } finally {
        switching.value = false
    }
}

async function onRegenerate() {
    try {
        const code = await SyncService.regeneratePairingCode()
        status.pairingCode = code
        status.pairingExpiresInSecs = 300
    } catch (e) {
        ElMessage.error(t('settings.sync.regenerateFailed', {error: parseErrorMessage(e)}))
    }
}

async function copyAddress() {
    if (!address.value) return
    try {
        await navigator.clipboard.writeText(address.value)
        ElMessage.success(t('settings.sync.addressCopied'))
    } catch (e) {
        ElMessage.error(parseErrorMessage(e))
    }
}

async function onUnpair() {
    try {
        await ElMessageBox.confirm(
            t('settings.sync.unpairConfirm'),
            t('settings.sync.confirmTitle'),
            {type: 'warning', confirmButtonText: t('settings.sync.unpair')}
        )
        await SyncService.unpairDevice()
        status.paired = false
        await refreshStatus()
    } catch (e) {
        // 用户取消不报错
        if (e !== 'cancel' && e !== 'close') {
            ElMessage.error(t('settings.sync.unpairFailed', {error: parseErrorMessage(e)}))
        }
    }
}

onMounted(async () => {
    await refreshStatus()
    refreshDeviceHistory()
    refreshLinkStatus()
    loadQuality()
    refreshMirrorSession()
    // 记住用户选择：开启过同步则随设置页自动恢复
    if (localStorage.getItem('fuyun-sync-enabled') === '1' && !status.running) {
        await onToggle(true)
    }
    // 轮询刷新配对码倒计时
    pollTimer = setInterval(refreshStatus, 2000)
    // 投屏会话状态轮询（设置页被系统回收窗口时也能及时反映）
    mirrorTimer = setInterval(refreshMirrorSession, 5000)
})

onUnmounted(() => {
    if (pollTimer) {
        clearInterval(pollTimer)
        pollTimer = null
    }
    if (mirrorTimer) {
        clearInterval(mirrorTimer)
        mirrorTimer = null
    }
})
</script>

<style scoped>
.sync-page {
  display: flex;
  flex-direction: column;
  gap: 20px;
}

/* 顶部：标题 + 开关 */
.bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding-bottom: 12px;
  border-bottom: 1px solid var(--fy-border-light);
}

.bar-state {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 12.5px;
  color: var(--fy-text-muted);
}

/* 面板 */
.panel {
  padding: 14px 16px 16px;
  border: 1px solid var(--fy-border-light);
  border-radius: 10px;
}

.panel-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 24px;
  margin-bottom: 10px;
}

.panel-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--fy-text-primary);
}

.head-right {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

/* 设备 */
.dev {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  flex-wrap: wrap;
}

.dev-line {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
  font-size: 13px;
  color: var(--fy-text-primary);
}

.dev-line strong {
  font-weight: 600;
}

.dev-actions {
  display: inline-flex;
  gap: 8px;
}

.dev-empty {
  padding: 6px 0 2px;
}

/* 二维码 */
.qr {
  display: flex;
  align-items: center;
  gap: 16px;
  margin-top: 14px;
  padding-top: 14px;
  border-top: 1px solid var(--fy-border-light);
}

.qr img {
  width: 116px;
  height: 116px;
  flex: none;
  border-radius: 6px;
  background: #fff;
}

.qr-side {
  min-width: 0;
}

.qr-code {
  font-family: ui-monospace, Consolas, monospace;
  font-size: 22px;
  letter-spacing: 6px;
  color: var(--fy-text-primary);
}

.qr-meta {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 6px;
  font-size: 12px;
  color: var(--fy-text-muted);
}

/* 投屏动作 */
.big-actions {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}

.big-actions .el-button {
  min-width: 108px;
  margin-left: 0;
}

.quality {
  display: flex;
  align-items: center;
  gap: 12px;
  margin-top: 14px;
}

.q-label {
  font-size: 12.5px;
  color: var(--fy-text-muted);
  cursor: help;
}

.session,
/* 最近连接：设备数据行（在线态 / 名称 / 连接方式 / 最近使用） */
.history {
  display: flex;
  flex-direction: column;
  gap: 9px;
  margin-top: 14px;
  padding-top: 12px;
  border-top: 1px solid var(--fy-border-light);
  font-size: 12.5px;
}

.history-head {
  display: flex;
  align-items: baseline;
  gap: 8px;
}

.history-label {
  color: var(--fy-text-muted);
  font-size: 12px;
}

.history-count {
  color: var(--fy-text-muted);
  font-size: 11px;
  opacity: 0.7;
}

.hist-list {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.hist-item {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  max-width: 100%;
  padding: 5px 10px;
  border: 1px solid var(--fy-border-light);
  border-radius: 8px;
  background: var(--fy-bg-hover);
  color: var(--fy-text-secondary);
  font-size: 12px;
  cursor: pointer;
  transition: border-color var(--fy-duration-fast) var(--fy-ease-out),
    background var(--fy-duration-fast) var(--fy-ease-out),
    transform var(--fy-duration-fast) var(--fy-ease-out);
}

.hist-item:hover {
  color: var(--fy-text-primary);
  border-color: var(--fy-border-hover);
  transform: translateY(-1px);
}

.hist-item.online {
  border-color: var(--fy-border-active);
}

.hist-item.busy {
  cursor: progress;
  opacity: 0.85;
}

.hist-name {
  overflow: hidden;
  color: var(--fy-text-primary);
  font-weight: var(--fy-weight-medium);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.hist-tag {
  padding: 1px 6px;
  border-radius: 999px;
  font-size: 10.5px;
  line-height: 1.5;
}

.hist-tag.usb {
  background: var(--fy-accent-bg);
  color: var(--fy-text-accent);
}

.hist-tag.wifi {
  background: var(--fy-success-bg);
  color: var(--fy-success);
}

.hist-time {
  color: var(--fy-text-muted);
  font-size: 11px;
  white-space: nowrap;
}

.hist-spin {
  width: 10px;
  height: 10px;
  border: 1.5px solid var(--fy-border-hover);
  border-top-color: var(--fy-accent);
  border-radius: 50%;
  animation: hist-spin 0.7s linear infinite;
}

@keyframes hist-spin {
  to {
    transform: rotate(360deg);
  }
}

/* 服务行 */
.service {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  font-size: 12px;
}

/* 通用 */
.muted {
  color: var(--fy-text-muted);
  font-size: 12px;
}

.dot {
  width: 6px;
  height: 6px;
  flex: none;
  border-radius: 50%;
  background: #5a5a63;
}

.dot.on {
  background: #3fbf72;
}

.pill {
  padding: 1px 8px;
  border-radius: 4px;
  font-size: 11.5px;
  color: var(--fy-text-muted);
  border: 1px solid var(--fy-border-light);
}

.pill.ok {
  color: #3fbf72;
  border-color: rgba(63, 191, 114, 0.35);
}

.warn {
  margin-bottom: 10px;
  font-size: 12.5px;
  color: #d9863a;
}

.help-list {
  margin: 0;
  padding-left: 18px;
  font-size: 13px;
  line-height: 2;
  color: var(--fy-text-secondary);
}

.help-note {
  margin: 8px 0 0;
  font-size: 12px;
  color: var(--fy-text-muted);
}
</style>
