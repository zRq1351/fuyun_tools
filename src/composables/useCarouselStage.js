import {computed, onBeforeUnmount, onMounted, ref, watch} from 'vue'

/**
 * 卡片轮播舞台交互：拖拽滑动 / 松手惯性 / 吸附到最近卡 / 滚轮翻页 / 左右导航长按连翻。
 *
 * 文字剪贴板与图片剪贴板的这套交互逐行相同，差异只有三点，全部由参数注入：
 *  - `step`：卡片间距（几何常量各不相同）
 *  - `onSelectIndex(visibleIdx)`：选中某张卡后如何回写业务状态
 *  - `resolveIndexFromPoint(event)`：点击命中的是哪张卡（两边 DOM id 规则不同）
 *
 * @param {Object} options
 * @param {import('vue').Ref} options.stageRef  舞台容器（滚轮监听挂在它上面）
 * @param {Function} options.itemCount          () => number，当前可见卡片数
 * @param {number} options.step                 卡片间距（px）
 * @param {Function} options.onSelectIndex      (visibleIdx) => void
 * @param {Function} options.resolveIndexFromPoint (event) => number，-1 表示没命中
 * @param {number} [options.wheelGap=200]       滚轮节流窗口（ms）
 */
export function useCarouselStage({
    stageRef,
    itemCount,
    step,
    onSelectIndex,
    resolveIndexFromPoint,
    wheelGap = 200,
}) {
    const scrollPos = ref(0)
    const dragActive = ref(false)
    const inertiaId = ref(null)
    // 拖动或惯性动画中 —— 卡片需要「散开 + 纯色底」避免重叠透明
    const moving = computed(() => dragActive.value || inertiaId.value !== null)
    const currentIndex = computed(() => {
        const total = itemCount()
        if (total <= 0) return 0
        return Math.max(0, Math.min(total - 1, Math.round(scrollPos.value / step)))
    })

    const FRICTION = 0.88
    const MIN_SPEED = 0.02

    let dragStartX = 0
    let dragStartScroll = 0
    let dragMoved = false
    let skipNextClick = false
    let velocitySamples = []
    let rafPending = false
    let pendingScroll = 0
    let wheelTimer = null
    let navRepeatDelayId = null
    let navRepeatIntervalId = null
    let navRepeatDir = 0

    const stopInertia = () => {
        if (inertiaId.value) {
            cancelAnimationFrame(inertiaId.value)
            inertiaId.value = null
        }
    }

    const navigateTo = (idx) => {
        const total = itemCount()
        if (idx < 0 || idx >= total) return
        scrollPos.value = idx * step
        onSelectIndex(idx)
    }

    const snapToNearest = () => {
        const total = itemCount()
        if (total <= 0) return
        const nearest = Math.max(0, Math.min(total - 1, Math.round(scrollPos.value / step)))
        scrollPos.value = nearest * step
        navigateTo(nearest)
    }

    const startInertia = (velocity) => {
        stopInertia()
        let v = Math.max(-1.5, Math.min(1.5, velocity))
        const maxPos = Math.max(0, (itemCount() - 1) * step)
        const animate = () => {
            scrollPos.value += v * 16
            v *= FRICTION
            // 到边界反弹（衰减反向速度），避免硬停
            if (scrollPos.value < 0) {
                scrollPos.value = 0
                v = Math.abs(v) * 0.3
            }
            if (scrollPos.value > maxPos) {
                scrollPos.value = maxPos
                v = -Math.abs(v) * 0.3
            }
            if (Math.abs(v) > MIN_SPEED) {
                inertiaId.value = requestAnimationFrame(animate)
            } else {
                inertiaId.value = null
                snapToNearest()
            }
        }
        inertiaId.value = requestAnimationFrame(animate)
    }

    const onStageMouseDown = (e) => {
        if (e.button !== 0) return
        if (e.target.closest('.action-btn')) return
        stopInertia()
        dragStartX = e.clientX
        dragStartScroll = scrollPos.value
        dragActive.value = true
        dragMoved = false
        velocitySamples = []
        document.body.style.userSelect = 'none'
        document.addEventListener('mousemove', onStageMouseMove)
        document.addEventListener('mouseup', onStageMouseUp)
    }

    const onStageMouseMove = (e) => {
        if (!dragActive.value) return
        const delta = e.clientX - dragStartX
        if (!dragMoved && Math.abs(delta) > 3) dragMoved = true
        if (!dragMoved) return
        pendingScroll = dragStartScroll - delta
        if (!rafPending) {
            rafPending = true
            requestAnimationFrame(() => {
                rafPending = false
                scrollPos.value = pendingScroll
                if (dragActive.value) {
                    velocitySamples.push({time: performance.now(), pos: scrollPos.value})
                    if (velocitySamples.length > 5) velocitySamples.shift()
                }
            })
        }
    }

    const onStageMouseUp = () => {
        const wasDragged = dragMoved
        dragActive.value = false
        document.body.style.removeProperty('user-select')
        document.removeEventListener('mousemove', onStageMouseMove)
        document.removeEventListener('mouseup', onStageMouseUp)

        if (!wasDragged) return
        skipNextClick = true
        // 下一轮事件循环复位：mouseup 落在舞台外时不会有 click 来消费该标记
        setTimeout(() => {
            skipNextClick = false
        }, 0)

        // 末段速度（px/ms）
        let vx = 0
        if (velocitySamples.length >= 2) {
            const first = velocitySamples[0]
            const last = velocitySamples[velocitySamples.length - 1]
            const dt = last.time - first.time
            if (dt > 0) vx = (last.pos - first.pos) / dt
        }
        velocitySamples = []

        if (Math.abs(vx) < MIN_SPEED) {
            snapToNearest()
            return
        }
        startInertia(vx)
    }

    // 卡片是层叠的，逐卡 @click 会被最上层吞掉 → 用元素命中检测
    const onStageClick = (e) => {
        if (skipNextClick) {
            skipNextClick = false
            return
        }
        const idx = resolveIndexFromPoint(e)
        if (idx >= 0) navigateTo(idx)
    }

    const startNavRepeat = (dir) => {
        navRepeatDir = dir
        navigateTo(currentIndex.value + dir)
        navRepeatDelayId = setTimeout(() => {
            navRepeatIntervalId = setInterval(() => {
                const next = currentIndex.value + navRepeatDir
                if (next < 0 || next >= itemCount()) {
                    stopNavRepeat()
                    return
                }
                navigateTo(next)
            }, 120)
        }, 400)
    }

    const stopNavRepeat = () => {
        if (navRepeatDelayId) {
            clearTimeout(navRepeatDelayId)
            navRepeatDelayId = null
        }
        if (navRepeatIntervalId) {
            clearInterval(navRepeatIntervalId)
            navRepeatIntervalId = null
        }
        navRepeatDir = 0
    }

    const onWheel = (e) => {
        e.preventDefault()
        if (wheelTimer) return
        wheelTimer = setTimeout(() => {
            wheelTimer = null
        }, wheelGap)
        const total = itemCount()
        const current = currentIndex.value
        if (current < 0 || total === 0) return
        if (e.deltaY < 0 && current < total - 1) {
            navigateTo(current + 1)
        } else if (e.deltaY > 0 && current > 0) {
            navigateTo(current - 1)
        }
    }

    const jumpToStart = () => navigateTo(0)
    const jumpToEnd = () => navigateTo(itemCount() - 1)

    // 外部选中变化时同步滚动位置（不做选中回写，避免环路）
    const syncScrollTo = (idx) => {
        if (idx >= 0) scrollPos.value = idx * step
    }

    // 舞台元素在 v-if/v-else 分支里（排序模式会换成另一套 DOM），
    // 挂载时不一定存在 → 不能只在 onMounted 挂一次，必须跟着 ref 变化走。
    // 同一元素重复 addEventListener 是幂等的，不必去重。
    const bindWheel = (el) => el?.addEventListener('wheel', onWheel, {passive: false})
    const unbindWheel = (el) => el?.removeEventListener('wheel', onWheel)

    onMounted(() => bindWheel(stageRef.value))
    watch(stageRef, (el, prev) => {
        unbindWheel(prev)
        bindWheel(el)
    }, {flush: 'post'})

    onBeforeUnmount(() => {
        unbindWheel(stageRef.value)
        document.removeEventListener('mousemove', onStageMouseMove)
        document.removeEventListener('mouseup', onStageMouseUp)
        stopInertia()
        stopNavRepeat()
        if (wheelTimer) {
            clearTimeout(wheelTimer)
            wheelTimer = null
        }
    })

    return {
        scrollPos,
        dragActive,
        moving,
        currentIndex,
        onStageMouseDown,
        onStageMouseMove,
        onStageMouseUp,
        onStageClick,
        onWheel,
        startNavRepeat,
        stopNavRepeat,
        navigateTo,
        jumpToStart,
        jumpToEnd,
        syncScrollTo,
    }
}
