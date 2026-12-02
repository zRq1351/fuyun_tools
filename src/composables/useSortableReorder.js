import {nextTick, watch} from 'vue'
import Sortable from 'sortablejs'

/**
 * 列表拖拽排序（SortableJS）封装。
 *
 * 两个剪贴板列表（文字 / 图片）的排序行为逐行相同，唯一差异是图片版开启了
 * 「拖到容器边缘自动滚动」（scroll / scrollSensitivity / scrollSpeed），
 * 通过 `sortable` 选项透传，其余配置集中在此处维护。
 *
 * @param {Object} options
 * @param {import('vue').Ref} options.listRef  排序容器元素
 * @param {Function} options.isActive          () => boolean，是否处于排序模式
 * @param {Function} options.getItemList       () => Array，当前展示顺序（重排后作为基准）
 * @param {Function} [options.onReorder]       (list) => void，拖拽结束后的新顺序
 * @param {Object} [options.sortable]          追加/覆盖的 Sortable 选项
 */
export function useSortableReorder({listRef, isActive, getItemList, onReorder, sortable = {}}) {
    let instance = null

    const initSortable = () => {
        if (!listRef.value || instance) return
        instance = Sortable.create(listRef.value, {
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
            ...sortable,
            // 浮层（.sortable-fallback）跟随鼠标：Sortable 的 forceFallback 模式下不会自动居中
            onStart: () => {
                setTimeout(() => {
                    const el = document.querySelector('.sortable-fallback')
                    if (!el) return
                    const move = (e) => {
                        el.style.left = (e.clientX - el.offsetWidth / 2) + 'px'
                        el.style.top = (e.clientY - el.offsetHeight / 2) + 'px'
                    }
                    document.addEventListener('mousemove', move)
                    document.addEventListener('mouseup', function up() {
                        document.removeEventListener('mousemove', move)
                        document.removeEventListener('mouseup', up)
                    })
                }, 50)
            },
            onEnd: (evt) => {
                if (evt.oldIndex === evt.newIndex) return
                const list = [...getItemList()]
                const [moved] = list.splice(evt.oldIndex, 1)
                list.splice(evt.newIndex, 0, moved)
                if (typeof onReorder === 'function') {
                    onReorder(list)
                }
            },
        })
    }

    const destroySortable = () => {
        if (instance) {
            instance.destroy()
            instance = null
        }
    }

    // 进入排序模式时初始化；退出时销毁（DOM 在 nextTick 后才是最终的）
    watch(isActive, async (active) => {
        if (active) {
            await nextTick()
            initSortable()
        } else {
            destroySortable()
        }
    })

    return {initSortable, destroySortable}
}
