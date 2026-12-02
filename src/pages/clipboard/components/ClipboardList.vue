<template>
  <div
    ref="contentRef"
    class="content"
  >
    <div
      v-if="isReorderMode"
      ref="sortableRef"
      class="sortable-grid"
    >
      <div
        v-for="entry in props.visibleHistory"
        :id="'clipboard-item-' + entry.id"
        :key="entry.id"
        class="clipboard-item sortable-item"
      >
        <div class="item-header">
          <span class="item-index">{{
            entry._index !== undefined ? entry._index + 1 : props.visibleHistory.indexOf(entry) + 1
          }}</span>
          <span class="item-category">{{ translateCategory(getItemCategory(entry.id)) }}</span>
          <div
            v-if="isPinned(entry.id)"
            class="item-pinned-dot"
          />
        </div>
        <div class="item-body">
          <FormattedContent :content="entry.content" />
        </div>
      </div>
    </div>
    <div
      v-else
      ref="stageRef"
      class="carousel-stage"
      @click="onStageClick"
      @mousedown="onStageMouseDown"
    >
      <button
        v-if="selectedIndex > 0"
        class="nav-arrow nav-prev"
        @mousedown.stop="startNavRepeat(-1)"
        @mouseup.stop="stopNavRepeat"
        @mouseleave.stop="stopNavRepeat"
      >
        ‹
      </button>
      <button
        v-if="selectedIndex < stackItems.length - 1"
        class="nav-arrow nav-next"
        @mousedown.stop="startNavRepeat(1)"
        @mouseup.stop="stopNavRepeat"
        @mouseleave.stop="stopNavRepeat"
      >
        ›
      </button>
      <div
        v-for="entry in visibleCards"
        :id="'clipboard-item-' + entry.id"
        :key="entry.id"
        :class="{ selected: entry.id === selectedItemId, pinned: entry.pinned }"
        :draggable="isCtrlKeyPressed"
        :style="cardStyle(entry._index)"
        class="clipboard-item"
        @dblclick="handleDoubleClick(entry.id)"
        @dragend="handleDragEnd"
        @dragstart="handleItemDragStart($event, entry.id)"
        @contextmenu.prevent="showContextMenu($event, entry.id, entry._index)"
      >
        <div class="item-header">
          <span class="item-index">{{ entry._index + 1 }}/{{ totalCount || stackItems.length }}</span>
          <span
            class="item-category"
            @click.stop
          >{{ translateCategory(getItemCategory(entry.id)) }}</span>
          <div
            v-if="entry.pinned"
            class="item-pinned-dot"
          />
          <div class="item-actions">
            <button
              v-if="isWebUrl(entry.content)"
              type="button"
              class="action-btn"
              :aria-label="t('clipboard.openLink')"
              :title="t('clipboard.openLink')"
              @click.stop="openWebUrl(entry.content)"
            >
              <Link :size="11" />
            </button>
            <button
              type="button"
              class="action-btn"
              :aria-label="t('clipboard.viewOriginal')"
              :title="t('clipboard.viewOriginal')"
              @click.stop="emit('preview', entry.content, entry.id)"
            >
              <FullScreen :size="11" />
            </button>
            <button
              type="button"
              :class="{ active: entry.pinned }"
              class="action-btn"
              :aria-label="entry.pinned ? t('clipboard.unpin') : t('clipboard.pin')"
              :title="entry.pinned ? t('clipboard.unpin') : t('clipboard.pin')"
              @click.stop="promoteItem(entry.id)"
            >
              <Star :size="11" />
            </button>
            <button
              type="button"
              class="action-btn action-delete"
              :aria-label="t('common.delete')"
              :title="t('common.delete')"
              @click.stop="deleteItem(entry.id)"
            >
              <Close :size="11" />
            </button>
          </div>
        </div>
        <div class="item-body">
          <FormattedContent :content="entry.content" />
        </div>
        <div
          v-if="entry.snippet"
          class="item-snippet"
        >
          <template
            v-for="(part, partIndex) in renderHighlightParts(entry.snippet)"
            :key="partIndex"
          >
            <mark
              v-if="part.hit"
              class="snippet-hit"
            >{{ part.text }}
            </mark>
            <span v-else>{{ part.text }}</span>
          </template>
        </div>
      </div>
    </div>

    <div
      v-if="showLoadMoreHint"
      class="load-more-bar"
    >
      <el-icon
        v-if="isLoadingMore"
        :size="14"
        class="is-loading"
      >
        <Loading />
      </el-icon>
      <span
        class="load-more-text"
        @click="emit('load-more-intent')"
      >
        {{ isLoadingMore ? t('clipboard.loading') : t('clipboard.loadMore') }}
      </span>
    </div>
  </div>
</template>

<script setup>
import {computed, onBeforeUnmount, onMounted, ref, watch, nextTick} from 'vue'
import {Close, FullScreen, Link, Loading, Star} from '@element-plus/icons-vue'
import {openUrl as openExternalUrl} from '@tauri-apps/plugin-opener'
import {useI18n} from 'vue-i18n'
import Sortable from 'sortablejs'
import FormattedContent from '../../../components/FormattedContent.vue'

const {t} = useI18n()

const CARD_WIDTH = 300
const CARD_HEIGHT = 280

const CATEGORY_TRANSLATIONS = {
  '未分类': () => t('common.uncategorized'),
  '全部': () => t('common.all'),
}

const translateCategory = (category) => {
  const translator = CATEGORY_TRANSLATIONS[category]
  return translator ? translator() : category
}

const props = defineProps({
  visibleHistory: {type: Array, required: true},
  selectedItemId: {type: String, required: true},
  getItemCategory: {type: Function, required: true},
  deleteItem: {type: Function, required: true},
  updateSelection: {type: Function, required: true},
  selectAndFillDirect: {type: Function, required: true},
  showContextMenu: {type: Function, required: true},
  handleDragStart: {type: Function, required: true},
  handleDragEnd: {type: Function, required: true},
  promoteItem: {type: Function, required: true},
  isPinned: {type: Function, required: true},
  isCtrlKeyPressed: {type: Boolean, default: false},
  highlightKeyword: {type: String, default: ''},
  hasMore: {type: Boolean, default: false},
  isLoadingPage: {type: Boolean, default: false},
  totalCount: {type: Number, default: 0},
  isReorderMode: {type: Boolean, default: false},
  onReorder: {type: Function, default: null}
})
const emit = defineEmits(['load-more-intent', 'preview'])

const contentRef = ref(null)
const stageRef = ref(null)
const sortableRef = ref(null)
const containerWidth = ref(800)

let resizeObserver = null
let sortableInstance = null

// Sort mode: initialize SortableJS when entering reorder mode
watch(() => props.isReorderMode, async (newVal) => {
  if (newVal) {
    await nextTick()
    initSortable()
  } else {
    destroySortable()
  }
})

const initSortable = () => {
  if (!sortableRef.value || sortableInstance) return
  sortableInstance = Sortable.create(sortableRef.value, {
    animation: 200,
    forceFallback: true,
    delay: 500,
    delayOnTouchOnly: true,
    ghostClass: 'sortable-ghost',
    chosenClass: 'sortable-chosen',
    dragClass: 'sortable-drag',
    fallbackClass: 'sortable-fallback',
    fallbackTolerance: 3,
    fallbackOnBody: true,
    swapThreshold: 0.65,
    onStart: () => {
      setTimeout(() => {
        const el = document.querySelector('.sortable-fallback')
        if (!el) return
        const move = (e) => {
          el.style.left = (e.clientX - el.offsetWidth / 2) + 'px';
          el.style.top = (e.clientY - el.offsetHeight / 2) + 'px'
        }
        document.addEventListener('mousemove', move)
        document.addEventListener('mouseup', function up() {
          document.removeEventListener('mousemove', move);
          document.removeEventListener('mouseup', up)
        })
      }, 50)
    },
    onEnd: (evt) => {
      if (evt.oldIndex !== evt.newIndex) {
        const list = [...props.visibleHistory]
        const [moved] = list.splice(evt.oldIndex, 1)
        list.splice(evt.newIndex, 0, moved)
        if (typeof props.onReorder === 'function') {
          props.onReorder(list)
        }
      }
    }
  })
}

const destroySortable = () => {
  if (sortableInstance) {
    sortableInstance.destroy()
    sortableInstance = null
  }
}

// Calculate visual properties — continuous scroll strip with center-focused scale
const CARD_STEP = 76
const VISIBLE_PAD = 6  // extra cards rendered on each side of viewport

const stackItems = computed(() =>
  props.visibleHistory.map((entry, index) => ({
    ...entry,
    snippet: entry.snippet || '',
    pinned: props.isPinned(entry.id),
  }))
)

// Only render cards within viewport range — massive perf win for large lists
const visibleCards = computed(() => {
  const total = props.visibleHistory.length
  if (total === 0) return []
  const centerIdx = scrollPos.value / CARD_STEP
  const half = (containerWidth.value / CARD_STEP) / 2 + VISIBLE_PAD
  const start = Math.max(0, Math.floor(centerIdx - half))
  const end = Math.min(total, Math.ceil(centerIdx + half) + 1)
  return props.visibleHistory.slice(start, end).map((entry, i) => ({
    ...entry,
    _index: start + i,
    snippet: entry.snippet || '',
    pinned: props.isPinned(entry.id),
  }))
})

const cardStyle = (index) => {
  const w = containerWidth.value
  const viewCenter = w / 2 - CARD_WIDTH / 2
  const moving = dragActive || inertiaId
  const searching = (props.highlightKeyword || '').trim().length > 0

  // Spread out during drag so cards don't block each other
  const spread = moving ? 1.35 : 1
  const step = CARD_STEP * spread
  const cardX = index * step - scrollPos.value * spread + viewCenter
  const cardCenter = cardX + CARD_WIDTH / 2
  const distFromCenter = cardCenter - w / 2
  const absDist = Math.abs(distFromCenter)
  const far = absDist > w * 1.2

  // 卡片一律完全不透明：卡片是层叠的，任何透明度都会让相邻卡片文字
  // 透过来形成叠影（0.94 也够明显）。层次感只靠缩放与 zIndex。
  const scaleMin = searching ? 0.9 : (moving ? 0.86 : 0.88)
  const scaleDecay = searching ? 0.7 : 0.6

  const scale = Math.max(scaleMin, 1 - absDist / (w * scaleDecay))
  const opacity = 1
  // Math.floor 有个致命边界：scrollPos 不为整数时（自由滚动/惯性停下位置有偏差），
  // 中心卡与相邻卡的 absDist 都不足一个 CARD_STEP，floor 后都是 0 → 两卡 z 相同，
  // DOM 靠后的右卡会整体画在中心卡之上（用户截图：2/7 盖住 1/7）。
  // 用 Math.round 保证「离中心越近 z 越高」严格成立。
  const zIndex = 200 - Math.round(absDist / CARD_STEP) * 5

  return {
    left: '0px',
    top: '50%',
    width: CARD_WIDTH + 'px',
    height: CARD_HEIGHT + 'px',
    transform: `translateX(${cardX}px) translateY(-50%) scale(${scale})`,
    opacity,
    zIndex,
    transition: dragActive ? 'none' : undefined,
    // Solid bg during motion, glass only when stationary — massive perf win
    background: (moving || far) ? 'var(--fy-bg-surface)' : undefined,
    backdropFilter: (moving || far) ? 'none' : undefined,
    WebkitBackdropFilter: (moving || far) ? 'none' : undefined,
  }
}

const isLoadingMore = computed(() => props.isLoadingPage && props.visibleHistory.length > 0)
const showLoadMoreHint = computed(() => props.hasMore || isLoadingMore.value)

const handleDoubleClick = (entryId) => props.selectAndFillDirect(entryId)

const renderHighlightParts = (text) => {
  const value = typeof text === 'string' ? text : ''
  const keyword = (props.highlightKeyword || '').trim()
  if (!value || !keyword) return [{text: value, hit: false}]
  const tokens = Array.from(new Set(keyword.split(/\s+/).map(v => v.trim()).filter(Boolean)))
      .sort((a, b) => b.length - a.length)
  if (tokens.length === 0) return [{text: value, hit: false}]
  const sourceLower = value.toLowerCase()
  const tokenLowers = tokens.map(t => t.toLowerCase())
  const out = []
  let start = 0
  while (start < value.length) {
    let bestIndex = -1, bestLen = 0
    for (let i = 0; i < tokenLowers.length; i++) {
      const idx = sourceLower.indexOf(tokenLowers[i], start)
      if (idx === -1) continue
      if (bestIndex === -1 || idx < bestIndex || (idx === bestIndex && tokenLowers[i].length > bestLen)) {
        bestIndex = idx; bestLen = tokenLowers[i].length
      }
    }
    if (bestIndex === -1) { out.push({text: value.slice(start), hit: false}); break }
    if (bestIndex > start) out.push({text: value.slice(start, bestIndex), hit: false})
    out.push({text: value.slice(bestIndex, bestIndex + bestLen), hit: true})
    start = bestIndex + bestLen
  }
  return out.length > 0 ? out : [{text: value, hit: false}]
}

const handleItemDragStart = (e, id) => {
  if (typeof props.handleDragStart === 'function') props.handleDragStart(e, id)
}

const isWebUrl = (v) => !!v && /^https?:\/\/\S+$/i.test(v.trim()) || /^www\.\S+$/i.test(v.trim())
const openWebUrl = async (v) => {
  try {
    if (!v) return
    const t = v.trim()
    const url = /^https?:\/\//i.test(t) ? t : /^www\./i.test(t) ? `https://${t}` : t
    await openExternalUrl(url)
  } catch (e) { /* ignore */ }
}

// --- Scroll / drag state ---
const scrollPos = ref(0)  // current scroll offset in px
let dragStartX = 0
let dragStartScroll = 0
let dragActive = false
let dragMoved = false

// Derived: which card is closest to center
const selectedIndex = computed(() => {
  if (props.visibleHistory.length === 0) return 0
  return Math.max(0, Math.min(props.visibleHistory.length - 1,
    Math.round(scrollPos.value / CARD_STEP)))
})

// Auto-load more when approaching end of loaded items
const LOAD_MORE_GAP = 5
watch(selectedIndex, (idx) => {
  if (props.hasMore && !props.isLoadingPage && idx >= props.visibleHistory.length - LOAD_MORE_GAP) {
    emit('load-more-intent')
  }
})

// Keep scrollPos synced with external selection changes
const syncScrollToSelection = () => {
  const idx = props.visibleHistory.findIndex(e => e.id === props.selectedItemId)
  if (idx >= 0) {
    scrollPos.value = idx * CARD_STEP
  }
}

const onStageMouseDown = (e) => {
  if (e.button !== 0) return
  if (e.target.closest('.action-btn')) return
  stopInertia()
  dragStartX = e.clientX
  dragStartScroll = scrollPos.value
  dragActive = true
  dragMoved = false
  velocitySamples = []
  document.body.style.userSelect = 'none'
  document.addEventListener('mousemove', onStageMouseMove)
  document.addEventListener('mouseup', onStageMouseUp)
}

const onStageMouseMove = (e) => {
  if (!dragActive) return
  const delta = e.clientX - dragStartX
  if (!dragMoved && Math.abs(delta) > 3) dragMoved = true
  if (!dragMoved) return
  // RAF-throttle: batch all mousemove events into at most one update per frame
  pendingScroll = dragStartScroll - delta
  if (!rafPending) {
    rafPending = true
    requestAnimationFrame(() => {
      rafPending = false
      scrollPos.value = pendingScroll
      if (dragActive) {
        velocitySamples.push({ time: performance.now(), pos: scrollPos.value })
        if (velocitySamples.length > 5) velocitySamples.shift()
      }
    })
  }
}

let rafPending = false
let pendingScroll = 0

const onStageMouseUp = () => {
  const wasDragged = dragMoved
  dragActive = false
  document.body.style.removeProperty('user-select')
  document.removeEventListener('mousemove', onStageMouseMove)
  document.removeEventListener('mouseup', onStageMouseUp)

  if (!wasDragged) return
  skipNextClick = true
  // Reset flag on next tick — handles case where mouseup happens outside stage
  // and no click event fires to consume the flag
  setTimeout(() => { skipNextClick = false }, 0)

  // Calculate velocity from recent samples (px/ms)
  let vx = 0
  if (velocitySamples.length >= 2) {
    const first = velocitySamples[0]
    const last = velocitySamples[velocitySamples.length - 1]
    const dt = last.time - first.time
    if (dt > 0) vx = (last.pos - first.pos) / dt
  }
  velocitySamples = []

  const absV = Math.abs(vx)
  if (absV < 0.02) {
    snapToNearest()
    return
  }
  startInertia(vx)
}

// --- Inertia animation ---
const FRICTION = 0.88
const MIN_SPEED = 0.02

const startInertia = (velocity) => {
  stopInertia()
  let v = Math.max(-1.5, Math.min(1.5, velocity))
  const maxPos = Math.max(0, (props.visibleHistory.length - 1) * CARD_STEP)
  const animate = () => {
    scrollPos.value += v * 16
    v *= FRICTION

    // Bounce at edges
    if (scrollPos.value < 0) { scrollPos.value = 0; v = Math.abs(v) * 0.3 }
    if (scrollPos.value > maxPos) { scrollPos.value = maxPos; v = -Math.abs(v) * 0.3 }

    if (Math.abs(v) > MIN_SPEED) {
      inertiaId = requestAnimationFrame(animate)
    } else {
      inertiaId = null
      snapToNearest()
    }
  }
  inertiaId = requestAnimationFrame(animate)
}

const stopInertia = () => {
  if (inertiaId) { cancelAnimationFrame(inertiaId); inertiaId = null }
}

const snapToNearest = () => {
  const nearestIdx = Math.max(0, Math.min(props.visibleHistory.length - 1,
    Math.round(scrollPos.value / CARD_STEP)))
  scrollPos.value = nearestIdx * CARD_STEP
  navigateTo(nearestIdx)
}

let velocitySamples = []
let inertiaId = null

let skipNextClick = false

const handleClick = (entryId) => {
  if (skipNextClick) { skipNextClick = false; return }
  const idx = props.visibleHistory.findIndex(e => e.id === entryId)
  if (idx >= 0) navigateTo(idx)
}

// Stage-level click: use elementFromPoint to hit the correct card
// (per-card @click fails when cards overlap — the topmost card captures all clicks)
const onStageClick = (e) => {
  if (skipNextClick) { skipNextClick = false; return }
  const el = document.elementFromPoint(e.clientX, e.clientY)
  const card = el?.closest('.clipboard-item')
  if (!card) return
  const id = card.id?.replace('clipboard-item-', '')
  if (id) {
    const idx = props.visibleHistory.findIndex(entry => entry.id === id)
    if (idx >= 0) navigateTo(idx)
  }
}

const navigateTo = (idx) => {
  const id = props.visibleHistory[idx]?.id
  if (id) {
    scrollPos.value = idx * CARD_STEP
    props.updateSelection(id, false, null, null)
  }
}

// Long-press repeat for nav arrows
let navRepeatDelayId = null
let navRepeatIntervalId = null
let navRepeatDir = 0

const startNavRepeat = (dir) => {
  navRepeatDir = dir
  navigateTo(selectedIndex.value + dir)
  navRepeatDelayId = setTimeout(() => {
    navRepeatIntervalId = setInterval(() => {
      const next = selectedIndex.value + navRepeatDir
      if (next < 0 || next >= props.visibleHistory.length) { stopNavRepeat(); return }
      navigateTo(next)
    }, 120)
  }, 400)
}

const stopNavRepeat = () => {
  if (navRepeatDelayId) { clearTimeout(navRepeatDelayId); navRepeatDelayId = null }
  if (navRepeatIntervalId) { clearInterval(navRepeatIntervalId); navRepeatIntervalId = null }
  navRepeatDir = 0
}

const jumpToStart = () => navigateTo(0)
const jumpToEnd = () => navigateTo(props.visibleHistory.length - 1)

// Sync scroll position when selection changes externally (keyboard, etc.)
watch(() => props.selectedItemId, () => {
  if (dragActive) return
  const idx = props.visibleHistory.findIndex(e => e.id === props.selectedItemId)
  if (idx >= 0) {
    scrollPos.value = idx * CARD_STEP
  }
})

let wheelTimer = null
const WHEEL_GAP = 200

const onWheel = (e) => {
  e.preventDefault()
  if (wheelTimer) return
  wheelTimer = setTimeout(() => { wheelTimer = null }, WHEEL_GAP)
  const current = selectedIndex.value
  if (current < 0 || props.visibleHistory.length === 0) return
  if (e.deltaY < 0 && current < props.visibleHistory.length - 1) {
    navigateTo(current + 1)
  } else if (e.deltaY > 0 && current > 0) {
    navigateTo(current - 1)
  }
}

onMounted(() => {
  containerWidth.value = contentRef.value?.clientWidth || 800
  syncScrollToSelection()
  resizeObserver = new ResizeObserver(() => {
    containerWidth.value = contentRef.value?.clientWidth || 800
  })
  if (contentRef.value) resizeObserver.observe(contentRef.value)
  stageRef.value?.addEventListener('wheel', onWheel, {passive: false})
})

onBeforeUnmount(() => {
  resizeObserver?.disconnect()
  stageRef.value?.removeEventListener('wheel', onWheel)
  // 拖拽中卸载时清理 document 级监听
  document.removeEventListener('mousemove', onStageMouseMove)
  document.removeEventListener('mouseup', onStageMouseUp)
  stopInertia()
  stopNavRepeat()
})

defineExpose({contentRef, jumpToStart, jumpToEnd})
</script>

<style scoped>
.content {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: visible;
}

.carousel-stage {
  flex: 1;
  min-height: 0;
  position: relative;
  overflow: visible;
  perspective: 1000px;
  cursor: grab;
}

.carousel-stage:active {
  cursor: grabbing;
}

.nav-arrow {
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  z-index: 300;
  width: 36px;
  height: 60px;
  border: none;
  background: rgba(0, 0, 0, 0.15);
  color: var(--fy-text-primary);
  font-size: 28px;
  line-height: 1;
  cursor: pointer;
  border-radius: var(--fy-radius-md);
  opacity: 0;
  transition: opacity 0.16s ease, background 0.16s ease;
  display: flex;
  align-items: center;
  justify-content: center;
  backdrop-filter: none;
}

.carousel-stage:hover .nav-arrow {
  opacity: 1;
}

.nav-arrow:hover {
  background: var(--fy-accent-bg);
  color: var(--fy-accent);
}

.nav-prev { left: 8px; }
.nav-next { right: 8px; }

.clipboard-item {
  position: absolute;
  left: 0;
  display: flex;
  flex-direction: column;
  width: 260px;
  height: 250px;
  white-space: normal;
  background: var(--fy-glass-bg);
  border: 1px solid var(--fy-glass-border);
  border-radius: var(--fy-radius-lg);
  padding: 0;
  cursor: pointer;
  user-select: none;
  backdrop-filter: var(--fy-glass-blur);
  -webkit-backdrop-filter: var(--fy-glass-blur);
  color: var(--fy-text-primary);
  box-shadow: 0 4px 20px rgba(0, 0, 0, 0.1);
  transition: transform 0.4s var(--fy-ease-out),
              opacity 0.4s var(--fy-ease-out),
              box-shadow 0.22s ease;
  overflow: hidden;
  contain: layout style paint;
  will-change: transform, opacity;
}

/* 选中卡只做边框高亮：背景若用 --fy-bg-active（12% 透明色）会整卡变玻璃，
   层叠布局下相邻卡片文字会透过来（用户反馈：前后卡文字重叠看不清） */
.clipboard-item.selected {
  background: var(--fy-glass-bg);
  border-color: var(--fy-border-active);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.06);
}

.clipboard-item.pinned {
  border-top: 2px solid var(--fy-warning);
}

.clipboard-item:hover {
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.08);
}

.item-header {
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 8px 10px 0;
  flex-shrink: 0;
}

.item-index {
  font-size: 10px;
  font-family: var(--fy-font-mono);
  color: var(--fy-text-muted);
  opacity: 0.8;
  transition: opacity 0.16s;
}

.clipboard-item:hover .item-index,
.clipboard-item.selected .item-index {
  opacity: 1;
  color: var(--fy-text-secondary);
}

.item-category {
  font-size: 10px;
  color: var(--fy-text-muted);
  opacity: 0.8;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  flex: 1;
  min-width: 0;
  transition: opacity 0.16s;
}

.clipboard-item:hover .item-category,
.clipboard-item.selected .item-category {
  opacity: 1;
}

.item-pinned-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--fy-warning);
  flex-shrink: 0;
}

/* 动作按钮组：底座 + 淡入上浮，让按钮群醒目且有点击感 */
.item-actions {
  display: flex;
  align-items: center;
  gap: 3px;
  flex-shrink: 0;
  padding: 3px;
  border-radius: 7px;
  background: var(--fy-bg-hover);
  opacity: 0;
  transition: opacity 0.14s ease, transform 0.14s ease;
  transform: translateY(1px);
}

.clipboard-item:hover .item-actions,
.clipboard-item.selected .item-actions {
  opacity: 1;
  transform: translateY(0);
}

/* 操作按钮：真 <button>，20 → 24px 热区；reset 掉原生按钮外观 */
.action-btn {
  width: 24px;
  height: 24px;
  padding: 0;
  box-sizing: border-box;
  appearance: none;
  border-radius: 4px;
  background: transparent;
  border: none;
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  color: var(--fy-text-muted);
  transition: all 0.1s ease;
}

.action-btn:focus-visible {
  outline: 2px solid var(--fy-accent);
  outline-offset: 1px;
  color: var(--fy-text-primary);
}

.action-btn:hover {
  background: var(--fy-bg-hover);
  color: var(--fy-text-primary);
}

.action-btn.active { color: var(--fy-warning); }

.action-delete:hover {
  color: var(--fy-danger);
  background: var(--fy-danger-bg);
}

.item-body {
  flex: 1;
  min-height: 0;
  padding: 6px 12px;
  font-size: var(--fy-text-sm);
  line-height: 1.55;
  color: var(--fy-text-secondary);
  white-space: pre-wrap;
  word-break: break-all;
  overflow-y: auto;
  overflow-x: hidden;
  scrollbar-width: none;
}
.item-body::-webkit-scrollbar { display: none; }

.item-snippet {
  margin: 0 12px 8px;
  padding: 6px 0 0;
  border-top: 1px solid var(--fy-border-light);
  font-size: 10px;
  line-height: 1.4;
  color: var(--fy-text-accent);
  white-space: pre-wrap;
  word-break: break-all;
  max-height: 40px;
  overflow: hidden;
  flex-shrink: 0;
}

.snippet-hit {
  background: var(--fy-bg-active);
  color: var(--fy-text-primary);
  border-radius: 2px;
  padding: 0 2px;
}

.load-more-bar {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 8px 0;
  flex-shrink: 0;
  color: var(--fy-text-muted);
  font-size: var(--fy-text-sm);
  border-top: 1px solid var(--fy-border-light);
  cursor: pointer;
}
.load-more-text { font-size: 12px; }
.load-more-text:hover { color: var(--fy-accent); }

.sortable-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
  gap: 12px;
  padding: 12px;
  overflow-y: auto;
  flex: 1;
}

.sortable-item {
  position: relative !important;
  transform: none !important;
  opacity: 1 !important;
  z-index: auto !important;
  cursor: grab;
}

.sortable-item:active {
  cursor: grabbing;
}

.sortable-ghost {
  opacity: 0.4;
  background: var(--fy-accent-bg) !important;
  border: 2px dashed var(--fy-accent) !important;
}

.sortable-chosen {
  opacity: 1 !important;
  transform: scale(1.05);
  box-shadow: var(--fy-shadow);
  z-index: 10;
  border-color: var(--fy-accent) !important;
}

.sortable-drag {
  opacity: 0.3;
}

.sortable-fallback {
  opacity: 0.95 !important;
  background: var(--fy-bg-primary) !important;
  border: 2px solid var(--fy-accent) !important;
  border-radius: var(--fy-radius-md);
  box-shadow: var(--fy-shadow-lg);
  cursor: grabbing !important;
  pointer-events: none;
  position: fixed !important;
  z-index: 9999 !important;
  overflow: hidden;
}
</style>
