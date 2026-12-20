//! useScreenshotSession — 截图会话请求与超时回退 composable。
//! 职责：向后端请求截图（requestScreenshot）、会话未就绪时的超时回退重试（scheduleScreenshotFallback）。
//! 会话的响应式标志（hasScreenshotPayload 等）由 App.vue 持有并注入；
//! 3 个裸 let（请求 promise / 回退标记 / 定时器）转 ref 自持有，供 App.vue 卸载清理与 reset 重置。

import {ref} from 'vue'
import {IPC_COMMANDS} from '../../../services/ipc.js'
import {invoke} from '@tauri-apps/api/core'

export function useScreenshotSession(deps) {
    const {
        hasScreenshotPayload,
        screenshotSessionRequested,
        activeSessionId,
        sourceImagePath,
        captureOriginX,
        captureOriginY,
        longshotResultActive,
        longshotRawPngBase64,
        longshotViewScale,
        longshotViewOffset,
        fallbackRequestedSessionIds,
        screenshotRequestInFlight,
        fetchWindows,
        loadImageFromBase64,
        loadImageFromPath
    } = deps

    const screenshotRequestPromise = ref(null)
    const fallbackRequestedWithoutSession = ref(false)
    const screenshotFallbackTimer = ref(null)

    function scheduleScreenshotFallback() {
      if (!screenshotSessionRequested.value || hasScreenshotPayload.value) return
      if (screenshotFallbackTimer.value) {
        window.clearTimeout(screenshotFallbackTimer.value)
      }
      const scheduledSessionId = activeSessionId.value
      screenshotFallbackTimer.value = window.setTimeout(async () => {
        screenshotFallbackTimer.value = null
        if (scheduledSessionId > 0 && activeSessionId.value !== scheduledSessionId) {
          return
        }
        if (screenshotSessionRequested.value && !hasScreenshotPayload.value) {
          if (scheduledSessionId > 0) {
            if (fallbackRequestedSessionIds.has(scheduledSessionId)) {
              return
            }
            fallbackRequestedSessionIds.add(scheduledSessionId)
          } else {
            if (fallbackRequestedWithoutSession.value) {
              return
            }
            fallbackRequestedWithoutSession.value = true
          }
          const success = await requestScreenshot()
          if (!success) {
            if (scheduledSessionId > 0) {
              fallbackRequestedSessionIds.delete(scheduledSessionId)
            } else {
              fallbackRequestedWithoutSession.value = false
            }
          }
        }
      }, 120)
    }

    async function requestScreenshot() {
      if (screenshotRequestPromise.value) {
        return await screenshotRequestPromise.value
      }
      screenshotRequestInFlight.value = true
      screenshotRequestPromise.value = (async () => {
        try {
          const result = await invoke(IPC_COMMANDS.START_SCREENSHOT)
          if (result.success && (result.image_path || result.png_base64)) {
            longshotResultActive.value = false
            longshotRawPngBase64.value = ''
            longshotViewScale.value = 1
            longshotViewOffset.x = 0
            longshotViewOffset.y = 0
            sourceImagePath.value = String(result.image_path || '')
            hasScreenshotPayload.value = true
            captureOriginX.value = Number(result.origin_x) || 0
            captureOriginY.value = Number(result.origin_y) || 0
            await fetchWindows()
            if (result.png_base64) {
              loadImageFromBase64(result.png_base64)
            } else if (result.image_path) {
              loadImageFromPath(result.image_path)
            }
            return true
          }
          return false
        } catch (error) {
          console.error('请求截图失败:', error)
          return false
        } finally {
          screenshotRequestInFlight.value = false
          screenshotRequestPromise.value = null
        }
      })()
      return await screenshotRequestPromise.value
    }
    return {
        screenshotRequestPromise,
        fallbackRequestedWithoutSession,
        screenshotFallbackTimer,
        requestScreenshot,
        scheduleScreenshotFallback
    }
}
