// Drives the real app the way a writer would. Needs Playwright. On Linux: xvfb-run -a node test/run.js
const { _electron } = require('playwright'), fs = require('fs'), os = require('os'), path = require('path'), assert = require('assert')
const root = path.join(__dirname, '..'), tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'waraq-')), bin = process.env.WARAQ_BIN
let n = 0, bad = 0
async function open(ud, ...files) {
  const app = await _electron.launch({ executablePath: bin || require('electron'), args: ['--no-sandbox', '--user-data-dir=' + path.join(tmp, ud), ...(bin ? [] : [root]), ...files] })
  const w = await app.firstWindow(); w.errors = []; w.on('pageerror', e => w.errors.push(e.stack)); w.on('console', m => m.type() === 'error' && w.errors.push(m.text()))
  await w.waitForSelector('body.ready'); await w.waitForTimeout(500); return { app, w }
}
const quit = app => app.evaluate(({ app }) => app.exit(0)).catch(() => {})
const blocks = w => w.evaluate(() => waraq.ed.blocks().map(b => [b.kind, b.text]))
const answer = (app, file) => app.evaluate(({ dialog, shell }, f) => { dialog.showSaveDialog = async () => ({ canceled: false, filePath: f }); shell.showItemInFolder = () => {} }, file)
async function test(name, f) { n++; try { await f(); console.log('ok   ' + name) } catch (e) { bad++; console.log('FAIL ' + name + '\n     ' + String(e.stack).split('\n').slice(0, 6).join('\n     ')) } }

async function writing() {
  const { app, w } = await open('a'), key = (...k) => k.reduce((p, x) => p.then(() => w.keyboard.press(x)), Promise.resolve()), type = t => w.keyboard.type(t)
  await test('welcome, then a new script starts in a scene heading', async () => {
    await w.click('.act >> nth=0'); await w.waitForTimeout(300)
    assert.deepEqual(await blocks(w), [['transition', 'ظهور تدريجي:'], ['scene', '']]); assert.equal(await w.evaluate(() => waraq.ed.kind), 'scene')
  })
  await test('typing a page with Return and Tab only', async () => {
    await type('داخلى/ مكتب'); await key('Escape', 'Enter'); await type('ليل'); await key('Escape', 'Enter')
    await type('منال تجلس وحدها.'); await key('Tab', 'Escape'); await type('منال'); await key('Escape', 'Tab'); await type('هامسة'); await key('End', 'Escape', 'Enter')
    await type('من هناك؟'); await key('Enter'); await type('صمت.'); await key('Tab', 'Escape'); await type('منال'); await key('Escape', 'Enter'); await type('رد عليّ.')
    assert.deepEqual((await blocks(w)).slice(1), [['scene', 'داخلي. مكتب - ليل'], ['action', 'منال تجلس وحدها.'], ['character', 'منال'], ['parenthetical', '(هامسة)'], ['dialogue', 'من هناك؟'], ['action', 'صمت.'], ['character', 'منال (تابع)'], ['dialogue', 'رد عليّ.']])
  })
  await test('suggestions finish a name', async () => {
    await key('Enter', 'Tab'); await type('من'); await w.waitForSelector('.popup:not([hidden])'); await key('Enter')
    const b = await blocks(w); assert.match(b.at(-2)[1], /^منال/); assert.equal(b.at(-1)[0], 'dialogue')
  })
  await test('«خارجي.» in an action line starts a scene', async () => {
    await key('Enter'); assert.equal(await w.evaluate(() => waraq.ed.kind), 'action'); await type('خارجي.'); assert.equal(await w.evaluate(() => waraq.ed.kind), 'scene'); await key('Escape')
    await type(' شارع - نهار'); await key('Escape', 'Enter'); assert.equal(await w.evaluate(() => waraq.ed.pages.scenes.length), 2)
  })
  await test('undo and redo', async () => {
    const was = await blocks(w); await type('مطر غزير'); await key('Control+z'); assert.deepEqual(await blocks(w), was); await key('Control+y'); assert.equal((await blocks(w)).at(-1)[1], 'مطر غزير')
  })
  await test('bold and underline', async () => {
    await key('Control+Shift+ArrowLeft'); await key('Home', 'Shift+End', 'Control+b', 'Control+u'); assert.deepEqual(await w.evaluate(() => waraq.ed.blocks().at(-1).emphasis), [{ start: 0, length: 8, bold: true, underline: true, strike: false }])
    await key('Control+u'); assert.equal(await w.evaluate(() => waraq.ed.blocks().at(-1).emphasis[0].underline), false)
  })
  await test('long speech breaks across pages with «(يتبع)» and «(تابع)»', async () => {
    await key('End', 'Tab', 'Escape'); await type('فريد'); await key('Escape', 'Enter')
    await w.evaluate(() => { const e = waraq.ed; e.view.dispatch(e.view.state.tr.insertText('كلام طويل يتكرر بلا نهاية. '.repeat(70).trim())) }); await w.waitForTimeout(200)
    const p = await w.evaluate(() => waraq.ed.pages.pages.map(p => [p.more != null, p.cue])); assert.ok(p.length > 1 && p[0][0] && /فريد.*تابع/.test(p[1][1]), JSON.stringify(p))
    // Text must sit exactly where the engine put it, on every page.
    const off = await w.evaluate(() => {
      const e = waraq.ed, host = document.querySelector('.page-host'), s = host.getBoundingClientRect().width / host.offsetWidth, top = host.getBoundingClientRect().top; let worst = 0
      e.pages.pages.forEach((p, n) => { for (const [b, lo, , y] of p.f) { const at = e.block(b).from + e.layout.lineStart(e.block(b).node, lo), c = e.view.coordsAtPos(at, 1), mid = ((c.top + c.bottom) / 2 - top) / s; worst = Math.max(worst, Math.abs(mid - (e.bodyTop(n) + y + 11.5))) } })
      return worst
    }); assert.ok(off < 6, 'off by ' + off)
  })
  await test('split view shows the same pages, and a click moves there', async () => {
    await w.click('[data-cmd=split]'); await w.waitForTimeout(400); const t = await w.locator('.pane .sheet').first().innerText(); assert.match(t, /داخلي\. مكتب - ليل/)
    const over = await w.evaluate(() => [...document.querySelectorAll('.pane .clip')].map(c => c.firstChild.getBoundingClientRect().width / c.getBoundingClientRect().width).every(r => r > 0.4)); assert.ok(over)
    await w.locator('.pane .clip', { hasText: 'مكتب - ليل' }).first().click(); assert.equal(await w.evaluate(() => waraq.ed.index), 1); await w.click('[data-cmd=split]')
  })
  await test('bookmarks: add, move between them, and split without copying', async () => {
    await w.evaluate(() => { waraq.ed.go(2); waraq.command('mark:0'); waraq.ed.go(5); waraq.command('mark:0'); waraq.command('mark:1') }); assert.equal(await w.evaluate(() => waraq.ed.index), 2)
    await w.evaluate(() => waraq.command('mark:-1')); assert.equal(await w.evaluate(() => waraq.ed.index), 5); await w.evaluate(() => waraq.command('mark:1')); await key('Home', 'ArrowLeft', 'ArrowLeft', 'Enter')
    assert.deepEqual(await w.evaluate(() => waraq.ed.blocks().map((b, i) => (b.bookmark ? i : -1)).filter(i => i >= 0)), [2, 6]); await key('Control+z')
    assert.equal(await w.locator('.lanes .flag').count(), 2)
  })
  await test('checker finds a problem, and Fix corrects it', async () => {
    await w.evaluate(() => { waraq.ed.setText(2, 'منال  تجلس وحدها, صامتة.', true); waraq.command('checker') }); await w.waitForTimeout(700)
    const before = await w.locator('.issue').count(); assert.ok(before > 0); await w.evaluate(() => waraq.command('fixAll')); assert.equal((await blocks(w))[2][1], 'منال تجلس وحدها، صامتة.')
  })
  await test('find ignores hamza, and replace works', async () => {
    await w.evaluate(() => waraq.ed.setText(2, 'أحمد يقف. احمد يجلس.', true)); await w.evaluate(() => waraq.command('find')); await w.fill('.finder input >> nth=0', 'احمد')
    assert.equal(await w.evaluate(() => waraq.ed.found.list.length), 2); await w.fill('.finder input >> nth=1', 'كريم'); await w.click('.finder .button >> nth=1'); await key('Escape'); assert.equal((await blocks(w))[2][1], 'كريم يقف. كريم يجلس.')
  })
  await test('moving a card moves the scene; its colour and note stay', async () => {
    await w.evaluate(() => waraq.command('cards')); await w.fill('.card >> nth=1 >> textarea', 'مطاردة'); await w.click('.card >> nth=1 >> .dot >> nth=2'); await w.focus('.card >> nth=1'); await key('Alt+ArrowRight'); await w.waitForTimeout(200)
    const s = await w.evaluate(() => waraq.ed.blocks().filter(b => b.kind === 'scene')); assert.equal(s[0].text, 'خارجي. شارع - نهار'); assert.deepEqual(s[0].meta, { synopsis: 'مطاردة', color: 2 })
  })
  await test('title page adds a sheet before page one', async () => {
    await w.evaluate(() => waraq.command('title')); await w.fill('form input >> nth=0', 'المطر'); await w.fill('form input >> nth=2', 'سارة علي، فريد حسن'); assert.equal(await w.locator('fieldset').isVisible(), true)
    assert.equal(await w.evaluate(() => waraq.ed.lead), 1); assert.match(await w.locator('.preview .sheet').innerText(), /سارة علي وفريد حسن/); await w.evaluate(() => waraq.command('write'))
  })
  const file = path.join(tmp, 'المطر.waraq'); let saved
  await test('save, then autosave to the same file', async () => {
    await answer(app, file); await w.evaluate(() => waraq.command('save')); await w.waitForTimeout(500); assert.equal(await w.evaluate(() => waraq.S.dirty), false)
    await w.evaluate(() => { waraq.ed.setText(0, 'اختفاء تدريجي:', true) }); await w.waitForTimeout(3000); assert.match(fs.readFileSync(file, 'utf8'), /اختفاء تدريجي/); assert.equal(await w.evaluate(() => waraq.S.dirty), false); saved = await blocks(w)
  })
  for (const ext of ['pdf', 'docx', 'fdx', 'fountain']) await test('export ' + ext, async () => {
    const f = path.join(tmp, 'out.' + ext); await answer(app, f); await w.evaluate(e => waraq.command('export:' + e), ext); await w.waitForTimeout(ext === 'pdf' ? 3000 : 500); assert.ok(fs.statSync(f).size > 500)
    if (ext === 'pdf') { const raw = fs.readFileSync(f, 'latin1'), count = (raw.match(/\/Type\s*\/Page\b/g) || []).length; assert.equal(count, await w.evaluate(() => waraq.ed.pages.pages.length + 1)) }
  })
  await test('paper has the right fonts and indents', async () => {
    const r = await app.evaluate(async ({ BrowserWindow }, html) => {
      const p = new BrowserWindow({ show: false, webPreferences: { sandbox: true } }); await p.loadURL('app://waraq/print.html')
      const o = await p.webContents.executeJavaScript(`document.body.innerHTML = ${JSON.stringify(html)}; const q = s => document.querySelector(s), c = getComputedStyle(q('.b.character')), d = getComputedStyle(q('.b.scene')); [c.fontFamily, c.fontWeight, parseFloat(c.paddingRight) > 100, d.fontFamily]`); p.destroy(); return o
    }, await w.evaluate(() => waraq.printed())); assert.deepEqual(r, ['Amiri', '700', true, '"Reem Kufi"'])
  })
  await test('no errors in the page', () => assert.deepEqual(w.errors, []))
  await quit(app)
  const again = await open('a2', file)
  await test('a saved script opens again unchanged', async () => assert.deepEqual(await blocks(again.w), saved)); await quit(again.app)
  const word = await open('a3', path.join(tmp, 'out.docx'))
  await test('the exported Word file opens again unchanged', async () => assert.deepEqual(await blocks(word.w), saved)); await quit(word.app)
  const pdf = await open('a4', path.join(tmp, 'out.pdf'))
  await test('the exported PDF opens again unchanged', async () => assert.deepEqual(await blocks(pdf.w), saved)); await quit(pdf.app)
}
async function safety() {
  const broken = path.join(tmp, 'broken.waraq'); fs.writeFileSync(broken, '{"version":1,"blo'); let x = await open('b')
  await test('a damaged file is refused and never written over', async () => {
    await x.app.evaluate(({ dialog }) => { dialog.showMessageBox = async () => ({ response: 0 }) })
    await x.app.evaluate(({ BrowserWindow }, d) => BrowserWindow.getAllWindows()[0].webContents.send('load', d), { name: 'broken.waraq', ext: 'waraq', data: fs.readFileSync(broken).toString('base64') }); await x.w.waitForTimeout(500)
    assert.equal(await x.w.evaluate(() => waraq.S.mode), 'welcome'); assert.equal(fs.readFileSync(broken, 'utf8'), '{"version":1,"blo')
  })
  await test('a file that can’t be imported says why, and the next one still opens', async () => {
    const send = (name, data) => x.app.evaluate(({ BrowserWindow }, d) => BrowserWindow.getAllWindows()[0].webContents.send('load', d), { name, ext: name.split('.').pop(), data: data.toString('base64') })
    await x.app.evaluate(({ dialog }) => { global.said = []; dialog.showMessageBox = async (w, m) => { said.push((m || w).detail); return { response: 0 } } })
    await send('a.docx', Buffer.from([0xD0, 0xCF, 0x11, 0xE0, 0, 0])); await send('b.pdf', Buffer.from('%PDF-1.4 nothing')); await x.w.waitForTimeout(1500)
    const said = await x.app.evaluate(() => global.said); assert.match(said.join(), /doc/); assert.equal(said.length, 2); assert.equal(await x.w.evaluate(() => waraq.S.mode), 'welcome')
    const y = await open('b2', path.join(root, '../../Tests/WaraqCoreTests/Fixtures/sample-word.pdf')); assert.equal((await blocks(y.w))[1][0], 'scene'); assert.deepEqual(y.w.errors, []); await quit(y.app)
  })
  await test('unsaved work comes back after a crash', async () => {
    await x.w.click('.act >> nth=0'); await x.w.keyboard.type('داخلي. قبو - ليل'); await x.w.waitForTimeout(3000); await quit(x.app)
    x = await open('b'); assert.equal((await blocks(x.w))[1][1], 'داخلي. قبو - ليل'); assert.equal(await x.w.evaluate(() => waraq.S.dirty), true)
  })
  await test('typing stays fast in a 150-page script', async () => {
    const r = await x.w.evaluate(async () => {
      const e = waraq.ed, one = [{ kind: 'scene', text: 'داخلي. مكتب - ليل' }, { kind: 'action', text: 'وصف طويل للمكان يملأ أكثر من سطر واحد حتى نقيس السرعة بشكل صحيح ومقنع.' }, ...Array(6).fill([{ kind: 'character', text: 'منال' }, { kind: 'dialogue', text: 'جملة حوار متوسطة الطول تمتد على سطرين تقريبًا في عمود الحوار.' }]).flat()]
      e.load(Array(230).fill(one).flat(), {}); e.go(1601); const t = []
      for (let i = 0; i < 40; i++) { const a = performance.now(); e.view.dispatch(e.view.state.tr.insertText('كلمة '[i % 5])); document.body.offsetHeight; t.push(performance.now() - a); await new Promise(r => requestAnimationFrame(r)) }
      t.sort((a, b) => a - b); return { pages: e.pages.pages.length, median: t[20], worst: t[39] }
    }); console.log('     ', JSON.stringify(r)); assert.ok(r.pages > 100 && r.median < 60, JSON.stringify(r))
  }); await quit(x.app)
}
async function reference() {
  const f = path.join(root, '../../Tests/WaraqCoreTests/Fixtures/'); if (!fs.existsSync(f + 'reference.docx')) return
  const { app, w } = await open('c', f + 'reference.docx')
  await test('the reference script breaks into the same lines and pages as in Word', async () => {
    assert.deepEqual(await w.evaluate(() => waraq.ed.layout.counts(waraq.ed.view.state.doc)), JSON.parse(fs.readFileSync(f + 'reference-lines.json'))); assert.equal(await w.evaluate(() => waraq.ed.pages.pages.length), 18)
  }); await quit(app)
}
Promise.all([writing(), safety(), reference()]).then(() => { console.log(`${n - bad} of ${n} passed. Files: ${tmp}`); process.exit(bad ? 1 : 0) })
