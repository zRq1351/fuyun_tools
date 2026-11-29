<template>
  <div class="container">
    <div
      class="interactive-area"
      @mouseleave="onMouseLeave"
    >
      <div
        :class="{ 'active': !isHovered }"
        class="mini-icon"
        data-tauri-drag-region
        @mouseenter="onMouseEnter"
      >
        <el-icon class="magic-icon">
          <magic-stick />
        </el-icon>
      </div>

      <div
        :class="{ 'active': isHovered }"
        class="toolbar"
      >
        <div
          :class="{ disabled: actionLoading }"
          class="toolbar-button translate-btn"
          @click="handleTranslate"
        >
          <el-icon class="btn-icon">
            <collection />
          </el-icon>
          <span class="btn-text">{{ t('selectionToolbar.translate') }}</span>
        </div>

        <div
          :class="{ disabled: actionLoading }"
          class="toolbar-button explain-btn"
          @click="handleExplain"
        >
          <el-icon class="btn-icon">
            <chat-line-round />
          </el-icon>
          <span class="btn-text">{{ t('selectionToolbar.explain') }}</span>
        </div>

        <div
          :class="{ disabled: actionLoading }"
          class="toolbar-button copy-btn"
          @click="handleCopy"
        >
          <el-icon class="btn-icon">
            <document-copy />
          </el-icon>
          <span class="btn-text">{{ t('selectionToolbar.copy') }}</span>
        </div>

        <div
          :class="{ disabled: actionLoading }"
          class="toolbar-button search-btn"
          @click="handleWebSearch"
        >
          <el-icon class="btn-icon">
            <search />
          </el-icon>
          <span class="btn-text">{{ t('selectionToolbar.search') }}</span>
        </div>

        <div
          v-for="prompt in enabledCustomPrompts"
          :key="prompt.name"
          :class="{ disabled: actionLoading }"
          :style="{ color: prompt.color || 'var(--fy-text-muted)', background: parseBackground(prompt.bg_color) }"
          class="toolbar-button custom-btn"
          @click="handleCustomPrompt(prompt.name)"
        >
          <el-icon class="btn-icon">
            <component :is="getIconComponent(prompt.icon || 'Star')" />
          </el-icon>
          <span class="btn-text">{{ prompt.name }}</span>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup>
import {computed, onBeforeUnmount, onMounted, ref} from 'vue'
import {useI18n} from 'vue-i18n'
import * as ElementPlusIconsVue from '@element-plus/icons-vue'
import {ChatLineRound, Collection, DocumentCopy, MagicStick, Search} from '@element-plus/icons-vue'
import {listen} from '@tauri-apps/api/event'
import {currentMonitor, getCurrentWindow} from '@tauri-apps/api/window'
import {openUrl} from '@tauri-apps/plugin-opener'
import {AIService, AISettingsService, ClipboardService, WindowService} from '../../services/ipc'
import {handleAppError} from '@/utils/errorHandler.js'

const {t} = useI18n()

const selectedText = ref('')
const actionLoading = ref(false)
const isHovered = ref(false)
const webSearchEngine = ref('bing')
const customPrompts = ref([])
let unlistenSelectedText = null
let unlistenDomText = null
let unlistenFocus = null
let unlistenMouseOut = null
let unlistenMouseLeave = null
let hoverTimeout = null
let enterTimeout = null
let isAnimating = false // 添加动画锁，防止重复触发
let pendingLeave = false // 动画期间的离开请求，动画完成后执行
let cachedSettings = null // 缓存AI设置，避免每次操作都请求IPC
let settingsCacheTime = 0 // 设置缓存时间戳
const SETTINGS_CACHE_TTL = 5000 // 缓存有效期5秒

const appWindow = getCurrentWindow()

// 动态获取图标组件（仅支持 Element Plus）
const getIconComponent = (iconName) => {
  if (!iconName) return ElementPlusIconsVue.Star

  const icon = ElementPlusIconsVue[iconName]
  if (icon) {
    return icon
  }

  // 默认返回 Star
  return ElementPlusIconsVue.Star
}

// 过滤出启用的自定义按钮
const enabledCustomPrompts = computed(() => {
  return customPrompts.value.filter(prompt => prompt.enabled !== false)
})

// 获取缓存的AI设置（避免每次操作都发起IPC请求）
const getCachedSettings = async (forceRefresh = false) => {
  const now = Date.now()
  if (!forceRefresh && cachedSettings && (now - settingsCacheTime) < SETTINGS_CACHE_TTL) {
    return cachedSettings
  }
  try {
    const settings = await AISettingsService.getSettings()
    cachedSettings = settings
    settingsCacheTime = now
    return settings
  } catch {
    return cachedSettings // 返回旧缓存作为降级
  }
}

// 使设置缓存失效（在操作完成后调用，延迟刷新）
const invalidateSettingsCache = () => {
  settingsCacheTime = 0
}

// 解析背景颜色，使用纯色半透明
const parseBackground = (bgColor) => {
  if (!bgColor) return 'rgba(255, 255, 255, 0.06)'
  return bgColor
}


let stateVersion = 0
let shrunkPhysicalX = null
let shrunkPhysicalY = null
/** 划词弹出后的静默期：光标恰在魔法棒上时不要立刻展开，避免闪几下 */
let blockEnterUntil = 0
let settleExpandTimer = null

function isPointerOverToolbarUi() {
  try {
    const area = document.querySelector('.interactive-area')
    const mini = document.querySelector('.mini-icon')
    return !!((area && area.matches(':hover')) || (mini && mini.matches(':hover')))
  } catch (_) {
    return false
  }
}

/** 静默期结束后：若光标仍停在魔法棒上，补一次展开（否则要移开再进入） */
function scheduleExpandIfPointerOnWand() {
  if (settleExpandTimer) {
    clearTimeout(settleExpandTimer)
    settleExpandTimer = null
  }
  const delay = Math.max(0, blockEnterUntil - Date.now()) + 30
  settleExpandTimer = setTimeout(() => {
    settleExpandTimer = null
    if (isAnimating || isHovered.value) return
    if (Date.now() < blockEnterUntil) return
    if (!isPointerOverToolbarUi()) return
    enterTimeout = setTimeout(() => {
      enterTimeout = null
      if (!isAnimating && !isHovered.value && isPointerOverToolbarUi()) {
        runExpandToolbar()
      }
    }, 40)
  }, delay)
}

async function runExpandToolbar() {
  const currentVersion = ++stateVersion
  isAnimating = true
  const miniIcon = document.querySelector('.mini-icon')
  try {
    const settings = await getCachedSettings().catch(() => null)
    if (settings) {
      webSearchEngine.value = settings.selection_web_search_engine || 'bing'
      customPrompts.value = Array.isArray(settings.selection_custom_prompts) ? settings.selection_custom_prompts : []
    }
    const factor = await appWindow.scaleFactor()
    const physicalPos = await appWindow.outerPosition()
    if (stateVersion !== currentVersion) return
    shrunkPhysicalX = physicalPos.x
    shrunkPhysicalY = physicalPos.y
    const logicalX = physicalPos.x / factor
    const logicalY = physicalPos.y / factor
    let buttonCount = 4
    buttonCount += enabledCustomPrompts.value.length
    const targetWidth = buttonCount * 60 + 12
    const targetHeight = 100
    let newPhysicalX = Math.round(logicalX * factor)
    let newPhysicalY = Math.round(logicalY * factor)
    const newPhysicalWidth = Math.round(targetWidth * factor)
    const newPhysicalHeight = Math.round(targetHeight * factor)
    const monitor = await currentMonitor()
    if (monitor) {
      const minPhysicalX = monitor.position.x
      const minPhysicalY = monitor.position.y
      const maxPhysicalX = monitor.position.x + monitor.size.width - newPhysicalWidth
      const maxPhysicalY = monitor.position.y + monitor.size.height - newPhysicalHeight
      newPhysicalX = Math.max(minPhysicalX, Math.min(newPhysicalX, maxPhysicalX))
      newPhysicalY = Math.max(minPhysicalY, Math.min(newPhysicalY, maxPhysicalY))
    }
    await WindowService.resizeSelectionToolbar(newPhysicalX, newPhysicalY, newPhysicalWidth, newPhysicalHeight)
    if (stateVersion !== currentVersion) return
    isHovered.value = true
    if (miniIcon) {
      miniIcon.style.removeProperty('opacity')
      miniIcon.style.removeProperty('pointer-events')
    }
  } catch (e) {
    console.error('展开工具栏失败:', e)
    if (miniIcon) {
      miniIcon.style.removeProperty('opacity')
      miniIcon.style.removeProperty('pointer-events')
    }
    isHovered.value = false
  } finally {
    isAnimating = false
    pendingLeave = false
  }
}

const onMouseEnter = () => {
  if (isAnimating || isHovered.value) return
  if (Date.now() < blockEnterUntil) {
    // 静默期内已在魔法棒上：期满后自动补展开
    scheduleExpandIfPointerOnWand()
    return
  }
  if (hoverTimeout) {
    clearTimeout(hoverTimeout)
    hoverTimeout = null
  }
  if (enterTimeout) return
  enterTimeout = setTimeout(() => {
    enterTimeout = null
    if (isAnimating || isHovered.value) return
    if (Date.now() < blockEnterUntil) {
      scheduleExpandIfPointerOnWand()
      return
    }
    void runExpandToolbar()
  }, 40)
}

const shrinkWindow = async (version) => {
  try {
    if (version && stateVersion !== version) return

    // 直接切换状态，CSS会立即隐藏工具栏、显示魔法棒
    isHovered.value = false

    // 等待一帧确保CSS生效
    await new Promise(resolve => {
      let done = false
      const finish = () => {
        if (done) return
        done = true
        resolve()
      }
      try {
        requestAnimationFrame(finish)
      } catch (_) {
        finish()
        return
      }
      setTimeout(finish, 32)
    })

    // 缩小窗口到魔法棒尺寸
    const factor = await appWindow.scaleFactor()
    let newPhysicalX, newPhysicalY

    // 缩小后仍用展开前的顶点（顶点不变策略下两者相同）
    if (shrunkPhysicalX !== null && shrunkPhysicalY !== null) {
      newPhysicalX = shrunkPhysicalX
      newPhysicalY = shrunkPhysicalY
    } else {
      const physicalPos = await appWindow.outerPosition()
      newPhysicalX = physicalPos.x
      newPhysicalY = physicalPos.y
    }

    const newPhysicalWidth = Math.round(64 * factor)
    const newPhysicalHeight = Math.round(64 * factor)

    await WindowService.resizeSelectionToolbar(newPhysicalX, newPhysicalY, newPhysicalWidth, newPhysicalHeight)
  } catch (e) {
    isHovered.value = false
    console.error('收起工具栏失败:', e)
  } finally {
    isAnimating = false // 释放动画锁
  }
}

const onMouseLeave = () => {
  // 如果正在动画中，记录待处理离开请求，等动画完成后执行
  if (isAnimating) {
    pendingLeave = true
    return
  }
  // 鼠标未正式进入（还在 enterTimeout 延迟中），取消延迟并忽略
  if (!isHovered.value) {
    if (enterTimeout) {
      clearTimeout(enterTimeout)
      enterTimeout = null
    }
    return
  }

  if (enterTimeout) {
    clearTimeout(enterTimeout)
    enterTimeout = null
  }

  if (hoverTimeout) {
    clearTimeout(hoverTimeout)
  }

  const currentVersion = ++stateVersion
  isAnimating = true // 设置动画锁
  shrinkWindow(currentVersion)
}

const getSafeSelectedText = () => selectedText.value.trim()
const hasSelectionAiConfig = (settings) => {
  const provider = String(settings?.ai_provider || '').trim()
  if (!provider) return false
  const providerConfig = settings?.provider_configs?.[provider]
  if (!providerConfig) return false
  const apiUrl = String(providerConfig.api_url || '').trim()
  const modelName = String(providerConfig.model_name || '').trim()
  const apiKey = String(providerConfig.api_key || '').trim()
  return apiUrl.length > 0 && modelName.length > 0 && apiKey.length > 0
}
const ensureSelectionAiConfigured = async () => {
  try {
    const settings = await getCachedSettings(true)
    if (hasSelectionAiConfig(settings)) {
      return true
    }
    await WindowService.selectionToolbarBlur()
    await WindowService.openSettingsWindow('ai', 'selection_ai_not_configured')
    return false
  } catch (error) {
    handleAppError(error, t('selectionToolbar.readAISettingsFailed'))
    return false
  }
}

const runAction = async (executor, errorMessage) => {
  const text = getSafeSelectedText()
  if (!text || actionLoading.value) return
  actionLoading.value = true
  try {
    if (hoverTimeout) {
      clearTimeout(hoverTimeout)
      hoverTimeout = null
    }
    if (enterTimeout) {
      clearTimeout(enterTimeout)
      enterTimeout = null
    }
    const currentVersion = ++stateVersion
    await shrinkWindow(currentVersion)

    await executor(text)
  } catch (error) {
    handleAppError(error, errorMessage)
  } finally {
    invalidateSettingsCache() // 操作完成后使缓存失效，下次展开时刷新
    actionLoading.value = false
  }
}

onMounted(async () => {
  try {
    if (window.__SELECTION_TOOLBAR_TEXT__) {
      selectedText.value = String(window.__SELECTION_TOOLBAR_TEXT__)
    }
    const onDomText = async (event) => {
      const next = typeof event?.detail === 'string' ? event.detail : ''
      selectedText.value = next
      // 弹出后短时间不响应悬停展开，等魔法棒稳定
      blockEnterUntil = Date.now() + 400
      isHovered.value = false
      if (enterTimeout) {
        clearTimeout(enterTimeout)
        enterTimeout = null
      }
      if (hoverTimeout) {
        clearTimeout(hoverTimeout)
        hoverTimeout = null
      }
      // 光标若已停在魔法棒上，静默期结束后自动展开
      scheduleExpandIfPointerOnWand()
    }
    window.addEventListener('selection-toolbar-text', onDomText)
    unlistenDomText = () => window.removeEventListener('selection-toolbar-text', onDomText)
    unlistenSelectedText = await listen('selected-text', async (event) => {
      selectedText.value = typeof event.payload === 'string' ? event.payload : ''
      blockEnterUntil = Date.now() + 400
      isHovered.value = false
      if (enterTimeout) {
        clearTimeout(enterTimeout)
        enterTimeout = null
      }
      if (hoverTimeout) {
        clearTimeout(hoverTimeout)
        hoverTimeout = null
      }
      scheduleExpandIfPointerOnWand()
    })

    // 不注册 window mouseout / document mouseleave：展开时窗口 resize 会伪造 leave
    unlistenMouseOut = () => {}
    unlistenMouseLeave = () => {}

    unlistenFocus = await appWindow.onFocusChanged(async ({ payload: focused }) => {
      if (!focused && isHovered.value) {
        if (hoverTimeout) {
          clearTimeout(hoverTimeout)
          hoverTimeout = null
        }
        if (enterTimeout) {
          clearTimeout(enterTimeout)
          enterTimeout = null
        }
        const currentVersion = ++stateVersion
        await shrinkWindow(currentVersion)
      }
    })
  } catch (error) {
    console.error('Listen error:', error)
  }
})

onBeforeUnmount(() => {
  if (unlistenSelectedText) {
    unlistenSelectedText()
    unlistenSelectedText = null
  }
  if (unlistenDomText) {
    unlistenDomText()
    unlistenDomText = null
  }
  if (unlistenFocus) {
    unlistenFocus()
    unlistenFocus = null
  }
  if (unlistenMouseOut) {
    unlistenMouseOut()
    unlistenMouseOut = null
  }
  if (unlistenMouseLeave) {
    unlistenMouseLeave()
    unlistenMouseLeave = null
  }
  if (hoverTimeout) {
    clearTimeout(hoverTimeout)
    hoverTimeout = null
  }
  if (enterTimeout) {
    clearTimeout(enterTimeout)
    enterTimeout = null
  }
  if (settleExpandTimer) {
    clearTimeout(settleExpandTimer)
    settleExpandTimer = null
  }
})

const handleTranslate = async () => {
  await runAction(async (text) => {
    const ready = await ensureSelectionAiConfigured()
    if (!ready) return
    await WindowService.selectionToolbarBlur()
    // 使用规范语言名，避免 i18n 文案随界面语言变化
    await AIService.streamTranslate(text, '自动识别', '简体中文')
  }, t('selectionToolbar.translateFailed'))
}

const handleExplain = async () => {
  await runAction(async (text) => {
    const ready = await ensureSelectionAiConfigured()
    if (!ready) return
    await WindowService.selectionToolbarBlur()
    await AIService.streamExplain(text, '简体中文')
  }, t('selectionToolbar.explainFailed'))
}

const handleCopy = async () => {
  await runAction(async (text) => {
    await ClipboardService.copyText(text)
    await WindowService.selectionToolbarBlur()
  }, t('selectionToolbar.copyFailed'))
}

const handleWebSearch = async () => {
  await runAction(async (text) => {
    // 点击搜索时使用缓存设置（刷新缓存以获取最新搜索引擎）
    const settings = await getCachedSettings(true).catch(() => null)
    if (settings) {
      webSearchEngine.value = settings.selection_web_search_engine || 'bing'
    }

    const query = encodeURIComponent(text)
    let url
    switch (webSearchEngine.value) {
      case 'google':
        url = `https://www.google.com/search?q=${query}`
        break
      case 'baidu':
        url = `https://www.baidu.com/s?wd=${query}`
        break
      case 'duckduckgo':
        url = `https://duckduckgo.com/?q=${query}`
        break
      case 'bing':
      default:
        url = `https://www.bing.com/search?q=${query}`
        break
    }
    await openUrl(url)
    await WindowService.selectionToolbarBlur()
  }, t('selectionToolbar.searchFailed'))
}

const handleCustomPrompt = async (promptName) => {
  await runAction(async (text) => {
    const ready = await ensureSelectionAiConfigured()
    if (!ready) return
    await WindowService.selectionToolbarBlur()
    await AIService.streamCustomPrompt(text, promptName, t('selectionToolbar.chinese'))
  }, t('selectionToolbar.customPromptFailed'))
}
</script>

<style>
html, body, #app {
  margin: 0 !important;
  padding: 0 !important;
  width: 100vw !important;
  height: 100vh !important;
  background: transparent !important;
  background-color: transparent !important;
  font-family: var(--fy-font-sans);
  overflow: hidden !important;
  pointer-events: none;
}
</style>

<style scoped>
.container {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  pointer-events: none;
}

.interactive-area {
  pointer-events: auto;
  display: grid;
  place-items: center;
}

.mini-icon, .toolbar {
  grid-area: 1 / 1;
}

.mini-icon {
  opacity: 0;
  pointer-events: none;
  position: absolute;
  transition: none;
}

.mini-icon.active {
  opacity: 1;
  pointer-events: auto;
  position: static;
  -webkit-app-region: drag;
  width: 28px;
  height: 28px;
  background: var(--fy-bg-surface);
  border: 1px solid var(--fy-border);
  border-radius: 8px;
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.16);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  transition: background 120ms ease-out, border-color 120ms ease-out;
}

.mini-icon:hover {
  background: var(--fy-bg-hover);
  border-color: var(--fy-border-hover);
}

.magic-icon {
  font-size: 16px;
  color: var(--fy-text-primary);
  transition: none;
}

.mini-icon:hover .magic-icon {
  transform: none;
}

.toolbar {
  opacity: 0;
  pointer-events: none;
  transition: none;
}

.toolbar.active {
  opacity: 1;
  pointer-events: auto;
  background: var(--fy-bg-surface);
  border-radius: 8px;
  padding: 4px;
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.18);
  border: 1px solid var(--fy-border);
  display: flex;
  flex-direction: row;
  gap: 2px;
  width: auto;
  box-sizing: border-box;
  transform-origin: center center;
  transition: none;
}

.pop-enter-active {
  transition: opacity 120ms ease-out, transform 120ms ease-out;
}

.pop-leave-active {
  transition: none;
}

.pop-enter-from,
.pop-leave-to {
  opacity: 0;
  transform: scale(0.6) translateY(4px);
}

.toolbar-button {
  background: transparent;
  border: none;
  color: var(--fy-text-secondary);
  width: 54px;
  height: 40px;
  border-radius: 6px;
  cursor: pointer;
  font-size: 16px;
  transition: background 120ms ease-out, color 120ms ease-out;
  display: flex;
  align-items: center;
  justify-content: center;
  position: relative;
  overflow: hidden;
  margin: 0 2px;
}

.toolbar-button:hover {
  background: var(--fy-bg-hover);
  color: var(--fy-text-primary);
}

.toolbar-button:active {
  transform: translateY(0) scale(0.95);
}

.toolbar-button.disabled {
  opacity: 0.55;
  pointer-events: none;
}

.btn-icon {
  opacity: 1;
  transform: translateY(0);
  transition: all var(--fy-duration-normal) cubic-bezier(0.2, 0.8, 0.2, 1);
}

.btn-text {
  position: absolute;
  font-size: 11px;
  font-weight: 500;
  letter-spacing: 0.2px;
  opacity: 0;
  transform: translateY(12px);
  transition: all var(--fy-duration-normal) cubic-bezier(0.2, 0.8, 0.2, 1);
}

.toolbar-button:hover .btn-icon {
  opacity: 0;
  transform: translateY(-12px);
}

.toolbar-button:hover .btn-text {
  opacity: 1;
  transform: translateY(0);
}

/* 四个动作按钮统一中性：不再用绿/蓝/黄语义底色（见 .toolbar-button 基础规则） */

.custom-btn {
  /* 背景颜色通过 :style 动态设置 */
}
.custom-btn:hover {
  filter: brightness(1.2);
}
</style>
