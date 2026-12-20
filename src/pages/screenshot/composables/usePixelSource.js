//! usePixelSource — 截图像素源与取样域 composable。
//! 职责：无污染像素源（canvas/bitmap/blob）的加载与重建、马赛克绘制、取色取样。
//! 4 个像素源由裸 let 转为 ref 自持有；跨域依赖（快照重置、画布初始化、视图变换）通过 deps 注入。
//! 逻辑从 App.vue 原样迁移。

import {nextTick, ref} from 'vue'
import {computeMosaicBlockParams} from '../../../utils/screenshotAnnotation'

export function usePixelSource(deps) {
    const {
        canvas,
        isCaptureReady,
        screenshotSrc,
        screenshotImg,
        pickerMagnifierCanvasRef,
        initCanvas,
        resetAnnotationStateForNewImage,
        dpr,
        longshotResultActive,
        getLongshotImageViewportRect,
        sceneToImagePoint
    } = deps

    const screenshotPixelCanvas = ref(null)
    const screenshotPixelCtx = ref(null)
    const screenshotBitmap = ref(null)
    const screenshotPixelBlobLoadPromise = ref(null)

    function isPixelCtxReadable() {
      if (!screenshotPixelCtx.value || !screenshotPixelCanvas.value) return false
      try {
        screenshotPixelCtx.value.getImageData(0, 0, 1, 1)
        return true
      } catch (_) {
        return false
      }
    }

    function readCleanPixelRegion(sx, sy, sw, sh) {
      if (sw <= 0 || sh <= 0) return null
      if (isPixelCtxReadable()) {
        try {
          return screenshotPixelCtx.value.getImageData(sx, sy, sw, sh)
        } catch (_) {
          /* fallthrough */
        }
      }
      if (screenshotBitmap.value) {
        try {
          const tmp = document.createElement('canvas')
          tmp.width = screenshotBitmap.value.width
          tmp.height = screenshotBitmap.value.height
          const tctx = tmp.getContext('2d')
          if (!tctx) return null
          tctx.drawImage(screenshotBitmap.value, 0, 0)
          return tctx.getImageData(sx, sy, sw, sh)
        } catch (err) {
          console.warn('从 bitmap 读取像素失败:', err)
        }
      }
      // 触发一次异步重建，后续笔触可恢复真彩色马赛克
      const src = screenshotSrc.value
      if (src && !screenshotPixelBlobLoadPromise.value) {
        loadScreenshotPixelFromBlob(src, {reset: false}).catch(() => {})
      }
      return null
    }

    async function loadScreenshotPixelFromBlob(src, {reset = true} = {}) {
      if (screenshotPixelBlobLoadPromise.value) {
        return screenshotPixelBlobLoadPromise.value
      }
      screenshotPixelBlobLoadPromise.value = (async () => {
        try {
          const resp = await fetch(src)
          const blob = await resp.blob()
          const bitmap = await createImageBitmap(blob)
          if (screenshotBitmap.value) {
            try {
              screenshotBitmap.value.close()
            } catch (_) {
              /* ignore */
            }
          }
          screenshotBitmap.value = bitmap
          screenshotPixelCanvas.value = document.createElement('canvas')
          screenshotPixelCanvas.value.width = bitmap.width
          screenshotPixelCanvas.value.height = bitmap.height
          screenshotPixelCtx.value = screenshotPixelCanvas.value.getContext('2d')
          if (screenshotPixelCtx.value) {
            screenshotPixelCtx.value.drawImage(bitmap, 0, 0)
          }
          if (reset) {
            resetAnnotationStateForNewImage()
            nextTick(() => {
              initCanvas()
              isCaptureReady.value = Boolean(
                  canvas.value && canvas.value.width > 0 && canvas.value.height > 0
              )
            })
          }
        } catch (e) {
          console.error('通过 blob 加载截图像素失败:', e)
          if (reset) {
            isCaptureReady.value = false
          }
        } finally {
          screenshotPixelBlobLoadPromise.value = null
        }
      })()
      return screenshotPixelBlobLoadPromise.value
    }

    function loadImageFromSrc(src) {
      isCaptureReady.value = false
      screenshotSrc.value = src
      const img = new Image()
      // 避免跨域 canvas taint（Tauri asset:// 与 app:// 不同源）
      // asset.localhost 不支持 CORS，跳过 crossOrigin 设置
      if (src.startsWith('http') && !src.includes('asset.localhost')) {
        img.crossOrigin = 'anonymous'
      }
      img.onload = () => {
        screenshotImg.value = img
        screenshotPixelCanvas.value = document.createElement('canvas')
        screenshotPixelCanvas.value.width = img.width
        screenshotPixelCanvas.value.height = img.height
        screenshotPixelCtx.value = screenshotPixelCanvas.value.getContext('2d')
        let pixelReadable = false
        if (screenshotPixelCtx.value) {
          try {
            screenshotPixelCtx.value.drawImage(img, 0, 0)
            // drawImage 对 asset:// 通常不抛错，但会 taint；必须用 getImageData 探测
            screenshotPixelCtx.value.getImageData(0, 0, 1, 1)
            pixelReadable = true
          } catch (_) {
            pixelReadable = false
          }
        }
        try {
          resetAnnotationStateForNewImage()
        } catch (e) {
          console.error('重置标注状态失败:', e)
        }
        nextTick(() => {
          initCanvas()
          isCaptureReady.value = Boolean(canvas.value && canvas.value.width > 0 && canvas.value.height > 0)
        })
        if (!pixelReadable) {
          // 异步重建无污染像素源，不阻塞预览显示
          loadScreenshotPixelFromBlob(src, {reset: false}).catch((e) => {
            console.error('重建截图像素源失败:', e)
          })
        }
      }
      img.onerror = () => {
        console.error('截图源图加载失败, src:', (src || '').substring(0, 100))
        isCaptureReady.value = false
      }
      img.src = src
    }

    function getMergedPixelColorAt(px, py) {
      const drawCanvas = canvas.value
      if (!drawCanvas || !drawCanvas.width || !drawCanvas.height) return null
      const pixelCanvas = screenshotPixelCanvas.value
      if (!pixelCanvas) return null
      if (px < 0 || py < 0 || px >= pixelCanvas.width || py >= pixelCanvas.height) return null
      let baseData = null
      try {
        if (screenshotPixelCtx.value && isPixelCtxReadable()) {
          baseData = screenshotPixelCtx.value.getImageData(px, py, 1, 1).data
        } else if (screenshotBitmap.value) {
          const tmp = document.createElement('canvas')
          tmp.width = 1
          tmp.height = 1
          const tctx = tmp.getContext('2d')
          if (tctx) {
            tctx.drawImage(screenshotBitmap.value, px, py, 1, 1, 0, 0, 1, 1)
            baseData = tctx.getImageData(0, 0, 1, 1).data
          }
        }
      } catch (_) {
        baseData = null
      }
      if (!baseData) return null
      const drawCtx = drawCanvas.getContext('2d')
      if (!drawCtx) return {r: baseData[0], g: baseData[1], b: baseData[2]}
      // 叠加层标注画布使用 CSS 像素分辨率，坐标需缩放
      const cpx = Math.round(px / dpr)
      const cpy = Math.round(py / dpr)
      if (cpx < 0 || cpy < 0 || cpx >= drawCanvas.width || cpy >= drawCanvas.height) {
        return {r: baseData[0], g: baseData[1], b: baseData[2]}
      }
      const oldTransform = drawCtx.getTransform()
      drawCtx.resetTransform()
      let overlayData = null
      try {
        overlayData = drawCtx.getImageData(cpx, cpy, 1, 1).data
      } catch (_) {
        // keep null on tainted/failure
      }
      drawCtx.setTransform(oldTransform)
      if (overlayData && overlayData[3] > 0) {
        return {r: overlayData[0], g: overlayData[1], b: overlayData[2]}
      }
      return {r: baseData[0], g: baseData[1], b: baseData[2]}
    }

    function renderPickerMagnifier(px, py) {
      if (!pickerMagnifierCanvasRef.value || !canvas.value || !screenshotPixelCtx.value) return
      const magnifierCanvas = pickerMagnifierCanvasRef.value
      const magnifierCtx = magnifierCanvas.getContext('2d')
      if (!magnifierCtx) return
      const sampleSize = 11
      const zoom = 12
      const half = Math.floor(sampleSize / 2)
      magnifierCanvas.width = sampleSize * zoom
      magnifierCanvas.height = sampleSize * zoom
      magnifierCtx.clearRect(0, 0, magnifierCanvas.width, magnifierCanvas.height)
      for (let row = 0; row < sampleSize; row++) {
        for (let col = 0; col < sampleSize; col++) {
          const sx = px + col - half
          const sy = py + row - half
          const color = getMergedPixelColorAt(sx, sy)
          const fill = color ? `rgb(${color.r}, ${color.g}, ${color.b})` : 'rgba(0,0,0,0.2)'
          magnifierCtx.fillStyle = fill
          magnifierCtx.fillRect(col * zoom, row * zoom, zoom, zoom)
        }
      }
      magnifierCtx.strokeStyle = 'rgba(255,255,255,0.35)'
      magnifierCtx.lineWidth = 1
      for (let i = 0; i <= sampleSize; i++) {
        const p = i * zoom
        magnifierCtx.beginPath()
        magnifierCtx.moveTo(p, 0)
        magnifierCtx.lineTo(p, magnifierCanvas.height)
        magnifierCtx.stroke()
        magnifierCtx.beginPath()
        magnifierCtx.moveTo(0, p)
        magnifierCtx.lineTo(magnifierCanvas.width, p)
        magnifierCtx.stroke()
      }
      magnifierCtx.strokeStyle = '#00aaff'
      magnifierCtx.lineWidth = 2
      magnifierCtx.strokeRect(half * zoom + 1, half * zoom + 1, zoom - 2, zoom - 2)
    }

    function applyMosaicAtScenePoint(ctx, x, y, strokeWidth) {
      // 与后端 apply_mosaic_at_image_point 同一算法，保证编辑器预览与导出一致：
      // center = scene * dpr（全图像素坐标）；size = stroke*3*dpr；block = 6*dpr；块内取左上角采样色
      const sourceCanvas = screenshotPixelCanvas.value
      const sourceImg = screenshotImg.value
      if (!sourceCanvas && !sourceImg) return

      const stroke = Math.max(1, Number(strokeWidth) || 8)
      let scale
      let sceneX
      let sceneY
      let srcW
      let srcH

      if (longshotResultActive.value) {
        const imgW = sourceCanvas
            ? sourceCanvas.width
            : (sourceImg.naturalWidth || sourceImg.width || 1)
        const imgH = sourceCanvas
            ? sourceCanvas.height
            : (sourceImg.naturalHeight || sourceImg.height || 1)
        const view = getLongshotImageViewportRect(Math.max(1, imgW), Math.max(1, imgH))
        const imagePoint = sceneToImagePoint(x, y, view)
        scale = 1 / Math.max(0.0001, view.fit)
        sceneX = imagePoint.x
        sceneY = imagePoint.y
        srcW = imgW
        srcH = imgH
      } else {
        srcW = sourceCanvas
            ? sourceCanvas.width
            : (sourceImg.naturalWidth || sourceImg.width || 1)
        srcH = sourceCanvas
            ? sourceCanvas.height
            : (sourceImg.naturalHeight || sourceImg.height || 1)
        scale = dpr
        sceneX = x * dpr
        sceneY = y * dpr
      }

      const mosaicParams = computeMosaicBlockParams({
        stroke,
        scale,
        centerX: sceneX,
        centerY: sceneY,
        srcW,
        srcH
      })
      const {size, blockSize, half, centerX, centerY, regionX, regionY, regionW, regionH} = mosaicParams
      const out = document.createElement('canvas')
      out.width = size
      out.height = size
      const outCtx = out.getContext('2d')
      if (!outCtx) return
      const imgData = outCtx.createImageData(size, size)
      const data = imgData.data

      // 必须用无 taint 的像素源；否则预览全灰，导出（后端读文件）却是真马赛克
      const region = readCleanPixelRegion(regionX, regionY, regionW, regionH)

      const sampleAt = (imgX, imgY) => {
        const cx = Math.min(Math.max(imgX, 0), Math.max(0, srcW - 1))
        const cy = Math.min(Math.max(imgY, 0), Math.max(0, srcH - 1))
        if (!region) return [107, 107, 107]
        const lx = cx - regionX
        const ly = cy - regionY
        if (lx < 0 || ly < 0 || lx >= region.width || ly >= region.height) {
          return [107, 107, 107]
        }
        const idx = (ly * region.width + lx) * 4
        return [region.data[idx], region.data[idx + 1], region.data[idx + 2]]
      }

      for (let blockY = 0; blockY < size; blockY += blockSize) {
        for (let blockX = 0; blockX < size; blockX += blockSize) {
          const srcX = centerX - half + blockX
          const srcY = centerY - half + blockY
          const [r, g, b] = sampleAt(srcX, srcY)
          for (let by = 0; by < blockSize; by++) {
            for (let bx = 0; bx < blockSize; bx++) {
              const dx = blockX + bx
              const dy = blockY + by
              if (dx >= size || dy >= size) continue
              const idx = (dy * size + dx) * 4
              data[idx] = r
              data[idx + 1] = g
              data[idx + 2] = b
              data[idx + 3] = 255
            }
          }
        }
      }
      outCtx.putImageData(imgData, 0, 0)

      // 预览绘制：物理尺寸 size 对应 CSS size/dpr（长截图为 scene 单位）
      const drawCss = longshotResultActive.value ? size : size / dpr
      const oldSmoothing = ctx.imageSmoothingEnabled
      ctx.imageSmoothingEnabled = false
      try {
        ctx.drawImage(out, x - drawCss / 2, y - drawCss / 2, drawCss, drawCss)
      } catch (err) {
        console.warn('马赛克绘制失败:', err)
      }
      ctx.imageSmoothingEnabled = oldSmoothing
    }
    return {
        screenshotPixelCanvas,
        screenshotPixelCtx,
        screenshotBitmap,
        screenshotPixelBlobLoadPromise,
        isPixelCtxReadable,
        readCleanPixelRegion,
        loadScreenshotPixelFromBlob,
        loadImageFromSrc,
        getMergedPixelColorAt,
        renderPickerMagnifier,
        applyMosaicAtScenePoint
    }
}
