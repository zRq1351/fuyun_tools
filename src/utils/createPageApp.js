import './disableContextMenu'
import {createApp} from 'vue'
import {invoke} from '@tauri-apps/api/core'
import {IPC_COMMANDS} from '../services/ipc'
// element-plus 样式由 unplugin 的 ElementPlusResolver 按组件按需注入（importStyle: 'css'），
// 不再全量引入 dist/index.css（358KB），每个窗口只加载实际使用的组件样式。
// 但 ElMessageBox/ElMessage 是函数式调用（不经模板），按需注入覆盖不到——
// 各页面普遍使用，在此统一补样式（否则弹窗无容器/遮罩/居中，元素裸奔）
import 'element-plus/es/components/message-box/style/css'
import 'element-plus/es/components/message/style/css'
import 'element-plus/theme-chalk/dark/css-vars.css'
import '../pages/shared/theme-variables.css'
import '../pages/shared/app-base.css'
import '../pages/shared/windowBase.css'
import {initTheme, watchThemeStorage, watchSystemTheme} from './themeManager'
import {createI18nInstance, getLocale, getI18nInstance} from './localeManager'
import zhCN from '../locales/zh-CN.json'
import enUS from '../locales/en-US.json'

const i18n = createI18nInstance({
    'zh-CN': zhCN,
    'en-US': enUS
})

// 全局单例：防止多窗口重复注册
let _globalRejectionHandlerRegistered = false
let _localeListenersRegistered = false

// 崩溃自动恢复：同一个窗口 15s 内最多自动重载一次，避免死循环
const RELOAD_GUARD_KEY = 'fy-guard-reloaded-at'
const RELOAD_GUARD_WINDOW_MS = 15000

function reportFrontendError(kind, message, stack) {
    // 通过后端落盘；失败时静默（不能在错误处理里再次抛错）
    invoke(IPC_COMMANDS.LOG_FRONTEND_ERROR, {
        kind,
        message: String(message || '').slice(0, 2000),
        stack: String(stack || '').slice(0, 8000)
    }).catch(() => {})
}

/** 窗口彻底没渲染出来时，给用户一个能看懂、能点的兜底界面 */
function renderCrashFallback(message) {
    const root = document.getElementById('app')
    if (!root) return
    root.textContent = ''
    const box = document.createElement('div')
    box.style.cssText =
        'position:fixed;inset:0;display:flex;flex-direction:column;align-items:center;justify-content:center;' +
        'gap:12px;padding:24px;text-align:center;font-family:system-ui,-apple-system,"Segoe UI",sans-serif;' +
        'background:#111114;color:#f2f2f5'
    const title = document.createElement('div')
    title.textContent = '窗口加载失败'
    title.style.cssText = 'font-size:15px;font-weight:600'
    const desc = document.createElement('div')
    desc.textContent = String(message || '未知错误').slice(0, 240)
    desc.style.cssText = 'font-size:12px;line-height:1.6;color:#95959e;max-width:440px;word-break:break-word'
    const button = document.createElement('button')
    button.textContent = '重新加载'
    button.style.cssText =
        'height:30px;padding:0 14px;border:1px solid #2c2c33;border-radius:6px;' +
        'background:#1b1b20;color:#f2f2f5;font-size:12px;cursor:pointer'
    button.addEventListener('click', () => {
        sessionStorage.removeItem(RELOAD_GUARD_KEY)
        window.location.reload()
    })
    box.append(title, desc, button)
    root.appendChild(box)
}

function installErrorGuard(app, name) {
    app.config.errorHandler = (error, _instance, info) => {
        const message = error instanceof Error ? error.message : String(error)
        const stack = error instanceof Error ? error.stack : ''
        reportFrontendError('vue', `${name} · ${info} · ${message}`, stack)

        // 只有「什么都没渲染出来」才当作窗口崩溃处理：
        // 录屏工具栏曾因 setup 阶段抛错变成透明空窗口，这种情况必须自恢复
        const root = document.getElementById('app')
        const blank = !root || root.childElementCount === 0
        if (!blank) return

        const last = Number(sessionStorage.getItem(RELOAD_GUARD_KEY) || 0)
        if (Date.now() - last > RELOAD_GUARD_WINDOW_MS) {
            sessionStorage.setItem(RELOAD_GUARD_KEY, String(Date.now()))
            console.error('[ErrorGuard] 窗口空白，尝试自动重载一次', error)
            setTimeout(() => window.location.reload(), 300)
            return
        }
        renderCrashFallback(message)
    }

    window.addEventListener('error', (event) => {
        if (!event?.message) return
        reportFrontendError('window', event.message, event.error?.stack || '')
    })
}

/**
 * unhandledrejection 的统一处理：上报 + 抑制控制台重复告警。
 * 以前 installErrorGuard 与 ensureGlobalRejectionHandler 各挂了一个监听，
 * 同一个错误会重复上报两次，且只有后者 preventDefault。
 */
function ensureGlobalRejectionHandler() {
    if (_globalRejectionHandlerRegistered) return
    _globalRejectionHandlerRegistered = true
    window.addEventListener('unhandledrejection', (event) => {
        const reason = event.reason
        console.error('[UnhandledRejection]', reason)
        reportFrontendError('promise', reason?.message || String(reason), reason?.stack || '')
        event.preventDefault()
    })
}

function ensureLocaleListeners() {
    if (_localeListenersRegistered) return
    _localeListenersRegistered = true
    const handler = () => {
        const inst = getI18nInstance()
        if (inst && inst.global) {
            inst.global.locale.value = getLocale()
        }
        document.documentElement.setAttribute('lang', getLocale())
    }
    window.addEventListener('locale-change', handler)
    window.addEventListener('storage', (e) => {
        if (e.key === 'fuyun-locale') {
            handler()
        }
    })
}

/**
 * Create a standard page application factory function
 * @param {Object} rootComponent - Vue root component
 * @param {Object} [options] - Optional config
 * @param {Function} [options.setup] - Extra setup callback after app creation, receives app instance
 * @returns {Object} Vue application instance
 */
export function createPageApp(rootComponent, options = {}) {
    ensureGlobalRejectionHandler()

    initTheme()

    watchThemeStorage((theme) => {
        // themeManager already calls applyTheme internally
    })

    watchSystemTheme((theme) => {
        // themeManager already calls applyTheme internally
    })

    ensureLocaleListeners()

    const app = createApp(rootComponent)

    installErrorGuard(app, options.name || window.location.pathname)

    app.use(i18n)

    if (options.setup) {
        options.setup(app)
    }

    try {
        app.mount('#app')
    } catch (error) {
        // 挂载本身抛错时走统一兜底（重载一次 / 显示错误卡片）
        app.config.errorHandler?.(error, null, 'mount')
    }
    return app
}
