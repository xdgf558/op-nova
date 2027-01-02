'use strict'
// Embedded in Station Cat. Only interact with the visible Flow tab in a separate Chrome profile.
const fs = require('node:fs')
const path = require('node:path')
const { setTimeout: delay } = require('node:timers/promises')
const music = 'https://www.flowmusic.app/'
const effects = 'https://flow.google.com/shared/tool/3bc30441-f559-4ab8-a1b7-6e7046613ad2'
const musicOrigins = ['https://flowmusic.google', 'https://flowmusic.app', 'https://www.flowmusic.app']

// This function runs in the page. Check origin again here, after any login redirects.
function interact({ origins, toolPath, request, state }) {
  if (!origins.includes(location.origin)) return null
  const { english, effect, brief } = request
  const visible = el => el.getClientRects().length && getComputedStyle(el).visibility !== 'hidden' &&
    !el.closest('[hidden],[inert],[aria-hidden=true]')
  const label = el => (el.getAttribute('aria-label') || el.title || el.innerText || '').trim()
  const active = el => visible(el) && !el.disabled && el.getAttribute('aria-disabled') !== 'true'
  const buttons = root => [...root.querySelectorAll('button,[role=button]')].filter(active)
  if (buttons(document).some(el => /^(log in|sign in|sign up|登录|注册)( |$)/i.test(label(el)))) return null
  if (document.querySelector('input[type=password],input[autocomplete=one-time-code]')) return null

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
  if (effect && location.pathname !== toolPath) return null
  if (document.getElementById('station-cat-flow-note')?.dataset.manual) return {manual:true}
  if ([...document.querySelectorAll('dialog[open],[role=dialog]')].some(visible)) return null
  if (state.sent) {
    // Only a new, unambiguous, prompt-matched result can be auto-downloaded.
    // Never select from a previous song library, a menu of versions or an upsell.
    const results = [...document.querySelectorAll('article,[role=listitem],[data-prompt]')]
      .filter(el => visible(el) && (el.dataset.prompt === brief || el.innerText.split('\n').some(line => line.trim() === brief))
        && el.querySelector('audio'))
    if (results.length !== 1) return null
    const item = results[0]
    const tracks = item.querySelectorAll('audio')
    if (tracks.length !== 1 || !tracks[0].currentSrc || state.previous.includes(tracks[0].currentSrc)) return null
    if (state.menu) {
      if (tracks[0].currentSrc !== state.menu) return {manual:true}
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
        return {menu:tracks[0].currentSrc}
      }
    }
    return null
  }
  const inputs = [...document.querySelectorAll('textarea,[contenteditable=true]')].filter(el =>
    active(el) && !el.readOnly &&
    /prompt|describe|what.*(song|music|sound)|message|描述|提示词|音乐|音效|歌曲/i.test(
      [el.placeholder, el.getAttribute('aria-label'), el.dataset.placeholder].join(' ')))
  if (inputs.length !== 1) return null
  const box = inputs[0]
  const form = box.closest('form') || box.closest('[role=form]')
  if (!form || form.querySelector('input[type=password]')) return null
  const send = buttons(form).filter(el =>
    /^(send|generate|generate music|generate song|create song|generate sound effects|发送|生成|生成音乐|生成歌曲|生成音效)$/i.test(label(el)))
  const current = (box.value ?? box.innerText).trim()
  if (!state.filled) {
    if (current) return {manual:true}
    // Never auto-send after the user starts editing, selects a result or submits manually.
    const manual = event => {
      if (event.isTrusted && event.target !== document.getElementById('station-cat-flow-note')) {
        const note = document.getElementById('station-cat-flow-note')
        if (note) note.dataset.manual = '1'
      }
    }
    for (const event of ['input','pointerdown','keydown']) document.addEventListener(event, manual, true)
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
  send[0].click()
  return {sent:true, previous}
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

async function drive(page, request, dir, timeout = 14 * 60 * 1000) {
  const origins = request.effect ? [new URL(effects).origin] : musicOrigins
  const toolPath = new URL(effects).pathname
  const deadline = Date.now() + timeout
  let pending
  const state = {}
  const collect = download => {
    if (pending || page.isClosed() || !origins.includes(new URL(page.url()).origin)
        || !/^(https:|blob:https:)/i.test(download.url())) return
    pending = receive(download, dir).catch(() => 'failed')
  }
  page.on('download', collect)
  try {
    try {
      await page.goto(request.effect ? effects : music, {waitUntil:'domcontentloaded', timeout:60000})
    } catch (error) {
      if (page.isClosed()) return 'closed'
      throw error
    }
    while (!pending && !page.isClosed() && Date.now() < deadline) {
      if (!state.manual && !state.clicked && origins.includes(new URL(page.url()).origin)) {
        try {
          const change = await page.evaluate(interact, {origins, toolPath, request, state})
          if (change) Object.assign(state, change)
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

async function main(root) {
  const {chromium} = require(path.join(root, 'node_modules', 'playwright-core'))
  const request = JSON.parse(fs.readFileSync(0, 'utf8'))
  const context = await chromium.launchPersistentContext(path.join(root, 'Profile'), {
    channel:'chrome', headless:false, chromiumSandbox:true, acceptDownloads:true,
    viewport:null, downloadsPath:path.join(process.cwd(), 'downloads'),
  })
  try {
    const page = context.pages().find(p => p.url() === 'about:blank') || await context.newPage()
    return await drive(page, request, process.cwd())
  } finally {
    await context.close().catch(() => {})
  }
}

if (process.argv[1] === 'station-cat-flow' && !module.parent) {
  main(process.argv[2]).then(result => process.stdout.write(result), () => process.stdout.write('failed'))
} else {
  module.exports = {drive, music, effects}
}
