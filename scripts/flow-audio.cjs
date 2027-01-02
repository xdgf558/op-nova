'use strict'
// Embedded in Station Cat. Only interact with the visible Flow tab in a separate Chrome profile.
const fs = require('node:fs')
const path = require('node:path')
const { setTimeout: delay } = require('node:timers/promises')
const music = 'https://www.flowmusic.app/'
const effects = 'https://flow.google.com/shared/tool/3bc30441-f559-4ab8-a1b7-6e7046613ad2'
const musicOrigins = ['https://flowmusic.google', 'https://flowmusic.app', 'https://www.flowmusic.app']

// Installed before page scripts run, including during a sign-in redirect.
function watchInteraction(origins) {
  if (window.top !== window || !origins.includes(location.origin)) return
  const manual = event => {
    if (!event.isTrusted || window.__scFlowClick || event.target?.id === 'station-cat-flow-note') return
    if (event.type === 'pointerdown' && !event.target.closest?.('form,[role=form],button,a,[role=button]')) return
    if (/^(sign in|log in|登录)/i.test(event.target.closest?.('button,a')?.innerText?.trim())) return
    window.__scFlowManual = true
    window.__scStopAutomaticActions()
  }
  for (const event of ['input','pointerdown','keydown','submit']) document.addEventListener(event,manual,true)
}

// A tool can open a project-specific URL after sign-in. It must not silently
// authorize an unrelated Flow tool or carry the brief to a different form.
function redirectNotice({url, english}) {
  if (!document.body || location.href !== url || document.querySelector('input[type=password]')) return
  const id = 'station-cat-flow-redirect'
  const old = document.getElementById(id)
  if (old?.dataset.page === location.pathname) return
  old?.remove()
  document.getElementById('station-cat-flow-note')?.remove()
  const button = document.createElement('button')
  button.id = id
  button.dataset.page = location.pathname
  button.style.cssText = 'position:fixed;right:16px;bottom:16px;z-index:2147483647;color:#151628;background:#c8fc36;border:none;border-radius:10px;padding:12px;font:14px system-ui'
  button.innerText = english ? 'Station Cat · Accept audio from this page' : 'Station Cat · 接收此页音频'
  button.onclick = async event => {
    if (!event.isTrusted || location.pathname !== button.dataset.page) return
    await window.__scAcceptPage(location.href)
    button.remove()
  }
  document.body.append(button)
}

// This function runs in the page. Check origin again here, after any login redirects.
function interact({ origins, startPath, request, state }) {
  if (!origins.includes(location.origin) || location.pathname !== startPath) return null
  const { english, effect, brief } = request
  const visible = el => el.getClientRects().length && getComputedStyle(el).visibility !== 'hidden' &&
    !el.closest('[hidden],[inert],[aria-hidden=true]')
  const label = el => (el.getAttribute('aria-label') || el.title || el.innerText || '').trim()
  const active = el => visible(el) && !el.disabled && el.getAttribute('aria-disabled') !== 'true'
  const buttons = root => [...root.querySelectorAll('button,[role=button]')].filter(active)
  if (buttons(document).some(el => /^(log in|sign in|sign up|登录|注册)( |$)/i.test(label(el)))) return null
  if (document.querySelector('input[type=password],input[autocomplete=one-time-code]')) return null
  document.getElementById('station-cat-flow-redirect')?.remove()

  // A user can finish the task in the same window if the provider changes its controls.
  if (!document.getElementById('station-cat-flow-note') && document.body) {
    const host = document.createElement('div')
    host.id = 'station-cat-flow-note'
    host.style.cssText = 'position:fixed;right:16px;top:12px;z-index:2147483647'
    const note = document.createElement('div')
    note.style.cssText = 'background:#151628;color:#faf7ff;border:1px solid #cbaaff;border-radius:12px;padding:10px 14px;max-width:320px;font:13px/1.55 system-ui'
    note.textContent = english
      ? 'Station Cat · If needed, submit your brief and download one audio file here. Close this window to cancel.'
      : 'Station Cat · 如需选择，请在此提交描述并下载一份音频，工作室将自动导入。关闭窗口可取消。'
    const copy = document.createElement('button')
    copy.style.cssText = 'background:#c8fc36;color:#151628;padding:4px 10px;border:0;border-radius:6px;margin:6px'
    copy.textContent = english ? 'Copy brief' : '复制描述'
    copy.onclick = async event => {
      if (!event.isTrusted) return
      await navigator.clipboard.writeText(brief)
      copy.textContent = english ? 'Copied' : '已复制'
    }
    const hide = document.createElement('button')
    hide.style.cssText = 'background:none;border:0;color:white'
    hide.textContent = english ? 'Hide' : '收起'
    hide.onclick = () => { note.hidden = true }
    note.append(document.createElement('br'), copy, hide)
    host.attachShadow({mode:'closed'}).append(note)
    document.body.append(host)
  }
  if (window.__scFlowManual || state.manual) return {manual:true}
  if ([...document.querySelectorAll('dialog[open],[role=dialog]')].some(visible)) return null
  // Include placeholders and old cards that have not loaded an audio element yet.
  const matches = () => [...document.querySelectorAll('article,[role=listitem],[data-prompt]')]
    .filter(el => el.dataset.prompt === brief || el.innerText.split('\n').some(line => line.trim() === brief))
  if (state.sent) {
    // A single playable card is not proof that another version isn't on its way.
    // Require the form's new request ID and an explicit final count. Otherwise the
    // user can choose a download in the same tab, regardless of the site's markup.
    const results = matches()
    if (results.length > 1) return {manual:true}
    if (!results.length) return null
    const item = results[0]
    if (!visible(item) || item.dataset.requestId !== state.requestId ||
        item.dataset.resultCount !== '1' || !/^(completed?|done|succeeded)$/.test(item.dataset.status) ||
        document.querySelector('[aria-busy=true],[role=progressbar]')) return null
    const tracks = item.querySelectorAll('audio')
    if (tracks.length !== 1 || !tracks[0].currentSrc || state.previous.includes(tracks[0].currentSrc)) return null
    if (!state.candidate) return {candidate:tracks[0].currentSrc}
    if (state.candidate !== tracks[0].currentSrc) return {manual:true}
    if (state.menu) {
      const menus = [...document.querySelectorAll('[role=menu]')].filter(visible)
      if (menus.length !== 1) return null
      const choices = [...menus[0].querySelectorAll('button,[role=menuitem]')].filter(el =>
        active(el) && /^(download|download audio|下载|下载音频)$/i.test(label(el)))
      if (choices.length !== 1) return null
      choices[0].click()
      return {clicked:true}
    }
    const links = [...item.querySelectorAll('a[download]')].filter(el =>
      visible(el) && /\.(wav|mp3|m4a|ogg)$/i.test(el.download) &&
      /^(https:|blob:)$/.test(el.protocol))
    if (links.length === 1) {
      links[0].click()
      return {clicked:true}
    }
    if (!effect && !links.length && ![...document.querySelectorAll('[role=menu]')].some(visible)) {
      const more = buttons(item).filter(el => /^(more|more options|更多|更多选项)$/i.test(label(el)))
      if (more.length === 1) {
        more[0].click()
        return {menu:true}
      }
    }
    return null
  }
  const composer = effect ? /\b(sound effects?|foley|sfx|ambien(?:t|ce))\b|拟音|音效|环境声/i
    : /\b(music|song|soundtrack|instrumental|score)\b|音乐|配乐|歌曲/i
  const inputs = [...document.querySelectorAll('textarea,[contenteditable=true]')].filter(el => {
    const hint = [el.placeholder,el.getAttribute('aria-label'),el.dataset.placeholder].join(' ')
    return active(el) && !el.readOnly && composer.test(hint)
      && !/feedback|support|report|help|contact|反馈|客服|报告|联系|帮助/i.test(hint)
  })
  if (inputs.length !== 1) return null
  const box = inputs[0]
  const form = box.closest('form') || box.closest('[role=form]')
  if (!form || form.querySelector('input[type=password]') ||
      /feedback|support|report|help|contact|反馈|客服|报告|联系|帮助/i.test(
        [form.getAttribute('action'), form.getAttribute('aria-label'), form.innerText].join(' '))) return null
  const send = buttons(form).filter(el =>
    /^(send|generate|generate music|generate song|create song|generate sound effects|发送|生成|生成音乐|生成歌曲|生成音效)$/i.test(label(el)))
  const current = (box.value ?? box.innerText).trim()
  if (!state.filled) {
    if (current) return {manual:true}
    if (box.tagName === 'TEXTAREA') {
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(box, brief)
    } else {
      box.textContent = brief
    }
    box.dispatchEvent(new InputEvent('input', {bubbles:true, inputType:'insertText', data:brief}))
    return {filled:true}
  }
  if (current !== brief) return {manual:true}
  if (send.length !== 1) return null
  const previous = [...document.querySelectorAll('audio')].flatMap(a => [a.currentSrc, a.src])
  const historical = matches().length > 0
  const priorId = form.dataset.requestId
  window.__scFlowClick = true
  try { send[0].click() } finally { window.__scFlowClick = false }
  const requestId = form.dataset.requestId
  if (historical || !requestId || requestId === priorId) return {manual:true}
  return {sent:true, previous, requestId}
}

async function receive(download, dir) {
  const ext = path.extname(download.suggestedFilename()).slice(1).toLowerCase()
  if (!['wav','mp3','ogg','m4a'].includes(ext)) {
    await download.cancel()
    return 'format'
  }
  const stream = await download.createReadStream()
  if (!stream) return 'failed'
  const file = await fs.promises.open(path.join(dir, 'result.' + ext), 'wx', 0o600)
  let size = 0
  try {
    for await (const chunk of stream) {
      size += chunk.length
      if (size > 64 * 1024 * 1024) return 'size'
      await file.writeFile(chunk)
    }
    return size ? ext : 'failed'
  } finally {
    await file.close()
  }
}

async function drive(page, request, dir, timeout = 14 * 60 * 1000, alive = () => true) {
  const origins = request.effect ? [new URL(effects).origin] : musicOrigins
  const startPath = new URL(request.effect ? effects : music).pathname
  let accepted
  const onTool = url => origins.includes(url.origin) && (url.pathname === startPath || url.href === accepted)
  const deadline = Date.now() + timeout
  let pending
  const state = {}
  const collect = download => {
    if (pending || page.isClosed() || !alive() || !onTool(new URL(page.url()))
        || !/^(https:|blob:https:)/i.test(download.url())) return
    pending = receive(download, dir).catch(() => 'failed')
  }
  await page.exposeBinding('__scStopAutomaticActions', () => {state.manual = true})
  await page.exposeBinding('__scAcceptPage', ({frame}, url) => {
    if (frame === page.mainFrame() && page.url() === url && origins.includes(new URL(url).origin)) {
      accepted = url
      state.manual = true
    }
  })
  page.on('framenavigated', frame => {if (frame === page.mainFrame()) accepted = undefined})
  await page.addInitScript(watchInteraction, origins)
  page.on('download', collect)
  try {
    try {
      await page.goto(request.effect ? effects : music, {waitUntil:'domcontentloaded', timeout:60000})
    } catch (error) {
      if (page.isClosed()) return 'closed'
      throw error
    }
    while (!pending && !page.isClosed() && Date.now() < deadline) {
      if (!alive()) return 'closed'
      const url = new URL(page.url())
      if (origins.includes(url.origin)) {
        try {
          if (!onTool(url)) {
            await page.evaluate(redirectNotice, {url:url.href,english:request.english})
          } else {
            if (state.clicked) state.manual = true
            const change = await page.evaluate(interact, {origins, startPath:url.pathname, request, state})
            if (change) Object.assign(state, change)
          }
        } catch {
          // Navigation may interrupt a click. Never replay an ambiguous submission.
          state.manual = true
        }
      }
      await delay(600)
    }
    return pending ? await pending : page.isClosed() ? 'closed' : 'expired'
  } finally {
    page.off('download', collect)
  }
}

async function main(root, owner) {
  const alive = () => {
    if (!Number.isSafeInteger(owner) || owner <= 1 || process.ppid !== owner) return false
    try { process.kill(owner,0); return true } catch { return false }
  }
  if (!alive()) return 'closed'
  const {chromium} = require(path.join(root, 'node_modules', 'playwright-core'))
  const request = JSON.parse(fs.readFileSync(0, 'utf8'))
  const context = await chromium.launchPersistentContext(path.join(root, 'Profile'), {
    channel:'chrome', headless:false, chromiumSandbox:true, acceptDownloads:true,
    viewport:null, downloadsPath:path.join(process.cwd(), 'downloads'),
  })
  // The editor may exit while Chrome is waiting for login or a download.
  const guard = setInterval(() => {
    if (!alive()) context.close().catch(() => {})
  },500)
  try {
    const page = context.pages().find(p => p.url() === 'about:blank') || await context.newPage()
    return await drive(page, request, process.cwd(), undefined, alive)
  } finally {
    clearInterval(guard)
    await context.close().catch(() => {})
  }
}

if (process.argv[1] === 'station-cat-flow' && !module.parent) {
  main(process.argv[2],Number(process.argv[3])).then(result => process.stdout.write(result), () => process.stdout.write('failed'))
} else {
  module.exports = {drive, music, effects}
}
