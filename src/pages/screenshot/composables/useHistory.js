//! useHistory — 历史记录与撤销/重做域 composable。
//! 职责：快照栈（history/historyIndex）、重放命令日志（overlayCommandLog/vectorCommandLog）、
//! 落盘/撤销/重做/脏标记。逻辑从 App.vue 原样迁移，仅把裸 let 日志转 ref。
//! 跨域依赖（canvas、条目克隆函数、条目列表、像素马赛克绘制）通过 deps 注入。

import {ref} from 'vue'

export function useHistory(deps) {
    const {
        canvas,
        cloneTextItem,
        cloneShapeItem,
        textItems,
        shapeItems,
        applyMosaicAtScenePoint
    } = deps

    const history = ref([])
    const historyIndex = ref(-1)
    const overlayDirty = ref(false)
    const overlayCommandLog = ref([])
    const vectorCommandLog = ref([])

    function detectOverlayDirty(overlayCommandCount, vectorCommandCount) {
      return Number(overlayCommandCount) > 0 || Number(vectorCommandCount) > 0
    }

    function truncateFutureHistoryForMutation() {
      if (historyIndex.value < history.value.length - 1) {
        const currentSnapshot = history.value[historyIndex.value]
        const keepOverlayCommandCount = currentSnapshot?.overlayCommandCount ?? 0
        const keepVectorCommandCount = currentSnapshot?.vectorCommandCount ?? 0
        overlayCommandLog.value = overlayCommandLog.value.slice(0, keepOverlayCommandCount)
        vectorCommandLog.value = vectorCommandLog.value.slice(0, keepVectorCommandCount)
        history.value = history.value.slice(0, historyIndex.value + 1)
      }
    }

    function pruneHistoryWindowIfNeeded() {
      if (history.value.length <= 50) return
      history.value.shift()
      historyIndex.value = Math.max(0, historyIndex.value - 1)
      const keepOverlayFrom = history.value[0]?.overlayCommandCount ?? 0
      const keepVectorFrom = history.value[0]?.vectorCommandCount ?? 0
      if (keepOverlayFrom > 0) {
        overlayCommandLog.value = overlayCommandLog.value.slice(keepOverlayFrom)
      }
      if (keepVectorFrom > 0) {
        vectorCommandLog.value = vectorCommandLog.value.slice(keepVectorFrom)
      }
      if (keepOverlayFrom > 0 || keepVectorFrom > 0) {
        history.value = history.value.map((entry) => ({
          ...entry,
          overlayCommandCount: Math.max(0, entry.overlayCommandCount - keepOverlayFrom),
          vectorCommandCount: Math.max(0, (entry.vectorCommandCount || 0) - keepVectorFrom)
        }))
      }
    }

    function appendVectorUpsertCommand(target, item) {
      if (!item) return
      truncateFutureHistoryForMutation()
      vectorCommandLog.value.push({
        target,
        op: 'upsert',
        item: target === 'text' ? cloneTextItem(item) : cloneShapeItem(item)
      })
    }

    function appendVectorDeleteCommand(target, itemId) {
      if (!itemId) return
      truncateFutureHistoryForMutation()
      vectorCommandLog.value.push({
        target,
        op: 'delete',
        itemId
      })
    }

    function clearOverlayCanvas(ctx) {
      const oldTransform = ctx.getTransform()
      ctx.resetTransform()
      ctx.clearRect(0, 0, canvas.value.width, canvas.value.height)
      ctx.setTransform(oldTransform)
    }

    function applyRasterCommand(ctx, command) {
      if (!command) return
      if (command.type === 'pen' || command.type === 'highlight') {
        if (!Array.isArray(command.points) || command.points.length < 2) return
        const opacity = command.type === 'highlight'
            ? (command.opacity != null ? Number(command.opacity) : 0.35)
            : 1
        ctx.globalAlpha = opacity
        ctx.strokeStyle = command.color
        ctx.lineWidth = command.lineWidth
        ctx.lineCap = 'round'
        ctx.lineJoin = 'round'
        ctx.beginPath()
        ctx.moveTo(command.points[0].x, command.points[0].y)
        for (let i = 1; i < command.points.length; i++) {
          const point = command.points[i]
          ctx.lineTo(point.x, point.y)
        }
        ctx.stroke()
        ctx.globalAlpha = 1
        return
      }
      if (command.type === 'mosaic') {
        if (!Array.isArray(command.points) || command.points.length < 1) return
        for (const point of command.points) {
          try {
            applyMosaicAtScenePoint(ctx, point.x, point.y, command.lineWidth)
          } catch (err) {
            console.warn('马赛克重放失败:', err)
          }
        }
      }
    }

    function replayOverlayCommands(commandCount) {
      if (!canvas.value) return
      const ctx = canvas.value.getContext('2d')
      if (!ctx) return
      clearOverlayCanvas(ctx)
      const limit = Math.max(0, Math.min(commandCount, overlayCommandLog.value.length))
      for (let i = 0; i < limit; i++) {
        applyRasterCommand(ctx, overlayCommandLog.value[i])
      }
    }

    function replayVectorCommands(commandCount) {
      const textMap = new Map()
      const shapeMap = new Map()
      const limit = Math.max(0, Math.min(commandCount, vectorCommandLog.value.length))
      for (let i = 0; i < limit; i++) {
        const command = vectorCommandLog.value[i]
        if (!command) continue
        if (command.target === 'text') {
          if (command.op === 'upsert' && command.item) {
            textMap.set(command.item.id, cloneTextItem(command.item))
          } else if (command.op === 'delete') {
            textMap.delete(command.itemId)
          }
          continue
        }
        if (command.target === 'shape') {
          if (command.op === 'upsert' && command.item) {
            shapeMap.set(command.item.id, cloneShapeItem(command.item))
          } else if (command.op === 'delete') {
            shapeMap.delete(command.itemId)
          }
        }
      }
      textItems.value = Array.from(textMap.values())
      shapeItems.value = Array.from(shapeMap.values())
    }

    function saveToHistory() {
      if (!canvas.value) return
      truncateFutureHistoryForMutation()
      const snapshotOverlayDirty = detectOverlayDirty(
          overlayCommandLog.value.length,
          vectorCommandLog.value.length
      )
      history.value.push({
        overlayCommandCount: overlayCommandLog.value.length,
        vectorCommandCount: vectorCommandLog.value.length,
        overlayDirty: snapshotOverlayDirty
      })
      overlayDirty.value = snapshotOverlayDirty
      historyIndex.value = history.value.length - 1
      pruneHistoryWindowIfNeeded()
    }

    function undo() {
      if (historyIndex.value > 0) {
        historyIndex.value--
        restoreFromHistory()
      }
    }

    function redo() {
      if (historyIndex.value < history.value.length - 1) {
        historyIndex.value++
        restoreFromHistory()
      }
    }

    function restoreFromHistory() {
      if (historyIndex.value < 0 || !history.value[historyIndex.value]) return
      const snapshot = history.value[historyIndex.value]
      replayOverlayCommands(snapshot.overlayCommandCount || 0)
      replayVectorCommands(snapshot.vectorCommandCount || 0)
      overlayDirty.value = snapshot.overlayDirty !== false
    }
    return {
        history,
        historyIndex,
        overlayDirty,
        overlayCommandLog,
        vectorCommandLog,
        detectOverlayDirty,
        truncateFutureHistoryForMutation,
        appendVectorUpsertCommand,
        appendVectorDeleteCommand,
        replayOverlayCommands,
        replayVectorCommands,
        saveToHistory,
        undo,
        redo,
        restoreFromHistory
    }
}
