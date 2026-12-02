<template>
  <div
    class="mirror-page"
    :class="[theme, { fullscreen: isFs, 'bar-show': barShow, 'no-frame': fitMode !== 'contain', 'hide-cursor': idleCursor }]"
    @mousemove="onMouseMove"
  >
    <div
      class="toolbar"
      data-tauri-drag-region
    >
      <div
        class="toolbar-left"
        data-tauri-drag-region
      >
        <span
          class="status"
          :class="{ connected: connected }"
        >
          <span class="dot" />
          <span
            v-if="!connected"
            class="status-text"
          >{{ statusText }}</span>
        </span>
      </div>
      <div class="actions">
        <div class="seg">
          <button
            class="btn"
            :disabled="!connected"
            :title="t('mirror.back')"
            @click="sendBack"
          >
            <svg viewBox="0 0 24 24"><path d="M15.5 4.5 8 12l7.5 7.5" /></svg>
          </button>
          <button
            class="btn"
            :disabled="!connected"
            :title="t('mirror.home')"
            @click="sendHome"
          >
            <svg viewBox="0 0 24 24"><circle
              cx="12"
              cy="12"
              r="7.5"
            /></svg>
          </button>
          <button
            class="btn"
            :disabled="!connected"
            :title="t('mirror.recents')"
            @click="sendRecents"
          >
            <svg viewBox="0 0 24 24"><rect
              x="5"
              y="5"
              width="14"
              height="14"
              rx="2.5"
            /></svg>
          </button>
          <button
            class="btn"
            :disabled="!connected"
            :title="t('mirror.rotate')"
            @click="sendRotate"
          >
            <svg viewBox="0 0 24 24"><path d="M4.5 9a8 8 0 0 1 14.3-2.6M19.5 15a8 8 0 0 1-14.3 2.6M18.8 3.2v3.4h-3.4M5.2 20.8v-3.4h3.4" /></svg>
          </button>
        </div>
        <div class="seg">
          <button
            class="btn"
            :class="{ active: appMode }"
            :disabled="!connected"
            :title="appMode ? t('mirror.appModeExit') : t('mirror.appModeEnter')"
            @click="toggleAppMirror"
          >
            <svg
              v-if="!appMode"
              viewBox="0 0 24 24"
            ><rect
              x="3.5"
              y="3.5"
              width="17"
              height="17"
              rx="2"
            /><rect
              x="9"
              y="9"
              width="9"
              height="9"
              rx="1.5"
              class="fill"
            /></svg>
            <svg
              v-else
              viewBox="0 0 24 24"
            ><rect
              x="3.5"
              y="3.5"
              width="17"
              height="17"
              rx="2"
            /><path d="M9 12h6M12 9l3 3-3 3" /></svg>
          </button>
          <button
            class="btn"
            :class="{ active: wheelSwipeMode }"
            :disabled="!connected"
            :title="wheelSwipeMode ? t('mirror.wheelSwipeOn') : t('mirror.wheelSwipeOff')"
            @click="toggleWheelSwipe"
          >
            <svg viewBox="0 0 24 24"><path d="M12 5v14M7.5 9.5 12 5l4.5 4.5M7.5 14.5 12 19l4.5-4.5" /></svg>
          </button>
          <button
            class="btn"
            :class="{ active: screenOff }"
            :disabled="!connected"
            :title="screenOff ? t('mirror.screenOn') : t('mirror.screenOff')"
            @click="toggleScreenOff"
          >
            <svg
              v-if="!screenOff"
              viewBox="0 0 24 24"
            ><path d="M20 14.5A8.5 8.5 0 0 1 9.5 4a8.5 8.5 0 1 0 10.5 10.5z" /></svg>
            <svg
              v-else
              viewBox="0 0 24 24"
            ><circle
              cx="12"
              cy="12"
              r="4"
            /><path d="M12 2.5v2.5M12 19v2.5M2.5 12H5M19 12h2.5M5.2 5.2l1.8 1.8M17 17l1.8 1.8M18.8 5.2 17 7M7 17l-1.8 1.8" /></svg>
          </button>
          <button
            class="btn"
            :class="{ active: clipboardSync }"
            :disabled="!connected"
            :title="clipboardSync ? t('mirror.clipSyncOn') : t('mirror.clipSyncOff')"
            @click="toggleClipboardSync"
          >
            <svg viewBox="0 0 24 24"><rect
              x="8"
              y="3.5"
              width="11"
              height="14"
              rx="2"
            /><path d="M5 6.5v12a2 2 0 0 0 2 2h9" /></svg>
          </button>
          <button
            class="btn"
            :disabled="!connected"
            :title="t('mirror.exportFiles')"
            @click="onExport"
          >
            <svg viewBox="0 0 24 24"><path d="M12 4v10M8 10.5 12 14.5l4-4M5 19h14" /></svg>
          </button>
        </div>
        <div class="seg win">
          <button
            v-if="!isFs"
            class="btn"
            :title="t('mirror.minimize')"
            @click="minimizeWindow"
          >
            <svg viewBox="0 0 24 24"><path d="M6 12h12" /></svg>
          </button>
          <button
            v-if="!isFs"
            class="btn"
            :disabled="!connected"
            :title="t('mirror.fitWindow')"
            @click="fitWindowToVideo"
          >
            <svg viewBox="0 0 24 24"><rect
              x="4.5"
              y="4.5"
              width="15"
              height="15"
              rx="2"
            /><path d="M8 8h5m-5 0v5" /></svg>
          </button>
          <button
            class="btn"
            :disabled="!connected"
            :title="t('mirror.fitCurrent', {mode: fitLabels[fitMode]})"
            @click="toggleFitMode"
          >
            <svg
              v-if="fitMode === 'contain'"
              viewBox="0 0 24 24"
            ><path d="M4 8V5.5A1.5 1.5 0 0 1 5.5 4H8M16 4h2.5A1.5 1.5 0 0 1 20 5.5V8M20 16v2.5a1.5 1.5 0 0 1-1.5 1.5H16M8 20H5.5A1.5 1.5 0 0 1 4 18.5V16" /></svg>
            <svg
              v-else-if="fitMode === 'cover'"
              viewBox="0 0 24 24"
            ><path d="M4 4h6v2H6v4H4V4zM20 4v6h-2V6h-4V4h6zM4 20v-6h2v4h4v2H4zM20 20h-6v-2h4v-4h2v6z" /></svg>
            <svg
              v-else
              viewBox="0 0 24 24"
            ><path d="M4 9V5.5A1.5 1.5 0 0 1 5.5 4H9M15 4h3.5A1.5 1.5 0 0 1 20 5.5V9M20 15v3.5a1.5 1.5 0 0 1-1.5 1.5H15M9 20H5.5A1.5 1.5 0 0 1 4 18.5V15" /></svg>
          </button>
          <button
            class="btn"
            :title="isFs ? t('mirror.exitFullscreen') : t('mirror.fillScreen')"
            @click="toggleFullscreen"
          >
            <svg
              v-if="!isFs"
              viewBox="0 0 24 24"
            ><rect
              x="5.5"
              y="5.5"
              width="13"
              height="13"
              rx="1.5"
            /></svg>
            <svg
              v-else
              viewBox="0 0 24 24"
            ><path d="M9.5 3.5v4a2 2 0 0 1-2 2h-4M14.5 20.5v-4a2 2 0 0 1 2-2h4M9.5 20.5v-4a2 2 0 0 0-2-2h-4M14.5 3.5v4a2 2 0 0 0 2 2h4" /></svg>
          </button>
          <button
            class="btn close"
            :title="t('mirror.closeMirror')"
            @click="closeWindow"
          >
            <svg viewBox="0 0 24 24"><path d="m6 6 12 12M18 6 6 18" /></svg>
          </button>
        </div>
      </div>
    </div>

    <div
      ref="stageRef"
      class="stage"
    >
      <div
        class="device"
        :class="{ live: connected }"
      >
        <canvas
          ref="canvasRef"
          class="screen"
          @pointerdown="onPointerDown"
          @pointermove="onPointerMove"
          @pointerup="onPointerUp"
          @pointercancel="onPointerUp"
          @wheel.prevent="onWheel"
          @contextmenu.prevent
        />
      </div>
      <input
        ref="kbdRef"
        class="kbd-capture"
        type="text"
        autocomplete="off"
        @compositionend="onCompositionEnd"
        @input="onKbdInput"
      >
      <div
        v-if="dragging"
        class="drag-overlay"
      >
        {{ t('mirror.dropToPhone') }}
      </div>
      <div
        v-if="toastMsg"
        class="toast"
      >
        {{ toastMsg }}
      </div>
      <div
        v-if="!connected || !frameReady"
        class="placeholder"
      >
        <template v-if="errorMsg">
          <div class="placeholder-icon">
            <svg viewBox="0 0 24 24"><rect
              x="7"
              y="2.5"
              width="10"
              height="19"
              rx="2.5"
            /><path d="M10.5 19h3" /></svg>
          </div>
          {{ errorMsg }}
        </template>
        <template v-else>
          <!-- 未连接：静态引导；已连接但无帧：转圈等待 -->
          <div
            v-if="!connected"
            class="placeholder-icon"
          >
            <svg viewBox="0 0 24 24"><rect
              x="6.5"
              y="2.5"
              width="11"
              height="19"
              rx="2.5"
            /><path d="M10.5 19h3" /></svg>
          </div>
          <div
            v-else
            class="loading-ring"
          />
          <div class="loading-text">
            {{ connected ? t('mirror.waitingFrame') : t('mirror.waitingConnect') }}
          </div>
          <div
            v-if="!connected"
            class="loading-hint"
          >
            {{ t('mirror.connectGuide') }}
          </div>
          <div
            v-if="connected && waitingLong"
            class="loading-hint"
          >
            {{ t('mirror.connectHint') }}
          </div>
        </template>
      </div>
      <div
        v-if="exportOpen"
        class="export-backdrop"
        @click.self="exportOpen = false"
      >
        <div class="export-panel">
          <div class="export-head">
            <span class="export-title">{{ t('mirror.exportPanelTitle') }}</span>
            <button
              class="btn"
              :title="t('common.close')"
              @click="exportOpen = false"
            >
              <svg viewBox="0 0 24 24"><path d="m6 6 12 12M18 6 6 18" /></svg>
            </button>
          </div>
          <div class="export-list">
            <div class="export-tip">
              {{ t('mirror.exportHint') }}
            </div>
            <div class="export-list">
              <template v-if="!exportLoading">
                <template
                  v-for="g in exportGroups"
                  :key="g.dir"
                >
                  <div class="export-dir">
                    <span>{{ g.dir }}</span>
                    <span
                      class="sel-all"
                      @click="toggleGroup(g)"
                    >{{ g.allSelected ? t('mirror.unselectAll') : t('mirror.selectAll') }}</span>
                  </div>
                  <label
                    v-for="f in g.files"
                    :key="f.path"
                    class="export-item"
                  >
                    <input
                      v-model="selectedPaths"
                      type="checkbox"
                      :value="f.path"
                    >
                    <span class="fname">{{ f.name }}</span>
                    <span class="fsize">{{ fmtSize(f.size) }}</span>
                  </label>
                  <div
                    v-if="!g.files.length"
                    class="export-empty"
                  >
                    {{ t('mirror.noFiles') }}
                  </div>
                </template>
              </template>
              <div
                v-else
                class="export-empty"
              >
                {{ t('mirror.loadingFiles') }}
              </div>
            </div>
            <div class="export-foot">
              <span class="sel-count">{{ t('mirror.selectedCount', {n: selectedPaths.length}) }}</span>
              <button
                class="btn"
                :title="t('mirror.refreshList')"
                @click="refreshExport"
              >
                <svg viewBox="0 0 24 24"><path d="M4.5 9a8 8 0 0 1 14.3-2.6M19.5 15a8 8 0 0 1-14.3 2.6M18.8 3.2v3.4h-3.4M5.2 20.8v-3.4h3.4" /></svg>
              </button>
              <button
                class="btn primary"
                :disabled="!selectedPaths.length"
                @click="confirmExport"
              >
                {{ t('mirror.exportSelected') }}
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import { onMounted, onUnmounted, computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { invoke } from '@tauri-apps/api/core'
import { IPC_COMMANDS } from '../../services/ipc'   
import { getCurrentWindow } from '@tauri-apps/api/window'
import { getCurrentWebview } from '@tauri-apps/api/webview'
import { LogicalSize } from '@tauri-apps/api/dpi'
import { open as openDialog } from '@tauri-apps/plugin-dialog'
import { useTheme } from '../../composables/useTheme'
import { initTheme } from '../../utils/themeManager'

const { t } = useI18n()
const { currentTheme: theme } = useTheme()
let unlistenResize = null
let unlistenDrag = null

const stageRef = ref(null)
const canvasRef = ref(null)
const kbdRef = ref(null)
const connected = ref(false)

// ---- 剪贴板双向同步 ----
// 手机 → 电脑：走 mirror_clipboard_write（复用同步模块的写入守卫与入库逻辑）
// 电脑 → 手机：轮询本机剪贴板，走 set-clipboard 控制帧
// 回环抑制：syncToken 记录最近一次同步过的文本，两个方向都先和它比对
const clipboardSync = ref(localStorage.getItem('fuyun-mirror-clipboard-sync') !== '0')
let syncToken = ''
let clipPollTimer = null
let clipPolling = false

function toggleClipboardSync() {
  clipboardSync.value = !clipboardSync.value
  localStorage.setItem('fuyun-mirror-clipboard-sync', clipboardSync.value ? '1' : '0')
  if (clipboardSync.value) syncToken = ''
  showToast(clipboardSync.value ? t('mirror.toastClipOn') : t('mirror.toastClipOff'), 1800)
  syncPollSchedule()
}

async function pollClipboardToPhone() {
  if (!connected.value || !clipboardSync.value || clipPolling) return
  clipPolling = true
  try {
    const text = await invoke(IPC_COMMANDS.CLIPBOARD_READ_TEXT).catch(() => '')
    if (!text || text === syncToken || text.length > 200000) return
    syncToken = text
    sendControl({ kind: 'set-clipboard', paste: false, sequence: Date.now(), text })
    showToast(t('mirror.toastClipSynced'), 1200)
  } finally {
    clipPolling = false
  }
}

function syncPollSchedule() {
  if (clipPollTimer) {
    clearInterval(clipPollTimer)
    clipPollTimer = null
  }
  if (connected.value && clipboardSync.value) {
    clipPollTimer = setInterval(pollClipboardToPhone, 1200)
  }
}

const errorMsg = ref('')
// 首帧是否已绘制：未就绪时显示加载态，避免黑屏被误认为失败
const frameReady = ref(false)
const waitingLong = ref(false)
let frameWaitTimer = null
const statusText = ref(t('mirror.notConnected'))
const isFs = ref(false)
// 画面铺放方式：contain = 适应窗口（保持比例、可能留边），cover = 铺满（裁剪边缘）
// 'contain' 适应（完整显示，可能留边）| 'cover' 铺满（裁边）| 'fill' 拉伸（变形，不留边）
const FIT_MODES = ['contain', 'cover', 'fill']
const fitLabels = computed(() => ({
  contain: t('mirror.fitContain'),
  cover: t('mirror.fitCover'),
  fill: t('mirror.fitFill'),
}))
const fitMode = ref(
  FIT_MODES.includes(localStorage.getItem('fuyun-mirror-fit'))
    ? localStorage.getItem('fuyun-mirror-fit')
    : 'contain',
)
let lastFitKey = ''
const barShow = ref(true)
// 散装一次性定时器登记（窗口关闭/卸载时统一清理，避免悬挂回调）
const pendingTimeouts = new Set()
function later(fn, ms) {
  const id = setTimeout(() => {
    pendingTimeouts.delete(id)
    fn()
  }, ms)
  pendingTimeouts.add(id)
  return id
}

// 全屏空闲时隐藏鼠标指针（动一下鼠标立即恢复），避免光标压在看片上
const idleCursor = ref(false)
let cursorTimer = null

function scheduleCursorHide() {
  idleCursor.value = false
  if (cursorTimer) clearTimeout(cursorTimer)
  if (!isFs.value) return
  cursorTimer = setTimeout(() => {
    idleCursor.value = true
  }, 1200)
}

function clearCursorHide() {
  idleCursor.value = false
  if (cursorTimer) {
    clearTimeout(cursorTimer)
    cursorTimer = null
  }
}
const dragging = ref(false)
const toastMsg = ref('')
let toastTimer = null
const exportOpen = ref(false)
const exportLoading = ref(false)
const phoneFiles = ref([])
const selectedPaths = ref([])

// ---- 状态 ----
let ws = null
let decoder = null
let videoW = 0
let videoH = 0
let pointerDown = false
let timestampUs = 0
let stopped = false

// ---- H264 annexb 工具 ----
// 找出所有起始码（00 00 01 / 00 00 00 01）的结束位置
function findStartCodeEnds(data) {
  const ends = []
  const n = data.length
  for (let i = 0; i + 2 < n; i++) {
    if (data[i] === 0 && data[i + 1] === 0 && data[i + 2] === 1) {
      ends.push(i + 3)
      i += 2
    }
  }
  return ends
}

// 从 Annex-B 流中切出 NALU（去掉起始码）
function splitNalus(data) {
  const ends = findStartCodeEnds(data)
  const nalus = []
  for (let k = 0; k < ends.length; k++) {
    const start = ends[k]
    let end = data.length
    if (k + 1 < ends.length) {
      // 下一个起始码的起点（兼容 3 字节与 4 字节起始码）
      let sc = ends[k + 1] - 3
      if (sc > start && data[sc - 1] === 0) sc -= 1
      end = sc
    }
    if (end > start) nalus.push(data.subarray(start, end))
  }
  return nalus
}

function naluType(nalu) {
  return nalu.length > 0 ? nalu[0] & 0x1f : -1
}

// 用 SPS/PPS 构造 avcC description（WebCodecs "avc1.PPCCLL" 需要）
function buildAvcC(sps, pps) {
  const out = new Uint8Array(8 + 2 + sps.length + 1 + 2 + pps.length)
  let o = 0
  out[o++] = 1 // configurationVersion
  out[o++] = sps[1] // AVCProfileIndication
  out[o++] = sps[2] // profile_compatibility
  out[o++] = sps[3] // AVCLevelIndication
  out[o++] = 0xff // lengthSizeMinusOne = 3
  out[o++] = 0xe1 // reserved(3)=111 + numOfSequenceParameterSets=1
  out[o++] = (sps.length >> 8) & 0xff
  out[o++] = sps.length & 0xff
  out.set(sps, o)
  o += sps.length
  out[o++] = 1 // numOfPictureParameterSets
  out[o++] = (pps.length >> 8) & 0xff
  out[o++] = pps.length & 0xff
  out.set(pps, o)
  return out
}

function codecStringFromSps(sps) {
  const hex = (v) => v.toString(16).padStart(2, '0')
  return 'avc1.' + hex(sps[1]) + hex(sps[2]) + hex(sps[3])
}

function ensureDecoder(configPacket) {
  const nalus = splitNalus(configPacket)
  const sps = nalus.find((n) => naluType(n) === 7)
  const pps = nalus.find((n) => naluType(n) === 8)
  if (!sps || !pps) return

  const config = {
    codec: codecStringFromSps(sps),
    description: buildAvcC(sps, pps),
    optimizeForLatency: true,
  }
  if (decoder) {
    try { decoder.close() } catch { /* ignore */ }
    decoder = null
  }
  decoder = new VideoDecoder({
    output: (frame) => {
      drawFrame(frame)
    },
    error: (e) => {
      console.error('[mirror] decoder error:', e)
      // 解码器出错：销毁，等下一个关键帧重新配置
      try { decoder.close() } catch { /* ignore */ }
      decoder = null
    },
  })
  decoder.configure(config)
}

function drawFrame(frame) {
  const canvas = canvasRef.value
  if (!canvas) {
    frame.close()
    return
  }
  if (canvas.width !== frame.displayWidth || canvas.height !== frame.displayHeight) {
    canvas.width = frame.displayWidth
    canvas.height = frame.displayHeight
    if (!videoW) {
      videoW = frame.displayWidth
      videoH = frame.displayHeight
    }
  }
  const ctx = canvas.getContext('2d')
  ctx.drawImage(frame, 0, 0, frame.displayWidth, frame.displayHeight)
  frame.close()
  // 分辨率/容器/铺放方式变化时重新计算显示尺寸
  const fitKey = `${canvas.width}x${canvas.height}|${fitMode.value}`
  if (fitKey !== lastFitKey) {
    lastFitKey = fitKey
    applyFit()
  }
  if (!frameReady.value) {
    frameReady.value = true
    waitingLong.value = false
    if (frameWaitTimer) { clearTimeout(frameWaitTimer); frameWaitTimer = null }
    // 首次出画：画面比例与窗口差得多时自动贴合，避免大片留白
    autoFitWindowIfNeeded()
  }
}

// Annex-B → AVCC：description（avcC）模式下 WebCodecs 要求数据为
// 4 字节大端长度前缀 + NALU，而非 00 00 00 01 起始码。
// keyFrame 时剥掉内嵌 SPS/PPS（类型 7/8，已通过 description 提供）。
function annexbToAvcc(payload, stripParamSets) {
  const nalus = splitNalus(payload)
  const filtered = stripParamSets
    ? nalus.filter((n) => naluType(n) !== 7 && naluType(n) !== 8)
    : nalus
  let total = 0
  for (const n of filtered) total += 4 + n.length
  const out = new Uint8Array(total)
  let o = 0
  for (const n of filtered) {
    const len = n.length
    out[o++] = (len >>> 24) & 0xff
    out[o++] = (len >>> 16) & 0xff
    out[o++] = (len >>> 8) & 0xff
    out[o++] = len & 0xff
    out.set(n, o)
    o += len
  }
  return out
}

function feedChunk(payload, keyFrame) {
  if (!decoder || decoder.state !== 'configured') return
  const data = annexbToAvcc(payload, keyFrame)
  if (!data.length) return
  timestampUs += 33333 // 30fps 节奏的单调时间戳
  try {
    decoder.decode(new EncodedVideoChunk({
      type: keyFrame ? 'key' : 'delta',
      timestamp: timestampUs,
      data,
    }))
  } catch (e) {
    console.error('[mirror] decode failed:', e)
  }
}

// ---- 控制指令 ----
function sendControl(obj) {
  if (ws && ws.readyState === WebSocket.OPEN) {
    ws.send(JSON.stringify(obj))
  }
}

function videoPoint(event) {
  const canvas = canvasRef.value
  const rect = canvas.getBoundingClientRect()
  // 画布 CSS 保持宽高比 letterbox，计算可视图像的缩放与偏移
  const scale = Math.min(rect.width / videoW, rect.height / videoH)
  const dispW = videoW * scale
  const dispH = videoH * scale
  const originX = rect.left + (rect.width - dispW) / 2
  const originY = rect.top + (rect.height - dispH) / 2
  const x = Math.max(0, Math.min(videoW - 1, Math.round((event.clientX - originX) / scale)))
  const y = Math.max(0, Math.min(videoH - 1, Math.round((event.clientY - originY) / scale)))
  return { x, y }
}

function onPointerDown(event) {
  if (!connected.value || !videoW) return
  if (event.button === 2) return // 右键不注入手机
  canvasRef.value.setPointerCapture(event.pointerId)
  pointerDown = true
  const { x, y } = videoPoint(event)
  sendControl({ kind: 'touch', action: 0, x, y, w: videoW, h: videoH, pressure: 1.0 })
}

function onPointerMove(event) {
  if (!connected.value || !pointerDown || !videoW) return
  const { x, y } = videoPoint(event)
  sendControl({ kind: 'touch', action: 2, x, y, w: videoW, h: videoH, pressure: 1.0 })
}

function onPointerUp(event) {
  // mousedown 的默认焦点行为会把焦点抢回 canvas，必须在 pointerup（默认行为之后）再聚焦
  if (connected.value && videoW) refocusKbd()
  if (!connected.value || !pointerDown || !videoW) return
  pointerDown = false
  const { x, y } = videoPoint(event)
  sendControl({ kind: 'touch', action: 1, x, y, w: videoW, h: videoH, pressure: 1.0 })
}

function onWheel(event) {
  if (!connected.value || !videoW) return
  const { x, y } = videoPoint(event)
  // 一格滚轮 = 1；向下滚 → 内容向下（Android 负值）
  const vCells = event.deltaY > 0 ? -1 : 1
  const hCells = event.deltaX > 0 ? -1 : (event.deltaX < 0 ? 1 : 0)
  // 滚轮翻页模式：垂直滚动转为触摸快滑（fling），短视频 App 直接翻页
  if (wheelSwipeMode.value && vCells !== 0) {
    wheelSwipeGesture(vCells, x, y)
    return
  }
  sendControl({ kind: 'scroll', x, y, w: videoW, h: videoH, dx: hCells, dy: vCells })
}

// Android keycode（scrcpy 注入需要 DOWN/UP 两次调用）
function sendKeycode(code) {
  sendControl({ kind: 'keycode', action: 0, keycode: code, repeat: 0, metaState: 0 })
  sendControl({ kind: 'keycode', action: 1, keycode: code, repeat: 0, metaState: 0 })
}
const sendBack = () => sendKeycode(4)       // KEYCODE_BACK
const sendHome = () => sendKeycode(3)       // KEYCODE_HOME
const sendRecents = () => sendKeycode(187)  // KEYCODE_APP_SWITCH
const sendRotate = () => sendControl({ kind: 'rotate' })

// ---- 电脑键盘输入文字 ----
// scrcpy 单条 INJECT_TEXT 上限 300 字符，按码点分块。
// 注意：INJECT_TEXT 走键盘字符映射，只支持 ASCII；中文等走
// 「写设备剪贴板 → 等回显确认 → 注入 KEYCODE_PASTE」通道。
// 实测（HyperOS）：PASTE 粘贴有效；Ctrl+V 会被手机输入法拦截（勿用）。
function sendText(text) {
  if (!text || !connected.value) return
  const chars = [...text]
  for (let i = 0; i < chars.length; i += 200) {
    const chunk = chars.slice(i, i + 200).join('')
    if (/^[\x20-\x7e\n\r\t]*$/.test(chunk)) {
      sendControl({ kind: 'text', text: chunk })
    } else {
      sendDebug(`sendText 中文入队: "${chunk.slice(0, 20)}"`)
      pasteQueue.value.push(chunk)
      if (pasteQueue.value.length === 1) processPasteQueue()
    }
  }
}

// viewer 侧关键事件 → relay 日志（排障埋点，经中继 WARN 落盘）
function sendDebug(msg) {
  sendControl({ kind: 'debug', msg })
}

// 粘贴队列：写剪贴板 → 等设备回显确认内容已落 → 注入 KEYCODE_PASTE
const pasteQueue = ref([])
let pasteWatch = null

function processPasteQueue() {
  if (!pasteQueue.value.length) return
  const chunk = pasteQueue.value[0]
  sendDebug(`set-clipboard 发出: "${chunk.slice(0, 20)}"`)
  sendControl({ kind: 'set-clipboard', paste: false, sequence: Date.now(), text: chunk })
  if (pasteWatch) clearTimeout(pasteWatch)
  // 兜底：回显异常丢失时 3s 后强制粘贴（避免卡队）
  pasteWatch = later(() => firePaste(), 3000)
}

function onClipboardEcho(text) {
  if (!pasteQueue.value.length) return false
  const chunk = pasteQueue.value[0]
  if (text && (text === chunk || text.endsWith(chunk))) {
    sendDebug('回显确认匹配，触发 PASTE')
    if (pasteWatch) clearTimeout(pasteWatch)
    firePaste()
    return true
  }
  return false
}

function firePaste() {
  pasteQueue.value.shift()
  sendDebug('KEYCODE_PASTE 注入')
  // KEYCODE_PASTE = 279
  sendControl({ kind: 'keycode', action: 0, keycode: 279, repeat: 0, metaState: 0 })
  later(() => sendControl({ kind: 'keycode', action: 1, keycode: 279, repeat: 0, metaState: 0 }), 40)
  if (pasteQueue.value.length) later(processPasteQueue, 300)
}

// 特殊键 → Android keycode（Enter/Backspace/方向键等）
const KEY_MAP = {
  Enter: 66,
  Backspace: 67,
  Tab: 61,
  Delete: 112,
  ArrowUp: 19,
  ArrowDown: 20,
  ArrowLeft: 21,
  ArrowRight: 22,
  Home: 122,
  End: 123,
  PageUp: 92,
  PageDown: 93,
}

// window 级键盘捕获：不依赖输入框焦点
function onKeydown(e) {
  if (e.key === 'Escape') {
    if (isFs.value) getCurrentWindow().setFullscreen(false).catch(() => {})
    return
  }
  if (!connected.value) return
  // 焦点在工具栏按钮上时保留按钮语义（空格/回车激活按钮）
  if (e.target && e.target.closest && e.target.closest('.toolbar')) return
  if (e.isComposing || e.key === 'Process') return // IME 组合中，等 compositionend
  if ((e.ctrlKey || e.metaKey) && (e.key === 'v' || e.key === 'V')) {
    e.preventDefault()
    handlePaste()
    return
  }
  if (e.ctrlKey || e.metaKey || e.altKey) return
  if (e.key.length === 1) {
    e.preventDefault()
    sendText(e.key)
    return
  }
  const code = KEY_MAP[e.key]
  if (code) {
    e.preventDefault()
    sendKeycode(code)
  }
}

function onCompositionEnd(e) {
  sendDebug(`compositionend: "${e.data}"`)
  sendText(e.data)
  if (kbdRef.value) kbdRef.value.value = ''
}

function onKbdInput(e) {
  // 输入框只作 IME 组合捕获面。组合过程中严禁清空 value（会打断 IME 组合，
  // 导致 compositionend 不触发、中文丢失）；组合结束由 onCompositionEnd 清空。
  if (e && (e.isComposing || (e.inputType && e.inputType.startsWith('insertComposition')))) return
  if (kbdRef.value) kbdRef.value.value = ''
}

async function handlePaste() {
  try {
    const text = await invoke(IPC_COMMANDS.CLIPBOARD_READ_TEXT)
    if (text) sendText(text)
  } catch { /* ignore */ }
}

function refocusKbd() {
  if (connected.value && kbdRef.value) kbdRef.value.focus({ preventScroll: true })
}

// ---- 拖文件/图片到窗口：adb push 到手机 ----
function showToast(msg, ms = 3000) {
  toastMsg.value = msg
  if (toastTimer) clearTimeout(toastTimer)
  toastTimer = later(() => { toastMsg.value = '' }, ms)
}

async function pushFile(path) {
  if (!connected.value) return
  const name = path.split(/[\\/]/).pop() || path
  showToast(t('mirror.toastTransferring', {name}), 10000)
  try {
    const r = await invoke(IPC_COMMANDS.MIRROR_PUSH_FILE, { path })
    showToast(t('mirror.toastTransferred', {path: r.dest}))
  } catch (err) {
    showToast(t('mirror.toastTransferFailed', {error: String(err)}), 5000)
  }
}

async function onExport() {
  exportOpen.value = true
  refreshExport()
}

async function refreshExport() {
  exportLoading.value = true
  selectedPaths.value = []
  try {
    const r = await invoke(IPC_COMMANDS.MIRROR_LIST_PHONE_FILES)
    phoneFiles.value = r.files || []
  } catch (err) {
    showToast(t('mirror.toastListFailed', {error: String(err)}), 5000)
    phoneFiles.value = []
  } finally {
    exportLoading.value = false
  }
}

const exportGroups = computed(() => {
  const map = new Map()
  for (const f of phoneFiles.value) {
    if (!map.has(f.dir)) map.set(f.dir, [])
    map.get(f.dir).push(f)
  }
  return [...map.entries()].map(([dir, files]) => {
    const all = files.length > 0 && files.every((f) => selectedPaths.value.includes(f.path))
    return { dir, files, allSelected: all }
  })
})

function toggleGroup(g) {
  const paths = g.files.map((f) => f.path)
  if (g.allSelected) {
    selectedPaths.value = selectedPaths.value.filter((p) => !paths.includes(p))
  } else {
    selectedPaths.value = [...new Set([...selectedPaths.value, ...paths])]
  }
}

function fmtSize(n) {
  if (!n) return ''
  if (n < 1024) return `${n} B`
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`
  return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`
}

async function confirmExport() {
  if (!selectedPaths.value.length) return
  try {
    const dir = await openDialog({ directory: true, title: t('mirror.exportSaveTitle') })
    if (!dir) return
    showToast(t('mirror.toastExporting', {n: selectedPaths.value.length}), 20000)
    const r = await invoke(IPC_COMMANDS.MIRROR_PULL_FILES, {
      paths: selectedPaths.value,
      saveDir: dir,
    })
    const n = (r.exported || []).length
    const failed = r.failed || 0
    showToast(
      failed > 0
        ? t('mirror.toastExportPartial', {ok: n, failed, dir: r.saveDir})
        : t('mirror.toastExportDone', {n, dir: r.saveDir}),
      6000,
    )
    exportOpen.value = false
  } catch (err) {
    showToast(t('mirror.toastExportFailed', {error: String(err)}), 5000)
  }
}

async function closeWindow() {
  stopped = true
  // 息屏状态下关窗：先点亮屏幕（后端 stop_session 也有兜底）
  if (screenOff.value) {
    try { sendControl({kind: 'screen-power', on: true}) } catch { /* ignore */ }
  }
  // 关窗即断开：后端监听窗口 Destroyed 会停止会话
  try { await getCurrentWindow().close() } catch { /* ignore */ }
}

async function minimizeWindow() {
  try { await getCurrentWindow().minimize() } catch { /* ignore */ }
}

/**
 * 按容器实际尺寸缩放画布：
 * - 之前只靠 CSS max-width/max-height 约束，画布永远停在原始像素附近，
 *   全屏后四周都留黑边（2026-11-27 用户反馈「全屏不是全屏」）
 * - contain：等比缩放到完整可见；cover：等比放大到铺满，溢出部分裁掉
 */
let fitRaf = 0

function applyFit() {
  // 合并同一帧内的多次调用（拖动窗口时 ResizeObserver 会连发）
  if (fitRaf) return
  fitRaf = requestAnimationFrame(() => {
    fitRaf = 0
    applyFitNow()
  })
}

function applyFitNow() {
  const canvas = canvasRef.value
  const stage = stageRef.value
  if (!canvas || !stage || !canvas.width || !canvas.height) return
  // 设备外框（8px padding + 1px 边框）要扣掉，否则 contain 时边缘被裁
  const frame = fitMode.value === 'contain' ? 18 : 0
  const boxW = Math.max(0, stage.clientWidth - frame)
  const boxH = Math.max(0, stage.clientHeight - frame)
  if (!boxW || !boxH) return
  if (fitMode.value === 'fill') {
    // 拉伸：填满容器，比例可能变形，但不裁剪
    canvas.style.width = `${boxW}px`
    canvas.style.height = `${boxH}px`
    return
  }
  const scale =
    fitMode.value === 'cover'
      ? Math.max(boxW / canvas.width, boxH / canvas.height)
      : Math.min(boxW / canvas.width, boxH / canvas.height)
  const w = Math.round(canvas.width * scale)
  const h = Math.round(canvas.height * scale)
  canvas.style.width = `${w}px`
  canvas.style.height = `${h}px`
}

function onWindowResize() {
  lastFitKey = ''
  applyFit()
}

window.addEventListener('resize', onWindowResize)
// stage 尺寸变化（窗口拖动、工具栏显示/隐藏、进出全屏）时同步缩放
let stageObserver = null
onMounted(() => {
  if (typeof ResizeObserver === 'undefined' || !stageRef.value) return
  stageObserver = new ResizeObserver(() => onWindowResize())
  stageObserver.observe(stageRef.value)
})

function toggleFitMode() {
  const next = FIT_MODES[(FIT_MODES.indexOf(fitMode.value) + 1) % FIT_MODES.length]
  fitMode.value = next
  localStorage.setItem('fuyun-mirror-fit', next)
  lastFitKey = ''
  applyFit()
  const tips = {
    contain: t('mirror.tipContain'),
    cover: t('mirror.tipCover'),
    fill: t('mirror.tipFill'),
  }
  showToast(tips[next])
}

// 最大化键语义：在「铺满屏幕」（真全屏）与窗口化之间切换
async function toggleFullscreen() {
  try {
    const win = getCurrentWindow()
    if (await win.isFullscreen()) {
      await win.setFullscreen(false)
    } else {
      await win.setFullscreen(true)
    }
  } catch { /* ignore */ }
}

function onMouseMove(event) {
  scheduleCursorHide()
  if (!isFs.value) {
    barShow.value = true
    return
  }
  barShow.value = event.clientY <= 48
}

// ---- 窗口随视频方向横竖切换 ----
/**
 * 把窗口调整成与手机画面一致的比例（窗口化模式），消除大面积留白。
 */
async function fitWindowToVideo() {
  if (!videoW || !videoH || isFs.value) return
  const stage = stageRef.value
  if (!stage) return
  const win = getCurrentWindow()
  try {
    const scale = await win.scaleFactor()
    const size = await win.innerSize()
    const innerW = size.width / scale
    const innerH = size.height / scale
    const extraW = Math.max(0, innerW - stage.clientWidth)
    const extraH = Math.max(0, innerH - stage.clientHeight)
    const aspect = videoW / videoH
    const availW = window.screen.availWidth * 0.95
    const availH = window.screen.availHeight * 0.95
    let h = stage.clientHeight || innerH - extraH
    let w = h * aspect
    if (w + extraW > availW) {
      w = Math.max(240, availW - extraW)
      h = w / aspect
    }
    if (h + extraH > availH) {
      h = Math.max(240, availH - extraH)
      w = h * aspect
    }
    await win.setSize(new LogicalSize(Math.round(w + extraW), Math.round(h + extraH)))
    lastFitKey = ''
    applyFitNow()
  } catch { /* 窗口操作失败不影响画面 */ }
}

/** 画面与窗口比例差得多时自动贴合一次（首次出画/旋转后） */
async function autoFitWindowIfNeeded() {
  const stage = stageRef.value
  if (!videoW || !videoH || !stage || isFs.value) return
  if (localStorage.getItem('fuyun-mirror-autofit') === '0') return
  const videoAspect = videoW / videoH
  const stageAspect = stage.clientWidth / Math.max(1, stage.clientHeight)
  if (Math.abs(videoAspect - stageAspect) / videoAspect > 0.12) {
    await fitWindowToVideo()
  }
}

async function syncWindowOrientation() {
  if (!videoW || !videoH) return
  const wantLandscape = videoW > videoH
  const win = getCurrentWindow()
  try {
    const size = await win.innerSize()
    const scale = await win.scaleFactor()
    const curW = size.width / scale
    const curH = size.height / scale
    const isLandscape = curW > curH
    if (isLandscape !== wantLandscape) {
      // 宽高互换，保持用户当前窗口大小比例
      const w = Math.max(288, Math.round(curH))
      const h = Math.max(288, Math.round(curW))
      await win.setSize(new LogicalSize(w, h))
      // 旋转后按新比例再贴合一次，避免留白
      await fitWindowToVideo()
    }
  } catch { /* 窗口操作失败不影响画面 */ }
}

// ---- WS 生命周期 ----
function handleText(text) {
  let msg
  try { msg = JSON.parse(text) } catch { return }
  switch (msg.type) {
    case 'device':
      statusText.value = t('mirror.connectedTo', {name: msg.name})
      break
    case 'codec':
      // h264 确认，等待 session/config
      break
    case 'session': {
      const changed = videoW !== msg.width || videoH !== msg.height
      videoW = msg.width
      videoH = msg.height
      if (changed) syncWindowOrientation()
      break
    }
    case 'stopped':
      connected.value = false
      statusText.value = t('mirror.disconnected')
      if (!stopped && !externalSwitch) {
        // 控制链路断开/流结束/外部停止（如设备切换）：自动重建会话（用户无感恢复）
        // externalSwitch：窗口自身正在切换会话（独立投屏），广播由切换流程自己处理
        if (
          msg.reason === 'control-writer'
          || msg.reason === 'control-reader'
          || msg.reason === 'stream-eof'
          || msg.reason === 'stopped'
        ) {
          recoverSession()
        } else {
          errorMsg.value = t('mirror.sessionEnded')
        }
      }
      break
    case 'clipboard': {
      // 优先消费粘贴队列的写入确认；非队列触发的回显 = 手机端复制
      const deviceText = String(msg.text || '')
      if (!onClipboardEcho(deviceText) && deviceText) {
        if (clipboardSync.value && deviceText !== syncToken) {
          syncToken = deviceText
          invoke(IPC_COMMANDS.MIRROR_CLIPBOARD_WRITE, {text: deviceText})
            .then(() => showToast(t('mirror.toastClipFromPhone'), 1600))
            .catch(() => showToast(t('mirror.toastPhoneClipboard', {text: deviceText.slice(0, 40)}), 2500))
        } else if (!clipboardSync.value) {
          showToast(t('mirror.toastPhoneClipboard', {text: deviceText.slice(0, 40)}), 2500)
        }
      }
      break
    }
    default:
      break
  }
}

function handleBinary(buffer) {
  const data = new Uint8Array(buffer)
  if (data.length < 1) return
  const flags = data[0]
  const payload = data.subarray(1)
  const isConfig = (flags & 1) !== 0
  const isKey = (flags & 2) !== 0
  if (isConfig) {
    ensureDecoder(payload)
    return
  }
  if (isKey && (!decoder || decoder.state !== 'configured')) {
    // 中途加入错过 config 包：关键帧自带 SPS/PPS，直接重建解码器
    ensureDecoder(payload)
  }
  feedChunk(payload, isKey)
}

// ---- 会话自动恢复：控制链路/视频流异常断开时重建会话 ----
let recovering = false
let lastRecoverAt = 0

// ---- 独立投屏（应用模式）状态 ----
const appMode = ref(null) // 当前会话投的应用包名（null = 整屏）
// 息屏投屏：手机面板关闭，渲染与投屏继续
const screenOff = ref(false)
let currentSerial = null
// 窗口自身发起会话切换期间为 true：抑制 stopped 广播触发的恢复与看门狗
let externalSwitch = false

async function switchSession(args) {
  externalSwitch = true
  try {
    if (ws) { try { ws.close() } catch { /* ignore */ } ws = null }
    if (decoder) { try { decoder.close() } catch { /* ignore */ } decoder = null }
    videoW = 0
    videoH = 0
    const info = await invoke(IPC_COMMANDS.MIRROR_START, args)
    currentSerial = info.serial || null
    appMode.value = info.appPackage || null
    connectWebSocket(info.relayPort)
    showToast(info.appPackage ? t('mirror.toastAppModeOn', {pkg: info.appPackage}) : t('mirror.toastAppModeBack'), 3000)
  } catch (e) {
    errorMsg.value = t('mirror.toastSwitchFailed', {error: String(e)})
    statusText.value = t('mirror.notConnected')
  } finally {
    externalSwitch = false
  }
}

// 独立投屏开关：开启时把手机当前前台应用切到虚拟显示器，退出时恢复整屏
async function toggleAppMirror() {
  if (!connected.value) return
  try {
    if (appMode.value) {
      await switchSession(currentSerial ? {serial: currentSerial} : {})
    } else {
      const fg = await invoke(IPC_COMMANDS.MIRROR_FOREGROUND_APP)
      await switchSession({serial: fg.serial, appPackage: fg.package})
    }
  } catch (e) {
    showToast(t('mirror.toastAppModeFailed', {error: String(e)}), 4000)
  }
}

// 息屏开关：on=false 关闭手机面板（投屏继续），on=true 点亮
function toggleScreenOff() {
  if (!connected.value) return
  const next = !screenOff.value
  sendControl({kind: 'screen-power', on: !next})
  screenOff.value = next
  showToast(next ? t('mirror.toastScreenOff') : t('mirror.toastScreenOn'), 3000)
}

// 滚轮翻页模式：滚轮事件转为触摸快滑（fling），短视频 App 直接吸附翻页
const wheelSwipeMode = ref(localStorage.getItem('fuyun-mirror-wheel-swipe') === '1')
// 进行中的滚轮滑动动画（连续滚动时延长目标距离而不是叠加手势）
let swipeGesture = null

function toggleWheelSwipe() {
  wheelSwipeMode.value = !wheelSwipeMode.value
  localStorage.setItem('fuyun-mirror-wheel-swipe', wheelSwipeMode.value ? '1' : '0')
  showToast(wheelSwipeMode.value
    ? t('mirror.toastWheelOn')
    : t('mirror.toastWheelOff'), 3000)
}

// 把滚轮增量合成一次触摸快滑：down → 数个 move（~70ms）→ up，速度足以触发 fling
function wheelSwipeGesture(cells, x, y) {
  const dir = cells > 0 ? 1 : -1
  if (swipeGesture) {
    // 滑动进行中：延长目标（连续滚动合成一次更长的滑动）
    const cap = 1200
    const cur = swipeGesture.ty - swipeGesture.y
    const want = cur + dir * 320 * Math.min(Math.abs(cells), 3)
    swipeGesture.ty = swipeGesture.y + Math.max(-cap, Math.min(cap, want))
    return
  }
  const D = 320 * Math.min(Math.abs(cells), 3)
  sendControl({ kind: 'touch', action: 0, x, y, w: videoW, h: videoH, pressure: 1.0 })
  swipeGesture = { x, y, tx: x, ty: y + dir * D, step: 0 }
  const steps = 5
  swipeGesture.timer = setInterval(() => {
    if (!swipeGesture) { return }
    swipeGesture.step++
    const p = swipeGesture
    const cx = p.x + (p.tx - p.x) * (p.step / steps)
    const cy = p.y + (p.ty - p.y) * (p.step / steps)
    if (p.step >= steps) {
      clearInterval(p.timer)
      sendControl({ kind: 'touch', action: 1, x: cx, y: cy, w: videoW, h: videoH, pressure: 0 })
      swipeGesture = null
    } else {
      sendControl({ kind: 'touch', action: 2, x: cx, y: cy, w: videoW, h: videoH, pressure: 1.0 })
    }
  }, 14)
}

async function recoverSession() {
  if (stopped || recovering) return
  const now = Date.now()
  if (now - lastRecoverAt < 30000) {
    errorMsg.value = t('mirror.toastConnectionLost')
    return
  }
  lastRecoverAt = now
  recovering = true
  showToast(t('mirror.toastConnectionLostShort'), 4000)
  try {
    if (ws) { try { ws.close() } catch { /* ignore */ } ws = null }
    if (decoder) { try { decoder.close() } catch { /* ignore */ } decoder = null }
    videoW = 0
    videoH = 0
    await invoke(IPC_COMMANDS.MIRROR_STOP)
    const info = await invoke(IPC_COMMANDS.MIRROR_START)
    currentSerial = info.serial || null
    appMode.value = info.appPackage || null
    connectWebSocket(info.relayPort)
  } catch (e) {
    errorMsg.value = t('mirror.toastRecoverFailed', {error: String(e)})
  } finally {
    recovering = false
  }
}

// ---- 会话看门狗：断连状态下每 3s 尝试重连 ----
// 覆盖自动恢复失败后的场景（如 USB 切无线期间无设备），后端会话重建好后
// MIRROR_START 走复用分支返回新中继端口，窗口自动接上画面。
let watchdogTimer = null

async function watchdogTick() {
  if (stopped || connected.value || recovering || externalSwitch) return
  try {
    if (ws) { try { ws.close() } catch { /* ignore */ } ws = null }
    const info = await invoke(IPC_COMMANDS.MIRROR_START)
    currentSerial = info.serial || null
    appMode.value = info.appPackage || null
    connectWebSocket(info.relayPort)
  } catch { /* 会话未就绪（无设备/启动中），等下一轮 */ }
}

function connectWebSocket(port) {
  ws = new WebSocket(`ws://127.0.0.1:${port}/mirror`)
  ws.binaryType = 'arraybuffer'
  ws.onopen = () => {
    connected.value = true
    syncPollSchedule()
    errorMsg.value = ''
    frameReady.value = false
    waitingLong.value = false
    if (frameWaitTimer) clearTimeout(frameWaitTimer)
    // 8 秒仍无画面 → 给出排查提示（设备可能锁屏/授权未点）
    frameWaitTimer = later(() => { waitingLong.value = true }, 8000)
    statusText.value = t('mirror.connected')
    refocusKbd() // 为 IME 组合输入聚焦捕获框
    // 会话重建（切换设备/独立投屏/自动恢复）后保持息屏状态
    if (screenOff.value) sendControl({kind: 'screen-power', on: false})
  }
  ws.onmessage = (event) => {
    if (typeof event.data === 'string') {
      handleText(event.data)
    } else {
      handleBinary(event.data)
    }
  }
  ws.onclose = () => {
    connected.value = false
    syncPollSchedule()
    frameReady.value = false
    waitingLong.value = false
    if (frameWaitTimer) { clearTimeout(frameWaitTimer); frameWaitTimer = null }
    if (!stopped) errorMsg.value = t('mirror.errorServiceLost')
    statusText.value = t('mirror.notConnected')
  }
  ws.onerror = () => {}
}

onMounted(async () => {
  initTheme() // 同步后端主题并应用（跨窗口 storage 事件由 useTheme 监听）
  try {
    unlistenResize = await getCurrentWindow().onResized(async () => {
      try { isFs.value = await getCurrentWindow().isFullscreen() } catch { /* ignore */ }
    })
  } catch { /* ignore */ }
  // 全屏状态变化时管理鼠标指针隐藏
  watch(isFs, (fs) => {
    clearCursorHide()
    if (fs) scheduleCursorHide()
  })
  window.addEventListener('keydown', onKeydown)
  try {
    unlistenDrag = await getCurrentWebview().onDragDropEvent((ev) => {
      const p = ev.payload
      if (p.type === 'over') {
        dragging.value = connected.value
      } else if (p.type === 'drop') {
        dragging.value = false
        ;(p.paths || []).forEach((f) => pushFile(f))
      } else {
        dragging.value = false
      }
    })
  } catch { /* ignore */ }
  refocusKbd()
  window.addEventListener('focus', refocusKbd)
  watchdogTimer = setInterval(watchdogTick, 3000)
  try {
    const info = await invoke(IPC_COMMANDS.MIRROR_START)
    currentSerial = info.serial || null
    appMode.value = info.appPackage || null
    connectWebSocket(info.relayPort)
  } catch (e) {
    stopped = true
    errorMsg.value = String(e)
    statusText.value = t('mirror.startFailed')
  }
})

onUnmounted(cleanup)

/** 窗口关闭（beforeunload/pagehide 不一定走 Vue 卸载）时也执行一次清理 */
function cleanup() {
  stopped = true
  if (clipPollTimer) { clearInterval(clipPollTimer); clipPollTimer = null }
  if (watchdogTimer) { clearInterval(watchdogTimer); watchdogTimer = null }
  if (frameWaitTimer) { clearTimeout(frameWaitTimer); frameWaitTimer = null }
  if (pasteWatch) { clearTimeout(pasteWatch); pasteWatch = null }
  if (toastTimer) { clearTimeout(toastTimer); toastTimer = null }
  if (cursorTimer) { clearTimeout(cursorTimer); cursorTimer = null }
  for (const id of pendingTimeouts) clearTimeout(id)
  pendingTimeouts.clear()
  if (swipeGesture) { clearInterval(swipeGesture.timer); swipeGesture = null }
  if (stageObserver) { stageObserver.disconnect(); stageObserver = null }
  window.removeEventListener('resize', onWindowResize)
  window.removeEventListener('keydown', onKeydown)
  window.removeEventListener('focus', refocusKbd)
  if (unlistenResize) { unlistenResize(); unlistenResize = null }
  if (unlistenDrag) { unlistenDrag(); unlistenDrag = null }
  idleCursor.value = false
  if (ws) { try { ws.close() } catch { /* ignore */ } ws = null }
  if (decoder) { try { decoder.close() } catch { /* ignore */ } decoder = null }
}

window.addEventListener('beforeunload', cleanup)
window.addEventListener('pagehide', cleanup)

</script>

<style scoped>
/* ---- 主题令牌（跟随设置页 dark / light / eye-care）---- */
.mirror-page.dark {
  --bg: #0d0d0f;
  --bg-hi: #131316;
  --panel: #0d0d0f;
  --panel-border: #1d1d21;
  --text: #ececef;
  --muted: #8a8a93;
  --btn-bg: transparent;
  --btn-border: transparent;
  --btn-hover-bg: rgba(255, 255, 255, 0.06);
  --btn-hover-border: transparent;
  --btn-text: #a8a8b1;
  --accent: #4caf7d;
  --danger-text: #e06c63;
  --danger-border: transparent;
  --danger-hover-bg: rgba(224, 108, 99, 0.14);
  --danger-hover-text: #f08b83;
  --divider: #1d1d21;
  --pill-bg: #131316;
  --pill-border: #26262b;
}

.mirror-page.light {
  --bg: #f6f6f7;
  --bg-hi: #ffffff;
  --panel: #ffffff;
  --panel-border: #e4e4e8;
  --text: #1a1a1c;
  --muted: #8a8a93;
  --btn-bg: transparent;
  --btn-border: transparent;
  --btn-hover-bg: rgba(24, 24, 27, 0.06);
  --btn-hover-border: transparent;
  --btn-text: #55555d;
  --accent: #16794a;
  --danger-text: #b4322c;
  --danger-border: transparent;
  --danger-hover-bg: rgba(180, 50, 44, 0.1);
  --danger-hover-text: #8f2723;
  --divider: #ededf0;
  --pill-bg: #ffffff;
  --pill-border: #e4e4e8;
}

.mirror-page.eye-care {
  --bg: #f4efe6;
  --bg-hi: #fbf8f2;
  --panel: #faf6ef;
  --panel-border: #e2d8c8;
  --text: #2e2a24;
  --muted: #8b8271;
  --btn-bg: transparent;
  --btn-border: transparent;
  --btn-hover-bg: rgba(90, 70, 45, 0.08);
  --btn-hover-border: transparent;
  --btn-text: #565043;
  --accent: #4a7c59;
  --danger-text: #a6473c;
  --danger-border: transparent;
  --danger-hover-bg: rgba(166, 71, 60, 0.12);
  --danger-hover-text: #8a382f;
  --divider: #ece4d6;
  --pill-bg: #fbf8f2;
  --pill-border: #e2d8c8;
}

.mirror-page {
  width: 100vw;
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: radial-gradient(ellipse at 50% -20%, var(--bg-hi) 0%, var(--bg) 60%);
  color: var(--text);
  font-family: 'Segoe UI', 'Microsoft YaHei', sans-serif;
  user-select: none;
}

.toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  flex-wrap: wrap;
  row-gap: 6px;
  padding: 8px 14px;
  background: var(--panel);
  border-bottom: 1px solid var(--panel-border);
  flex: 0 0 auto;
}

.toolbar-left {
  display: flex;
  align-items: center;
  gap: 10px;
  min-width: 0;
}

.status {
  font-size: 13px;
  color: var(--muted);
  display: inline-flex;
  align-items: center;
  gap: 8px;
  padding: 4px 12px;
  border-radius: 999px;
  background: var(--pill-bg);
  border: 1px solid var(--pill-border);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.status .dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--muted);
  flex: 0 0 auto;
}

.status.connected {
  color: var(--text);
  border-color: var(--accent);
}

.status.connected .dot {
  background: var(--accent);
  box-shadow: none;
  animation: pulse 2s ease-in-out infinite;
}

@keyframes pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.45; }
}

.actions {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  row-gap: 6px;
  gap: 8px;
}

/* 分段式按钮组：手机功能键 / 窗口控制键 */
.seg {
  display: flex;
  align-items: stretch;
  border: 1px solid var(--panel-border);
  border-radius: 6px;
  overflow: hidden;
  background: var(--btn-bg);
}

.seg .btn {
  border: none;
  border-radius: 0;
  background: transparent;
}

.seg .btn:hover:not(:disabled) {
  background: var(--btn-hover-bg);
  color: var(--text);
}

.seg .btn:active:not(:disabled) {
  transform: none;
  background: var(--btn-hover-bg);
}

.seg .btn + .btn {
  border-left: 1px solid var(--btn-border);
}

.seg .btn.close:hover:not(:disabled) {
  background: var(--danger-hover-bg);
  color: var(--danger-hover-text);
}

.seg .btn.active {
  background: var(--accent);
  color: #fff;
}

.seg .btn.active:hover:not(:disabled) {
  background: var(--accent);
  opacity: 0.9;
}

/* 独立投屏图标：内层方块实心 */
.seg .btn svg .fill {
  fill: currentColor;
  stroke: none;
}

.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  width: 30px;
  height: 28px;
  background: var(--btn-bg);
  color: var(--btn-text);
  border: 1px solid var(--btn-border);
  border-radius: 6px;
  cursor: pointer;
  transition: background 0.1s, color 0.15s, border-color 0.15s;
}

.btn svg {
  width: 16px;
  height: 16px;
  fill: none;
  stroke: currentColor;
  stroke-width: 1.8;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.btn:hover:not(:disabled) {
  background: var(--btn-hover-bg);
  color: var(--text);
  border-color: var(--btn-hover-border);
}

.btn:active:not(:disabled) {
  transform: translateY(1px);
}

.btn:disabled {
  opacity: 0.35;
  cursor: default;
}

/* 全屏（铺满屏幕）：工具栏滑出隐藏，画面去 bezel 填满 */
.mirror-page.fullscreen .toolbar {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  z-index: 10;
  transform: translateY(-110%);
  transition: transform 0.16s ease;
}

.mirror-page.fullscreen.bar-show .toolbar {
  transform: none;
}

.mirror-page.fullscreen .device {
  padding: 0;
  border: none;
  border-radius: 0;
  box-shadow: none;
}

.mirror-page.fullscreen .screen {
  max-width: 100vw;
  max-height: 100vh;
  border-radius: 0;
}

/* 铺满模式：去掉设备外框，画布按容器 cover 缩放，超出部分由 stage 裁剪 */
.mirror-page.no-frame .device {
  padding: 0;
  border: none;
  border-radius: 0;
  box-shadow: none;
  overflow: hidden;
}

.mirror-page.hide-cursor,
.mirror-page.hide-cursor * {
  cursor: none !important;
}

.mirror-page.no-frame .screen {
  border-radius: 0;
}

.stage {
  flex: 1;
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  overflow: hidden;
}

.device {
  display: none;
  padding: 8px;
  border-radius: 16px;
  background: #05070a;
  border: 1px solid var(--panel-border);
  box-shadow:
    0 0 0 1px rgba(255, 255, 255, 0.04) inset,
    0 18px 50px rgba(0, 0, 0, 0.55),
    0 4px 16px rgba(0, 0, 0, 0.4);
}

.device.live {
  display: block;
}

.screen {
  display: block;
  background: #000;
  cursor: pointer;
  touch-action: none;
  border-radius: 14px;
}

.placeholder {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 14px;
  color: var(--muted);
  font-size: 14px;
  padding: 0 24px;
  text-align: center;
  line-height: 1.6;
}

.placeholder-icon svg {
  width: 44px;
  height: 44px;
  fill: none;
  stroke: var(--muted);
  stroke-width: 1.6;
  stroke-linecap: round;
  opacity: 0.6;
}

/* 加载态：旋转环 + 文案（首帧出来前的过渡，避免黑屏被误判为失败） */
.loading-ring {
  width: 38px;
  height: 38px;
  border-radius: 50%;
  border: 3px solid rgba(255, 255, 255, 0.14);
  border-top-color: var(--accent, #35bf6c);
  animation: mirror-spin 0.9s linear infinite;
}

@keyframes mirror-spin {
  to { transform: rotate(360deg); }
}

.loading-text {
  color: var(--text);
  font-size: 14px;
}

.loading-hint {
  max-width: 320px;
  font-size: 12px;
  line-height: 1.7;
  color: var(--muted);
  opacity: 0.85;
}

/* 键盘/IME 捕获输入框：不可见但保持焦点（需真实尺寸否则部分 IME 不附着） */
.kbd-capture {
  position: fixed;
  top: 0;
  left: 0;
  width: 40px;
  height: 20px;
  opacity: 0.01;
  border: none;
  padding: 0;
  pointer-events: none;
  z-index: -1;
}

/* 拖文件悬停提示 */
.drag-overlay {
  position: absolute;
  inset: 0;
  z-index: 20;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(10, 30, 20, 0.55);
  color: #fff;
  font-size: 18px;
  letter-spacing: 2px;
  pointer-events: none;
  border: 2px dashed var(--accent);
  border-radius: 14px;
}

/* 操作提示 toast */
.toast {
  position: absolute;
  bottom: 18px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 30;
  max-width: 80%;
  padding: 8px 16px;
  border-radius: 8px;
  background: rgba(15, 22, 28, 0.92);
  color: #dfe5ec;
  font-size: 13px;
  border: 1px solid #2a323c;
  box-shadow: 0 6px 20px rgba(0, 0, 0, 0.4);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

/* 从手机导出文件面板 */
.export-backdrop {
  position: fixed;
  inset: 0;
  z-index: 50;
  background: rgba(0, 0, 0, 0.45);
  display: flex;
  align-items: center;
  justify-content: center;
}

.export-panel {
  width: 88%;
  max-height: 82%;
  display: flex;
  flex-direction: column;
  background: var(--pill-bg);
  border: 1px solid var(--pill-border);
  border-radius: 12px;
  box-shadow: 0 16px 48px rgba(0, 0, 0, 0.5);
  overflow: hidden;
}

.export-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 10px 14px;
  border-bottom: 1px solid var(--pill-border);
}

.export-title {
  font-size: 14px;
  color: var(--text);
}

.export-tip {
  padding: 8px 8px 0;
  font-size: 11px;
  color: var(--muted);
}

.export-list {
  flex: 1;
  overflow-y: auto;
  padding: 6px 8px;
}

.export-dir {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 8px 8px 4px;
  font-size: 12px;
  color: var(--muted);
  font-family: Consolas, monospace;
}

.sel-all {
  cursor: pointer;
  color: var(--accent);
}

.sel-all:hover {
  text-decoration: underline;
}

.export-item {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 5px 8px;
  border-radius: 6px;
  cursor: pointer;
  font-size: 13px;
  color: var(--text);
  user-select: none;
}

.export-item:hover {
  background: var(--btn-hover-bg);
}

.export-item .fname {
  flex: 1;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.export-item .fsize {
  flex: 0 0 auto;
  color: var(--muted);
  font-size: 11px;
  font-family: Consolas, monospace;
}

.export-empty {
  padding: 14px 10px;
  color: var(--muted);
  font-size: 12px;
  text-align: center;
}

.export-foot {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 10px 14px;
  border-top: 1px solid var(--pill-border);
}

.sel-count {
  flex: 1;
  font-size: 12px;
  color: var(--muted);
}

.btn.primary {
  background: var(--accent);
  border-color: var(--accent);
  color: #08130c;
  width: auto;
  padding: 0 14px;
  font-size: 13px;
}

.btn.primary:hover:not(:disabled) {
  background: var(--accent);
  color: #08130c;
  opacity: 0.9;
}

.btn.primary:disabled {
  opacity: 0.4;
}
</style>
