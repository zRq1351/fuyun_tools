/**
 * 浮云工具 - 主题管理器
 * 支持：暗色(dark) / 亮色(light) / 护眼(eye-care)
 *
 * 主题唯一存储：Rust 后端 settings.json（通过 get_theme / set_theme IPC 命令）
 * localStorage 仅作为同步缓存，不作为持久存储
 */

import {IPC_COMMANDS} from '../services/ipc.js'
import {invoke} from '@tauri-apps/api/core'

const THEME_KEY = 'fuyun-theme'
// 本地主题最后修改时间：用于阻止「新窗口初始化时用后端旧值覆盖 localStorage」，
// 该竞态会让用户刚选的主题被其它窗口的 fetchTheme 写回旧值（表现为开关功能后主题色突变）
const THEME_TS_KEY = 'fuyun-theme-ts'
const THEME_TS_GUARD_MS = 8000

function markThemeTouched() {
    try {
        localStorage.setItem(THEME_TS_KEY, String(Date.now()))
    } catch {
        /* 忽略存储异常 */
    }
}

function isThemeRecentlyTouched() {
    try {
        const ts = Number(localStorage.getItem(THEME_TS_KEY) || 0)
        return Date.now() - ts < THEME_TS_GUARD_MS
    } catch {
        return false
    }
}
const THEMES = ['dark', 'light', 'eye-care']
const THEME_LABELS = {
    dark: '暗色',
    light: '亮色',
    'eye-care': '护眼'
}
let themeSaveSeq = 0
// 有在途 set_theme 时禁止 fetchTheme 用旧后端值覆盖本地
let pendingThemeSave = false

/**
 * 获取当前主题（从后端异步读取，同步回退到 localStorage）
 */
export async function fetchTheme() {
    try {
        const theme = await invoke(IPC_COMMANDS.GET_THEME)
        if (THEMES.includes(theme)) {
            // 本地刚改过、后端可能尚未写完：不覆盖
            if (pendingThemeSave) {
                return getTheme()
            }
            // 其它窗口刚切换过主题：本窗口读到的后端值可能是旧值，
            // 绝不能写回 localStorage（会通过 storage 事件把别的窗口也带偏）
            if (theme !== getTheme() && isThemeRecentlyTouched()) {
                return getTheme()
            }
            if (theme !== getTheme()) {
                localStorage.setItem(THEME_KEY, theme)
            }
            return theme
        }
    } catch (e) {
        // 后端不可用时使用 localStorage 缓存
        // eslint-disable-next-line no-console
        console.debug('[ThemeManager] 从后端获取主题失败，使用缓存:', e?.message || e)
    }
    return getTheme()
}

/**
 * 获取当前主题（同步，从 localStorage 缓存读取）
 */
export function getTheme() {
    const saved = localStorage.getItem(THEME_KEY)
    if (THEMES.includes(saved)) return saved
    return 'dark'
}

/**
 * 设置主题（写入后端 + 更新 localStorage 缓存）
 */
export function setTheme(theme) {
    if (!THEMES.includes(theme)) {
        console.warn(`[ThemeManager] 无效的主题: ${theme}`)
        return
    }
    localStorage.setItem(THEME_KEY, theme)
    markThemeTouched()
    applyTheme(theme)
    // 带重试的后端保存（序列号防止过期主题覆盖新主题）
    const seq = ++themeSaveSeq
    pendingThemeSave = true
    const saveWithRetry = (retries = 2) => {
        invoke(IPC_COMMANDS.SET_THEME, {theme}).then(() => {
            if (seq === themeSaveSeq) {
                pendingThemeSave = false
            }
        }).catch(err => {
            console.warn('[ThemeManager] 保存主题到后端失败:', err)
            if (retries > 0 && seq === themeSaveSeq) {
                setTimeout(() => saveWithRetry(retries - 1), 1000)
            } else if (seq === themeSaveSeq) {
                pendingThemeSave = false
            }
        })
    }
    saveWithRetry()
    window.dispatchEvent(new CustomEvent('theme-change', {detail: {theme}}))
}

/**
 * 应用主题到 DOM
 */
export function applyTheme(theme) {
    const validTheme = THEMES.includes(theme) ? theme : 'dark'
    const html = document.documentElement
    if (
        html.classList.contains(validTheme) &&
        html.getAttribute('data-theme') === validTheme &&
        html.classList.length === 1
    ) {
        return
    }
    html.classList.remove('dark', 'light', 'eye-care')
    html.removeAttribute('data-theme')
    html.classList.add(validTheme)
    html.setAttribute('data-theme', validTheme)
    document.body.classList.remove('theme-dark', 'theme-light', 'theme-eye-care')
    document.body.classList.add(`theme-${validTheme}`)
}

export function resetToSystemTheme() {
    localStorage.removeItem(THEME_KEY)
    markThemeTouched()
    applyTheme(getSystemTheme())
    invoke(IPC_COMMANDS.SET_THEME, {theme: getSystemTheme()}).catch(err => {
        // eslint-disable-next-line no-console
    console.debug('[ThemeManager] 重置主题到系统主题失败:', err?.message || err)
    })
}

function getSystemTheme() {
    return window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

export function watchSystemTheme(callback) {
    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)')
    const handler = (e) => {
        if (!localStorage.getItem(THEME_KEY)) {
            const theme = e.matches ? 'dark' : 'light'
            applyTheme(theme)
            callback?.(theme)
        }
    }
    mediaQuery.addEventListener('change', handler)
    return () => mediaQuery.removeEventListener('change', handler)
}

export function watchThemeStorage(callback) {
    const handler = (e) => {
        if (e.key === THEME_KEY) {
            const theme = e.newValue || getSystemTheme()
            if (theme === getTheme() && document.documentElement.classList.contains(theme)) {
                return
            }
            applyTheme(theme)
            callback?.(theme)
        }
    }
    window.addEventListener('storage', handler)
    return () => window.removeEventListener('storage', handler)
}

export function watchThemeChange(callback) {
    const handler = (e) => {
        callback?.(e.detail.theme)
    }
    window.addEventListener('theme-change', handler)
    return () => window.removeEventListener('theme-change', handler)
}

/**
 * 初始化主题：先用 localStorage 快速应用，再从后端同步
 */
export function initTheme() {
    const saved = localStorage.getItem(THEME_KEY)
    const theme = THEMES.includes(saved) ? saved : 'dark'
    applyTheme(theme)
    // 异步从后端同步最新主题
    fetchTheme().then(backendTheme => {
        if (backendTheme && backendTheme !== theme) {
            applyTheme(backendTheme)
            localStorage.setItem(THEME_KEY, backendTheme)
            window.dispatchEvent(new CustomEvent('theme-change', {detail: {theme: backendTheme}}))
        }
    }).catch(err => {
        // eslint-disable-next-line no-console
        console.debug('[ThemeManager] 从后端同步主题失败:', err?.message || err)
    })
    return theme
}

export function getAvailableThemes() {
    return THEMES.map(value => ({
        value,
        label: THEME_LABELS[value] || value
    }))
}

export function isDarkTheme() {
    return getTheme() === 'dark'
}
