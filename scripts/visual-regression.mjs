#!/usr/bin/env node
/**
 * 视觉回归：对关键页面截图并与基线做像素比对。
 *
 * 用法（仓库根目录）：
 *   node scripts/visual-regression.mjs            # 与基线比对，有差异则退出码 1
 *   node scripts/visual-regression.mjs --update   # 重新生成基线
 *   node scripts/visual-regression.mjs --filter=clipboard
 *   node scripts/visual-regression.mjs --list
 *
 * 依赖：Node 22+（内置 WebSocket）、本机 Edge / Chrome。
 * 不需要 npm 依赖——像素比对在浏览器里用 canvas 完成。
 */
import {spawn} from 'node:child_process'
import {createServer} from 'node:http'
import {readFile, writeFile, mkdir, rm, stat} from 'node:fs/promises'
import {existsSync} from 'node:fs'
import {extname, join, resolve} from 'node:path'
import {tmpdir} from 'node:os'

const ROOT = resolve(import.meta.dirname, '..')
const DIST = join(ROOT, 'src', 'dist')
const BASELINE_DIR = join(ROOT, 'tests', 'visual', 'baselines')
const DIFF_DIR = join(ROOT, '.workbuddy', 'tmp', 'visual-diff')

const CASES = [
  {name: 'settings-dark', page: 'settings', theme: 'dark', width: 1160, height: 780},
  {name: 'settings-light', page: 'settings', theme: 'light', width: 1160, height: 780},
  {name: 'clipboard-dark', page: 'clipboard', theme: 'dark', width: 900, height: 620},
  {name: 'clipboard-light', page: 'clipboard', theme: 'light', width: 900, height: 620},
  {name: 'image-clipboard-dark', page: 'image_clipboard', theme: 'dark', width: 900, height: 620},
  {name: 'launcher-dark', page: 'launcher', theme: 'dark', width: 640, height: 620},
  {name: 'document-manager-dark', page: 'document_manager', theme: 'dark', width: 1000, height: 640, closeDialog: true},
  {name: 'mirror-dark', page: 'mirror', theme: 'dark', width: 900, height: 620}
]

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.woff2': 'font/woff2',
  '.ttf': 'font/ttf',
  '.ico': 'image/x-icon',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg'
}

const args = process.argv.slice(2)
const UPDATE = args.includes('--update')
const LIST = args.includes('--list')
const filterArg = args.find((a) => a.startsWith('--filter='))
const FILTER = filterArg ? filterArg.slice('--filter='.length) : null
const baselineArg = args.find((a) => a.startsWith('--baseline-dir='))
// 便于对比不同分支/临时目录的基线（调试用），默认 tests/visual/baselines
const BASELINE_ROOT = baselineArg ? resolve(ROOT, baselineArg.slice('--baseline-dir='.length)) : BASELINE_DIR

function log(msg) {
  process.stdout.write(`${msg}\n`)
}

function findBrowser() {
  const candidates = [
    process.env.MSEDGE_PATH,
    'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Microsoft/Edge/Application/msedge.exe',
    'C:/Program Files/Google/Chrome/Application/chrome.exe',
    'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe'
  ].filter(Boolean)
  for (const candidate of candidates) {
    if (existsSync(candidate)) return candidate
  }
  return null
}

async function ensureDist() {
  if (existsSync(join(DIST, 'settings.html'))) return
  log('· src/dist 不存在，先执行 vite build …')
  await run('npm', ['run', 'build'], {cwd: join(ROOT, 'src')})
}

function run(command, argv, opts = {}) {
  return new Promise((resolvePromise, reject) => {
    const child = spawn(command, argv, {stdio: 'inherit', shell: process.platform === 'win32', ...opts})
    child.on('exit', (code) => (code === 0 ? resolvePromise() : reject(new Error(`${command} exited ${code}`))))
    child.on('error', reject)
  })
}

function startServer(root) {
  const server = createServer(async (req, res) => {
    try {
      const urlPath = decodeURIComponent((req.url || '/').split('?')[0])
      let filePath = join(root, urlPath === '/' ? '/index.html' : urlPath)
      if (!filePath.startsWith(root)) {
        res.writeHead(403).end()
        return
      }
      if (!existsSync(filePath)) {
        res.writeHead(404).end('not found')
        return
      }
      const info = await stat(filePath)
      if (info.isDirectory()) filePath = join(filePath, 'index.html')
      const body = await readFile(filePath)
      res.writeHead(200, {
        'Content-Type': MIME[extname(filePath).toLowerCase()] || 'application/octet-stream',
        'Cache-Control': 'no-store'
      })
      res.end(body)
    } catch (error) {
      res.writeHead(500).end(String(error))
    }
  })
  return new Promise((resolvePromise) => {
    server.listen(0, '127.0.0.1', () => resolvePromise({server, port: server.address().port}))
  })
}

async function connectCDP(port) {
  const deadline = Date.now() + 15000
  while (Date.now() < deadline) {
    try {
      const targets = await (await fetch(`http://127.0.0.1:${port}/json`)).json()
      const page = targets.find((t) => t.type === 'page')
      if (page) {
        const ws = new WebSocket(page.webSocketDebuggerUrl)
        const pending = new Map()
        let seq = 0
        ws.addEventListener('message', (event) => {
          const msg = JSON.parse(event.data)
          if (msg.id && pending.has(msg.id)) {
            pending.get(msg.id)(msg)
            pending.delete(msg.id)
          }
        })
        await new Promise((res, rej) => {
          ws.addEventListener('open', res, {once: true})
          ws.addEventListener('error', rej, {once: true})
        })
        const send = (method, params = {}) =>
          new Promise((res) => {
            const id = ++seq
            pending.set(id, res)
            ws.send(JSON.stringify({id, method, params}))
          })
        const evaluate = async (expression) => {
          const out = await send('Runtime.evaluate', {expression, returnByValue: true, awaitPromise: true})
          return out.result?.result?.value
        }
        return {ws, send, evaluate}
      }
    } catch {
      /* browser not ready yet */
    }
    await sleep(250)
  }
  throw new Error('无法连接到浏览器调试端口')
}

const sleep = (ms) => new Promise((r) => setTimeout(r, ms))

const FREEZE_CSS = `
  *, *::before, *::after {
    transition: none !important;
    animation: none !important;
    caret-color: transparent !important;
  }
  html { scrollbar-width: none; }
  ::-webkit-scrollbar { display: none !important; }
`

async function preparePage(cdp, url, theme, width, height) {
  await cdp.send('Emulation.setDeviceMetricsOverride', {width, height, deviceScaleFactor: 1, mobile: false})
  await cdp.send('Page.navigate', {url})
  await sleep(3200)
  await cdp.evaluate(`document.documentElement.className = '${theme}'; document.documentElement.setAttribute('data-theme', '${theme}'); true`)
  await cdp.evaluate(`(() => {
    const style = document.createElement('style')
    style.textContent = ${JSON.stringify(FREEZE_CSS)}
    document.head.appendChild(style)
    window.scrollTo(0, 0)
    document.fonts?.ready
    return true
  })()`)
  await sleep(900)
}

async function capture(cdp) {
  const shot = await cdp.send('Page.captureScreenshot', {format: 'png', captureBeyondViewport: false})
  return shot.result.data
}

/** 在浏览器里比较两张 PNG，返回差异比例；mode=baseline 时生成差异图 */
async function compareInPage(cdp, beforeB64, afterB64, withDiffImage) {
  const expression = `(async () => {
    const load = (b64) => new Promise((resolve, reject) => {
      const img = new Image()
      img.onload = () => resolve(img)
      img.onerror = reject
      img.src = 'data:image/png;base64,' + b64
    })
    const [a, b] = await Promise.all([load(${JSON.stringify(beforeB64)}), load(${JSON.stringify(afterB64)})])
    if (a.width !== b.width || a.height !== b.height) {
      return {sizeMismatch: true, widthA: a.width, heightA: a.height, widthB: b.width, heightB: b.height}
    }
    const canvas = document.createElement('canvas')
    canvas.width = a.width
    canvas.height = a.height
    const ctx = canvas.getContext('2d', {willReadFrequently: true})
    ctx.drawImage(a, 0, 0)
    const dataA = ctx.getImageData(0, 0, a.width, a.height)
    ctx.clearRect(0, 0, a.width, a.height)
    ctx.drawImage(b, 0, 0)
    const dataB = ctx.getImageData(0, 0, a.width, a.height)
    const diff = ctx.createImageData(a.width, a.height)
    let changed = 0
    const tolerance = 12
    for (let i = 0; i < dataA.data.length; i += 4) {
      const dr = Math.abs(dataA.data[i] - dataB.data[i])
      const dg = Math.abs(dataA.data[i + 1] - dataB.data[i + 1])
      const db = Math.abs(dataA.data[i + 2] - dataB.data[i + 2])
      const da = Math.abs(dataA.data[i + 3] - dataB.data[i + 3])
      const isDiff = dr > tolerance || dg > tolerance || db > tolerance || da > tolerance
      if (isDiff) {
        changed += 1
        diff.data[i] = 255
        diff.data[i + 1] = 60
        diff.data[i + 2] = 60
        diff.data[i + 3] = 255
      } else {
        diff.data[i] = dataB.data[i]
        diff.data[i + 1] = dataB.data[i + 1]
        diff.data[i + 2] = dataB.data[i + 2]
        diff.data[i + 3] = 60
      }
    }
    let dataUrl = null
    if (${withDiffImage ? 'true' : 'false'} && changed > 0) {
      ctx.putImageData(diff, 0, 0)
      dataUrl = canvas.toDataURL('image/png')
    }
    return {changed, total: a.width * a.height, ratio: changed / (a.width * a.height), dataUrl}
  })()`
  return cdp.evaluate(expression)
}

async function main() {
  const cases = CASES.filter((c) => !FILTER || c.name.includes(FILTER))
  if (LIST) {
    for (const c of cases) log(`${c.name}  ${c.width}x${c.height}  (${c.page}.html, ${c.theme})`)
    return
  }
  if (cases.length === 0) {
    log(`没有匹配 --filter=${FILTER} 的用例`)
    process.exit(2)
  }

  const browserPath = findBrowser()
  if (!browserPath) {
    log('找不到 Edge/Chrome，可通过 MSEDGE_PATH 指定可执行文件路径')
    process.exit(2)
  }

  await ensureDist()
  if (UPDATE) await mkdir(BASELINE_ROOT, {recursive: true})
  await rm(DIFF_DIR, {recursive: true, force: true})
  await mkdir(DIFF_DIR, {recursive: true})

  const {server, port} = await startServer(DIST)
  const profileDir = join(tmpdir(), `fy-visual-${Date.now()}`)
  const profileArgs = [`--user-data-dir=${profileDir}`, '--headless=new', '--disable-gpu', '--hide-scrollbars', '--force-device-scale-factor=1']
  let browserPort = 9600 + Math.floor(Math.random() * 300)

  let child
  let cdp
  const results = []
  try {
    const launch = (debugPort) => spawn(browserPath, [...profileArgs, `--remote-debugging-port=${debugPort}`, 'about:blank'], {stdio: 'ignore'})
    child = launch(browserPort)
    try {
      cdp = await connectCDP(browserPort)
    } catch {
      child.kill()
      browserPort += 1
      child = launch(browserPort)
      cdp = await connectCDP(browserPort)
    }
    await cdp.send('Runtime.enable')
    await cdp.send('Page.enable')

    for (const testCase of cases) {
      const url = `http://127.0.0.1:${port}/${testCase.page}.html`
      await preparePage(cdp, url, testCase.theme, testCase.width, testCase.height)
      if (testCase.closeDialog) {
        await cdp.evaluate(`document.querySelector('.el-dialog__headerbtn')?.click(); true`)
        await sleep(500)
      }
      const shotB64 = await capture(cdp)
      const baselinePath = join(BASELINE_ROOT, `${testCase.name}.png`)

      if (UPDATE) {
        await writeFile(baselinePath, Buffer.from(shotB64, 'base64'))
        results.push({name: testCase.name, status: 'baseline-written'})
        continue
      }
      if (!existsSync(baselinePath)) {
        results.push({name: testCase.name, status: 'no-baseline'})
        continue
      }

      const baselineB64 = (await readFile(baselinePath)).toString('base64')
      const diff = await compareInPage(cdp, baselineB64, shotB64, true)
      if (diff?.sizeMismatch) {
        results.push({name: testCase.name, status: 'size-mismatch', detail: `${diff.widthA}x${diff.heightA} → ${diff.widthB}x${diff.heightB}`})
        continue
      }
      const ratio = diff?.ratio ?? 0
      const pass = ratio <= 0.001
      if (!pass) {
        const diffPath = join(DIFF_DIR, `${testCase.name}.diff.png`)
        if (diff.dataUrl) {
          await writeFile(diffPath, Buffer.from(diff.dataUrl.split(',')[1], 'base64'))
        }
        await writeFile(join(DIFF_DIR, `${testCase.name}.actual.png`), Buffer.from(shotB64, 'base64'))
        results.push({name: testCase.name, status: 'diff', detail: `${(ratio * 100).toFixed(3)}% (${diff.changed}px)`})
      } else {
        results.push({name: testCase.name, status: 'pass', detail: ratio === 0 ? 'identical' : `${(ratio * 100).toFixed(3)}%`})
      }
    }
  } finally {
    try {
      cdp?.ws.close()
    } catch {}
    try {
      child?.kill()
    } catch {}
    await rm(profileDir, {recursive: true, force: true}).catch(() => {})
    server.close()
  }

  log('')
  let failed = 0
  for (const r of results) {
    if (r.status === 'pass' || r.status === 'baseline-written') {
      log(`  ✓ ${r.name}${r.detail ? `  ${r.detail}` : ''}`)
    } else if (r.status === 'no-baseline') {
      log(`  ○ ${r.name}  缺少基线（首次使用请先跑 node scripts/visual-regression.mjs --update）`)
      failed += 1
    } else if (r.status === 'size-mismatch') {
      log(`  ✗ ${r.name}  尺寸变化 ${r.detail}`)
      failed += 1
    } else {
      log(`  ✗ ${r.name}  ${r.detail}`)
      failed += 1
    }
  }
  if (UPDATE) {
    log(`\n基线已写入 ${BASELINE_ROOT}`)
    return
  }
  if (failed > 0) {
    log(`\n${failed} 个用例未通过；差异图见 ${DIFF_DIR}`)
    process.exit(1)
  }
  log('\n全部通过')
}

main().catch((error) => {
  console.error(error)
  process.exit(2)
})
