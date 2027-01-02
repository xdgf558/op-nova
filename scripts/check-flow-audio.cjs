'use strict'
// Run with a local playwright-core, Chrome and optionally a Station Cat executable.
// Browser requests are fulfilled in memory. No real Google account or generation.
const assert = require('node:assert/strict')
const fs = require('node:fs')
const path = require('node:path')
const {execFileSync} = require('node:child_process')
const {setTimeout: delay} = require('node:timers/promises')
const {drive, music, effects} = require('./flow-audio.cjs')
const {chromium} = require(process.env.SC_TEST_PLAYWRIGHT || 'playwright-core')
const pulse = fs.readFileSync(path.resolve(__dirname, '../src/audio/pulse.m4a'))
const offline = ['--host-resolver-rules=MAP * ~NOTFOUND']
const brief = 'Offline fixture · 测试 "<>&'

async function routes(context, mode) {
  await context.route('**/*', route => {
    const url = route.request().url()
    if (url === music && mode === 'login') {
      return route.fulfill({contentType:'text/html',body:'<script>location.replace("https://accounts.example.test/")</script>'})
    }
    const menu = mode === 'menu'
    const control = menu
      ? '<button onclick="document.querySelector(\'[role=menu]\').hidden=false">More</button>'
      : '<a href="#" download="audio.m4a">Download</a>'
    const body = `<!doctype html><meta charset="utf-8">
      <form><textarea autofocus placeholder="Describe your sound"></textarea>
      <button type="button" id="send" disabled>Send</button></form>
      <div role="menu" hidden><a role="menuitem" href="#" download="out.m4a">Download</a></div>
      <script>
        const media = URL.createObjectURL(new Blob([Uint8Array.from(atob('${pulse.toString('base64')}'),c=>c.charCodeAt(0))], {type:'audio/mp4'}))
        document.querySelector('[role=menuitem]').href = media
        let sends = 0
        const box = document.querySelector('textarea')
        box.oninput = () => send.disabled = !box.value
        send.onclick = () => {
          sends++
          for (let i=0; i<${mode === 'choose' ? 2 : 1}; i++) {
            const card = document.createElement('article')
            card.dataset.prompt = box.value
            card.innerHTML = ${JSON.stringify('<audio controls></audio>' + control)}
            card.querySelector('audio').src = media
            if (card.querySelector('a')) card.querySelector('a').href = media
            document.body.append(card)
          }
        }
      </script>`
    return route.fulfill({contentType:'text/html',body})
  })
}

async function browserCheck(root) {
  const browser = await chromium.launch({channel:'chrome',chromiumSandbox:true,args:offline})
  try {
    for (const mode of ['menu','choose','login','edit','effect']) {
      const dir = path.join(root,mode)
      fs.mkdirSync(dir)
      const context = await browser.newContext({acceptDownloads:true,serviceWorkers:'block'})
      await routes(context,mode)
      const page = await context.newPage()
      const effect = mode === 'effect'
      const pending = drive(page,{effect,brief},dir,9000)
      if (mode === 'login' || mode === 'edit') {
        if (mode === 'login') await page.waitForURL('https://accounts.example.test/',{timeout:5000})
        await page.locator('textarea').waitFor({timeout:5000})
        if (mode === 'edit') await page.locator('textarea').fill('manual')
        await delay(1450)
        assert.equal(await page.locator('textarea').inputValue(),mode === 'login' ? '' : 'manual')
        assert.equal(await page.evaluate(() => sends),0)
        await page.close()
        assert.equal(await pending,'closed')
        assert.deepEqual(fs.readdirSync(dir),[])
      } else {
        if (mode === 'choose') {
          await page.locator('article').nth(1).waitFor({timeout:5000})
          await delay(1450)
          assert.deepEqual(fs.readdirSync(dir),[])
          await page.locator('article a').last().click()
        }
        assert.equal(await pending,'m4a',mode)
        assert.equal(page.url(),effect ? effects : music)
        assert.equal(await page.locator('textarea').inputValue(),brief)
        assert.equal(await page.evaluate(() => sends),1)
        assert.ok(fs.readFileSync(path.join(dir,'result.m4a')).equals(pulse))
      }
      await context.close()
      console.log('OK',mode)
    }
  } finally {
    await browser.close()
  }
}

function packagedCheck(root, binary) {
  const home = path.join(root,'home')
  const project = path.join(root,'game')
  const moduleDir = path.join(home,'Flow','node_modules','playwright-core')
  fs.mkdirSync(moduleDir,{recursive:true})
  fs.writeFileSync(path.join(moduleDir,'package.json'),'{}')
  fs.writeFileSync(path.join(moduleDir,'index.js'),'module.exports = require(' + JSON.stringify(__filename) + ')')
  const call = (cmd,args) => JSON.parse(execFileSync(binary,['--project',project,cmd,JSON.stringify(args)],{
    timeout:30000,encoding:'utf8',stdio:['ignore','pipe','pipe'],
    env:{...process.env,OP_NOVA_HOME:home,SC_TEST_PLAYWRIGHT:require.resolve('playwright-core')}
  }))
  call('project',{op:'create',template:'blank'})
  for (const kind of ['music','sfx']) {
    const result = call('generate',{kind,prompt:brief})
    const key = (kind === 'sfx' ? 'sfx' : 'bgm') + '-001'
    assert.deepEqual(result,{provider:'Google Flow',kind,key,file:'audio/'+key+'.m4a'})
    assert.ok(fs.readFileSync(path.join(project,result.file)).equals(pulse))
    assert.ok(call('project',{op:'index'}).files.some(f => f.path === result.file && f.kind === 'audio'))
  }
  assert.deepEqual(call('assets',{}).audio,['bgm-001','sfx-001'])
  assert.throws(() => call('generate',{kind:'sfx',prompt:brief,source:'secret.mp4'}))
  fs.writeFileSync(path.join(home,'dispatch.json'),JSON.stringify({disabled:['Google Flow']}))
  assert.throws(() => call('generate',{kind:'music',prompt:brief}))
  assert.deepEqual(call('assets',{}).audio,['bgm-001','sfx-001'])
  console.log('OK packaged browser, audio bank, project index and disabled provider')
}

if (require.main !== module) {
  // The isolated CLI fixture loads this wrapper in its Node child process.
  module.exports = {chromium:{async launchPersistentContext(dir, options) {
    const ctx = await chromium.launchPersistentContext(dir,{...options,headless:true,serviceWorkers:'block',args:offline})
    await routes(ctx,'normal')
    return ctx
  }}}
} else {
  const root = fs.mkdtempSync(path.join(require('node:os').tmpdir(),'station-flow-'))
  browserCheck(root).then(() => {
    if (process.argv[2]) packagedCheck(root,path.resolve(process.argv[2]))
  }).catch(err => {
    console.error(err)
    process.exitCode = 1
  }).finally(() => fs.rmSync(root,{recursive:true,force:true}))
}
