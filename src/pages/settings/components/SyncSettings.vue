<template>
  <div class="sync-page">
    <div class="master">
      <div class="master-copy">
        <div class="master-title">手机连接</div>
        <div class="master-desc">{{ $t('settings.sync.moduleHint') }}</div>
      </div>
      <el-switch
        :model-value="form.phoneEnabled"
        :loading="!!pendingToggles.phoneEnabled || switching"
        @update:model-value="onPhoneMasterToggle"
      />
    </div>

    <div
      v-if="!form.phoneEnabled"
      class="master-off"
    >
      {{ $t('settings.sync.moduleDisabledHint') }}
    </div>

    <template v-else>
      <div class="glance">
        <div class="glance-item">
          <span class="g-label">手机</span>
          <span class="g-value">
            <span
              class="dot"
              :class="{ on: status.deviceOnline }"
            />
            {{ status.paired ? (status.deviceName || '已配对') : '未配对' }}
          </span>
        </div>
        <div class="glance-item">
          <span class="g-label">adb</span>
          <span
            class="g-value"
            :class="{ muted: !adbStatus.connected }"
          >{{ adbStatus.connected ? adbStatus.serial : '未连接' }}</span>
        </div>
        <button
          class="link-btn"
          :disabled="linkRefreshing"
          @click="refreshLinkStatus"
        >
          刷新
        </button>
      </div>

      <section class="card">
        <header class="card-head">
          <h3>设备</h3>
          <div class="card-actions">
            <button
              class="link-btn"
              @click="showPairBox = true"
            >
              授权新手机
            </button>
            <button
              class="link-btn"
              @click="syncHelpOpen = true"
            >
              使用帮助
            </button>
          </div>
        </header>

        <div
          v-if="status.paired"
          class="device"
        >
          <span class="device-avatar">
            <svg viewBox="0 0 24 24"><rect
              x="7"
              y="2.5"
              width="10"
              height="19"
              rx="2.5"
            /><path d="M10.5 19h3" /></svg>
          </span>
          <div class="device-main">
            <div class="device-name">
              {{ status.deviceName || '已配对的手机' }}
              <span
                class="dot"
                :class="{ on: status.deviceOnline }"
              />
            </div>
            <div class="device-sub">
              {{ status.deviceIp || '地址未知' }}
              <template v-if="status.lastSeenMs">
                · 最近 {{ lastSeenLabel(status.lastSeenMs) }}
              </template>
            </div>
          </div>
          <div class="device-side">
            <span
              class="pill"
              :class="{ ok: status.mirrorAuthorized }"
            >{{ status.mirrorAuthorized ? '投屏已授权' : '投屏未授权' }}</span>
            <button
              class="link-btn danger"
              @click="onUnpair"
            >
              吊销
            </button>
          </div>
        </div>
        <div
          v-else
          class="card-empty"
        >
          还没有手机获得授权，点右上角「授权新手机」扫码即可
        </div>

        <div
          v-if="status.running && (!status.paired || showPairBox)"
          class="pair"
        >
          <img
            v-if="pairQr"
            class="pair-qr"
            :src="pairQr"
            alt="授权二维码"
          >
          <div class="pair-info">
            <div class="pair-code">{{ status.pairingCode || '------' }}</div>
            <div class="pair-hint">
              <span v-if="status.pairingCode && status.pairingExpiresInSecs > 0">
                {{ $t('settings.sync.expiresIn', {secs: status.pairingExpiresInSecs}) }}
              </span>
              <span v-else>{{ $t('settings.sync.codeExpired') }}</span>
              <button
                class="link-btn"
                @click="onRegenerate"
              >
                换一个
              </button>
            </div>
            <div
              v-if="address"
              class="pair-addr"
            >
              <code>{{ address }}</code>
              <button
                class="link-btn"
                @click="copyAddress"
              >
                复制
              </button>
            </div>
          </div>
        </div>

        <p class="card-note">
          扫码一次完成授权；投屏需在手机 App 内打开「投屏」开关，文本剪贴板互通在投屏窗口工具栏开启。
        </p>
      </section>

      <section class="card">
        <header class="card-head">
          <h3>投屏</h3>
          <div class="card-actions">
            <span
              class="pill"
              :class="{ ok: mirrorSession.running }"
            >{{ mirrorSession.running ? '投屏中' : '未投屏' }}</span>
            <button
              class="link-btn"
              @click="mirrorHelpOpen = true"
            >
              使用帮助
            </button>
          </div>
        </header>

        <div
          v-if="mirrorLocked"
          class="card-warn"
        >
          投屏已被手机端关闭 — 请在手机 App「设备能力」中打开「投屏」开关
        </div>

        <div class="rows">
          <div class="row">
            <div class="row-main">
              <div class="row-title">
                USB 投屏
              </div>
              <div class="row-desc">
                数据线连接，延迟最低
              </div>
            </div>
            <div class="row-actions">
              <el-button
                size="small"
                type="primary"
                :disabled="mirrorLocked"
                :loading="mirrorStarting"
                @click="onStartMirror"
              >
                连接
              </el-button>
            </div>
          </div>

          <div class="row">
            <div class="row-main">
              <div class="row-title">
                WiFi 投屏
              </div>
              <div class="row-desc">
                同一局域网，需手机开启无线调试
              </div>
            </div>
            <div class="row-actions">
              <el-button
                size="small"
                :disabled="mirrorLocked"
                :loading="wirelessStarting"
                @click="onEnableWireless"
              >
                一键切换
              </el-button>
              <el-button
                size="small"
                :disabled="mirrorLocked"
                :loading="wirelessConnecting"
                @click="onConnectWireless"
              >
                输入 IP
              </el-button>
            </div>
          </div>

          <div class="row">
            <div class="row-main">
              <div class="row-title">
                画质
              </div>
              <div class="row-desc">
                {{ qualityHint }}
              </div>
            </div>
            <div class="row-actions">
              <el-radio-group
                v-model="qualityMode"
                size="small"
                @change="onQualityChange"
              >
                <el-radio-button value="smooth">
                  流畅
                </el-radio-button>
                <el-radio-button value="balanced">
                  均衡
                </el-radio-button>
                <el-radio-button value="hd">
                  高清
                </el-radio-button>
                <el-radio-button value="native">
                  原生
                </el-radio-button>
              </el-radio-group>
            </div>
          </div>

          <div
            v-if="mirrorSession.running"
            class="row"
          >
            <div class="row-main">
              <div class="row-title">
                当前会话
              </div>
              <div class="row-desc">
                {{ mirrorSession.deviceName || '设备' }} · 运行中
              </div>
            </div>
            <div class="row-actions">
              <el-button
                size="small"
                type="danger"
                plain
                :loading="mirrorStopping"
                @click="onStopMirror"
              >
                停止投屏
              </el-button>
            </div>
          </div>
        </div>

        <div
          v-if="deviceHistory.length"
          class="history"
        >
          <div class="history-head">
            历史设备
          </div>
          <div
            v-for="d in deviceHistory"
            :key="d.serial"
            class="history-row"
          >
            <span
              class="h-name"
              :title="d.serial"
            >{{ d.name }}</span>
            <span class="h-conn">{{ connLabel(d) }}</span>
            <span class="h-time">{{ lastUsedLabel(d.lastUsedMs) }}</span>
            <span
              v-if="d.online"
              class="dot on"
            />
            <button
              class="link-btn"
              :disabled="reconnecting === d.serial"
              @click="onReconnectDevice(d)"
            >
              {{ reconnecting === d.serial ? '连接中' : '连接' }}
            </button>
          </div>
        </div>
      </section>

      <div class="service-line">
        <span class="service-state">
          <span
            class="dot"
            :class="{ on: status.running }"
          />
          连接服务 {{ status.running ? '运行中' : '已停止' }}
          <template v-if="status.running">· {{ status.pcName }}:{{ status.port }}</template>
        </span>
        <span
          v-if="address"
          class="service-addr"
        >
          <code>{{ address }}</code>
          <button
            class="link-btn"
            @click="copyAddress"
          >
            复制
          </button>
        </span>
      </div>
    </template>

    <el-dialog
      v-model="syncHelpOpen"
      title="手机连接 · 使用说明"
      width="520px"
      append-to-body
    >
      <ol class="help-list">
        <li>打开上方「手机连接」开关，页面会显示授权二维码与 6 位配对码</li>
        <li>手机安装「浮云剪贴板」，与电脑连同一个 Wi-Fi</li>
        <li>手机打开 App 自动发现电脑（找不到可手动输入下方地址）</li>
        <li>扫码即完成授权；也可手动输入 6 位配对码</li>
        <li>授权后即可在「投屏」卡片里连接；剪贴板互通在投屏窗口工具栏开启</li>
      </ol>
    </el-dialog>

    <el-dialog
      v-model="mirrorHelpOpen"
      title="投屏 · 使用说明"
      width="520px"
      append-to-body
    >
      <ol class="help-list">
        <li>手机「设置 → 关于手机」连续点击「版本号」7 次，开启开发者模式</li>
        <li>进入「设置 → 系统 → 开发者选项」</li>
        <li>USB 投屏：打开「USB 调试」，插上数据线，在手机弹窗点「允许」</li>
        <li>WiFi 投屏（Android 11+）：打开「无线调试」；或先插线用「一键切换」</li>
        <li>独立投屏（Android 10+）：在投屏窗口工具栏点「独立投屏」，手机可继续做别的事</li>
        <li>中文输入：先在投屏画面上点击手机输入框，键盘弹出后再打字</li>
      </ol>
      <p class="help-note">
        投屏画面仅经 USB 或局域网传输，不经过任何服务器。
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
        ElMessage.success('已停止投屏')
    } catch (e) {
        ElMessage.error({message: parseErrorMessage(e) || String(e), duration: 5000})
    } finally {
        mirrorStopping.value = false
        refreshMirrorSession()
        refreshLinkStatus()
    }
}

/** 最近活跃时间的友好展示 */
function lastSeenLabel(ms) {
    const diff = Date.now() - Number(ms || 0)
    if (!ms || diff < 0) return '—'
    if (diff < 60_000) return '刚刚'
    if (diff < 3600_000) return `${Math.floor(diff / 60_000)} 分钟前`
    const d = new Date(Number(ms))
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`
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

const QUALITY_HINTS = {
  smooth: '长边 1280 · 30fps · 6Mbps — 省流量，适合弱网',
  balanced: '长边 1600 · 30fps · 8Mbps — 延迟与画质均衡（默认）',
  hd: '长边 1920 · 60fps · 16Mbps — 高刷顺滑，USB 首选',
  native: '原生分辨率 · 60fps · 24Mbps — 接近手机原生体验，建议 USB',
}
const qualityHint = computed(() => QUALITY_HINTS[qualityMode.value] || '')

// 保存画质模式（后端持久化，下次开启投屏生效）
async function onQualityChange(mode) {
  try {
    await MirrorService.setQuality(mode)
    ElMessage.success('画质模式已保存，重开投屏后生效')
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
  if (min < 1) return '刚刚'
  if (min < 60) return `${min} 分钟前`
  const h = Math.floor(min / 60)
  if (h < 24) return `${h} 小时前`
  return `${Math.floor(h / 24)} 天前`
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
    ElMessage.success('投屏已开启')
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
    ElMessage.success(`无线连接已建立（${r.serial}），现在可以拔掉 USB 线`)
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
        ? `已检测到同步连接的手机 IP：${knownIp}。确认无误后点确定即可`
        : '请输入手机的 WiFi IP 地址（手机：设置 → WLAN → 当前网络 可查看）',
      '无线投屏',
      {inputValue: knownIp, inputPattern: /^\d{1,3}(\.\d{1,3}){3}$/, inputErrorMessage: 'IP 地址格式不正确'},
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
      ElMessage.info({message: '直连失败，请改用「无线调试」配对：手机 → 开发者选项 → 无线调试 → 使用配对码配对设备', duration: 8000})
      const pr = await ElMessageBox.prompt(
        '输入手机无线调试弹窗中显示的「配对 IP 地址与端口」（如 192.168.0.5:37845）',
        '无线配对',
        {inputPattern: /^\d{1,3}(\.\d{1,3}){3}:\d+$/, inputErrorMessage: '格式应为 IP:端口'},
      )
      const pc = await ElMessageBox.prompt('输入 6 位配对码', '无线配对', {inputPattern: /^\d{6}$/, inputErrorMessage: '应为 6 位数字'})
      const cr = await ElMessageBox.prompt(
        '配对成功后，输入无线调试页面上显示的「IP 地址与端口」（无线调试主界面第一行）',
        '连接无线调试',
        {inputPattern: /^\d{1,3}(\.\d{1,3}){3}:\d+$/, inputErrorMessage: '格式应为 IP:端口'},
      )
      const [pairIp, pairPort] = pr.value.trim().split(':')
      const [cIp, cPort] = cr.value.trim().split(':')
      if (cIp !== ip) {
        ElMessage.warning('两次输入的 IP 不同，将以最后一次为准')
      }
      r = await MirrorService.connectWireless({
        ip: cIp,
        connectPort: Number(cPort),
        pairAddress: `${pairIp}:${pairPort}`,
        pairCode: pc.value.trim(),
      })
    }
    ElMessage.success(`无线连接成功（${r.serial}）`)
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
/* ============ 手机连接页 ============ */
.sync-page {
  display: flex;
  flex-direction: column;
  gap: 18px;
}

.master {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 24px;
  padding-bottom: 14px;
  border-bottom: 1px solid var(--fy-border-light);
}

.master-title {
  font-size: 14px;
  font-weight: 600;
  color: var(--fy-text-primary);
}

.master-desc {
  margin-top: 4px;
  max-width: 540px;
  font-size: 12.5px;
  line-height: 1.6;
  color: var(--fy-text-muted);
}

.master-off {
  padding: 12px 14px;
  border: 1px solid var(--fy-border-light);
  border-radius: 6px;
  font-size: 12.5px;
  color: var(--fy-text-muted);
}

.glance {
  display: flex;
  align-items: center;
  gap: 24px;
  font-size: 12.5px;
  color: var(--fy-text-secondary);
}

.glance-item {
  display: inline-flex;
  align-items: baseline;
  gap: 8px;
}

.g-label {
  font-size: 12px;
  color: var(--fy-text-muted);
}

.g-value {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  color: var(--fy-text-primary);
}

.g-value.muted {
  color: var(--fy-text-muted);
}

.glance .link-btn {
  margin-left: auto;
}

.card {
  padding: 2px 16px 14px;
  border: 1px solid var(--fy-border-light);
  border-radius: 8px;
}

.card-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  min-height: 40px;
  border-bottom: 1px solid var(--fy-border-light);
}

.card-head h3 {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  color: var(--fy-text-primary);
}

.card-actions {
  display: inline-flex;
  align-items: center;
  gap: 12px;
}

.card-empty,
.card-note {
  font-size: 12.5px;
  line-height: 1.65;
  color: var(--fy-text-muted);
}

.card-empty {
  padding: 18px 0 8px;
}

.card-note {
  margin: 12px 0 0;
}

.card-warn {
  margin: 10px 0 2px;
  padding: 8px 10px;
  border-radius: 6px;
  font-size: 12.5px;
  color: #d9863a;
  background: rgba(217, 134, 58, 0.1);
}

.device {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 14px 0 6px;
}

.device-avatar {
  display: grid;
  place-items: center;
  width: 34px;
  height: 34px;
  flex: none;
  border: 1px solid var(--fy-border-light);
  border-radius: 8px;
  color: var(--fy-text-secondary);
}

.device-avatar svg {
  width: 18px;
  height: 18px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.4;
}

.device-main {
  flex: 1;
  min-width: 0;
}

.device-name {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 13px;
  font-weight: 500;
  color: var(--fy-text-primary);
}

.device-sub {
  margin-top: 2px;
  font-size: 12px;
  color: var(--fy-text-muted);
}

.device-side {
  display: inline-flex;
  align-items: center;
  gap: 12px;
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
  padding: 2px 8px;
  border: 1px solid var(--fy-border-light);
  border-radius: 4px;
  font-size: 11.5px;
  color: var(--fy-text-muted);
  white-space: nowrap;
}

.pill.ok {
  color: #3fbf72;
  border-color: rgba(63, 191, 114, 0.35);
}

.link-btn {
  padding: 0;
  border: none;
  background: none;
  font-size: 12.5px;
  color: var(--fy-text-secondary);
  cursor: pointer;
}

.link-btn:hover {
  color: var(--fy-text-primary);
}

.link-btn:disabled {
  cursor: default;
  opacity: 0.5;
}

.link-btn.danger:hover {
  color: #e05b5b;
}

.pair {
  display: flex;
  align-items: center;
  gap: 18px;
  margin-top: 12px;
  padding: 12px;
  border: 1px solid var(--fy-border-light);
  border-radius: 8px;
}

.pair-qr {
  width: 120px;
  height: 120px;
  flex: none;
  border-radius: 6px;
  background: #fff;
}

.pair-info {
  min-width: 0;
}

.pair-code {
  font-family: ui-monospace, SFMono-Regular, Consolas, monospace;
  font-size: 22px;
  letter-spacing: 6px;
  color: var(--fy-text-primary);
}

.pair-hint {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 4px;
  font-size: 12px;
  color: var(--fy-text-muted);
}

.pair-addr {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-top: 8px;
  font-size: 12px;
  color: var(--fy-text-muted);
}

.pair-addr code {
  font-size: 12px;
  color: var(--fy-text-secondary);
}

.rows {
  display: flex;
  flex-direction: column;
}

.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  padding: 12px 0;
  border-bottom: 1px solid var(--fy-border-light);
}

.row:last-child {
  border-bottom: none;
}

.row-title {
  font-size: 13px;
  color: var(--fy-text-primary);
}

.row-desc {
  margin-top: 2px;
  font-size: 12px;
  color: var(--fy-text-muted);
}

.row-actions {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  flex: none;
}

.history {
  margin-top: 6px;
  padding-top: 10px;
  border-top: 1px solid var(--fy-border-light);
}

.history-head {
  margin-bottom: 6px;
  font-size: 12px;
  color: var(--fy-text-muted);
}

.history-row {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 6px 0;
  font-size: 12.5px;
}

.h-name {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  color: var(--fy-text-primary);
  text-overflow: ellipsis;
  white-space: nowrap;
}

.h-conn,
.h-time {
  color: var(--fy-text-muted);
}

.service-line {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  padding-top: 2px;
  font-size: 12px;
  color: var(--fy-text-muted);
}

.service-state {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.service-addr {
  display: inline-flex;
  align-items: center;
  gap: 8px;
}

.service-addr code {
  font-size: 11.5px;
  color: var(--fy-text-muted);
}

.help-list {
  margin: 0;
  padding-left: 18px;
  font-size: 12.5px;
  line-height: 2;
  color: var(--fy-text-secondary);
}

.help-note {
  margin: 10px 0 0;
  font-size: 12px;
  color: var(--fy-text-muted);
}
</style>
