const { app, BrowserWindow, Menu, dialog, ipcMain, protocol, net, nativeTheme, shell } = require('electron')
const fs = require('fs'), path = require('path'), { pathToFileURL } = require('url')

const DATA = () => app.getPath('userData'), PREFS = () => path.join(DATA(), 'prefs.json'), RECOVERY = () => path.join(DATA(), 'recovery')
let prefs = { lang: 'ar', appearance: 'system', recent: [] }
const L = (ar, en) => (prefs.lang === 'en' ? en : ar)
const savePrefs = () => { try { fs.writeFileSync(PREFS(), JSON.stringify(prefs)) } catch {} }
const IMPORTS = ['docx', 'pdf', 'fdx', 'fountain', 'hekaya', 'txt']
/** What each window holds: { path, dirty, ready, pending, closing } */
const docs = new Map()

// The page is served from its own origin, so it has no access to the disk except through the calls below.
protocol.registerSchemesAsPrivileged([{ scheme: 'app', privileges: { standard: true, secure: true, supportFetchAPI: true, codeCache: true } }])

function atomicWrite(file, data) {
  const tmp = file + '.' + process.pid + '.tmp'
  fs.writeFileSync(tmp, data)
  try { fs.renameSync(tmp, file) } catch (e) { try { fs.unlinkSync(tmp) } catch {} ; throw e }
}
function remember(file) {
  prefs.recent = [file, ...prefs.recent.filter(f => f !== file)].slice(0, 10); savePrefs(); app.addRecentDocument(file)
}

function newWindow(pending) {
  const w = new BrowserWindow({
    width: 1360, height: 880, minWidth: 860, minHeight: 560, show: false, title: 'Waraq', icon: path.join(__dirname, 'icon.ico'),
    backgroundColor: nativeTheme.shouldUseDarkColors ? '#1C1F24' : '#F3F5F7',
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, sandbox: true, nodeIntegration: false, spellcheck: false },
  })
  docs.set(w.id, { path: null, dirty: false, pending: pending || null })
  w.once('ready-to-show', () => w.show())
  w.webContents.setWindowOpenHandler(() => ({ action: 'deny' }))
  w.webContents.on('will-navigate', e => e.preventDefault())
  w.on('focus', buildMenu)
  w.on('close', e => {
    const d = docs.get(w.id)
    if (!d || !d.dirty || d.closing) return
    e.preventDefault()
    if (d.path) { d.closeAfterSave = true; w.webContents.send('cmd', 'save'); return }
    const r = dialog.showMessageBoxSync(w, {
      type: 'question', message: L('هل تريد حفظ هذا السيناريو؟', 'Save this script?'), detail: L('سيضيع ما كتبته إن لم تحفظه.', 'What you wrote is lost if you don’t save it.'),
      buttons: [L('حفظ', 'Save'), L('عدم الحفظ', 'Don’t Save'), L('إلغاء', 'Cancel')], defaultId: 0, cancelId: 2, noLink: true,
    })
    if (r === 0) { d.closeAfterSave = true; w.webContents.send('cmd', 'save') }
    if (r === 1) { d.closing = true; dropRecovery(d); w.close() }
  })
  w.on('closed', () => docs.delete(w.id))
  w.loadURL('app://waraq/index.html')
  return w
}
function dropRecovery(d) { if (d.recovery) { try { fs.unlinkSync(d.recovery) } catch {} ; d.recovery = null } }

function openPath(file, from) {
  file = path.resolve(file)
  for (const [id, d] of docs) if (d.path === file) { const w = BrowserWindow.fromId(id); w.show(); w.focus(); return }
  let data
  try { data = fs.readFileSync(file) } catch (e) {
    prefs.recent = prefs.recent.filter(f => f !== file); savePrefs()
    dialog.showErrorBox(L('تعذّر فتح الملف', 'This file can’t be opened'), file); return
  }
  const load = { name: path.basename(file), ext: path.extname(file).slice(1).toLowerCase(), data: data.toString('base64') }, offered = load.ext === 'waraq' ? file : null
  const d = from && docs.get(from.id)
  if (d && !d.path && d.welcome) { d.welcome = false; d.offered = offered; from.webContents.send('load', load) } else docs.get(newWindow(load).id).offered = offered
}
async function openDialog(w, kind) {
  const all = kind === 'import' ? IMPORTS : ['waraq', ...IMPORTS]
  const r = await dialog.showOpenDialog(w || undefined, { properties: ['openFile'], filters: [{ name: L('سيناريو', 'Scripts'), extensions: all }] })
  if (!r.canceled) openPath(r.filePaths[0], w)
}

// MARK: calls from the page

const owner = e => BrowserWindow.fromWebContents(e.sender)
const doc = e => docs.get(owner(e)?.id)
ipcMain.handle('ready', e => {
  const d = doc(e), p = d.pending; d.pending = null; d.welcome = !p
  return { load: p, prefs: { lang: prefs.lang, appearance: prefs.appearance, view: prefs.view || {} }, recent: prefs.recent.filter(f => fs.existsSync(f)), version: app.getVersion() }
})
ipcMain.on('state', (e, s) => {
  const w = owner(e), d = doc(e); if (!d) return
  d.dirty = !!s.dirty; d.welcome = !!s.welcome
  w.setTitle((d.dirty ? '• ' : '') + String(s.title || 'Waraq')); w.setDocumentEdited?.(d.dirty)
  d.checks = s.checks || {}; if (w.isFocused()) buildMenu()
})
// Sent once a .waraq file has loaded properly. Until then saving must not write over it.
ipcMain.on('attach', e => { const d = doc(e); if (d?.offered) { d.path = d.offered; d.offered = null; remember(d.path) } })
ipcMain.handle('save', async (e, { data, name, as, auto }) => {
  const w = owner(e), d = doc(e); let file = d.path
  if (auto && !file) {
    fs.mkdirSync(RECOVERY(), { recursive: true })
    d.recovery ||= path.join(RECOVERY(), Date.now() + '-' + w.id + '.waraq')
    try { atomicWrite(d.recovery, Buffer.from(data, 'base64')) } catch {}
    return null
  }
  if (!file || as) {
    const r = await dialog.showSaveDialog(w, { defaultPath: path.join(d.path ? path.dirname(d.path) : app.getPath('documents'), clean(name) + '.waraq'), filters: [{ name: 'Waraq', extensions: ['waraq'] }] })
    if (r.canceled) { d.closeAfterSave = false; return null }
    file = r.filePath
  }
  try { atomicWrite(file, Buffer.from(data, 'base64')) } catch (err) {
    const closing = d.closeAfterSave; d.closeAfterSave = false
    if (closing) {
      const r = dialog.showMessageBoxSync(w, { type: 'error', message: L('تعذّر الحفظ', 'The script can’t be saved'), detail: String(err.message), buttons: [L('العودة إلى السيناريو', 'Back to the Script'), L('إغلاق دون حفظ', 'Close Without Saving')], defaultId: 0, cancelId: 0, noLink: true })
      if (r === 1) { d.closing = true; setImmediate(() => w.isDestroyed() || w.close()) }
    } else if (!auto) dialog.showErrorBox(L('تعذّر الحفظ', 'The script can’t be saved'), String(err.message))
    return { error: true }
  }
  d.path = file; d.dirty = false; dropRecovery(d); if (!auto) remember(file)
  if (d.closeAfterSave) { d.closing = true; setImmediate(() => w.isDestroyed() || w.close()) }
  return { path: file, name: path.basename(file, '.waraq') }
})
const clean = n => String(n || 'سيناريو').replace(/[\\/:*?"<>|\n\r]/g, '-').slice(0, 80)
ipcMain.handle('export', async (e, { data, name, ext, html, paper }) => {
  const w = owner(e), d = doc(e)
  const r = await dialog.showSaveDialog(w, { defaultPath: path.join(d.path ? path.dirname(d.path) : app.getPath('documents'), clean(name) + '.' + ext), filters: [{ name: ext.toUpperCase(), extensions: [ext] }] })
  if (r.canceled) return false
  try { atomicWrite(r.filePath, ext === 'pdf' ? await pdf(html, paper) : Buffer.from(data, 'base64')); shell.showItemInFolder(r.filePath); return true } catch (err) {
    dialog.showErrorBox(L('تعذّر التصدير', 'The export failed'), String(err.message)); return false
  }
})
async function printWindow(html) {
  const p = new BrowserWindow({ show: false, webPreferences: { sandbox: true, contextIsolation: true } })
  await p.loadURL('app://waraq/print.html')
  await p.webContents.executeJavaScript(`document.body.innerHTML = ${JSON.stringify(html)}; Promise.all([...document.fonts].map(f => f.load())).then(() => document.fonts.ready).then(() => new Promise(r => setTimeout(r, 50))).then(() => 1)`)
  return p
}
async function pdf(html, paper) {
  const p = await printWindow(html)
  try { return await p.webContents.printToPDF({ printBackground: true, preferCSSPageSize: false, margins: { top: 0, bottom: 0, left: 0, right: 0 }, pageSize: { width: paper.width / 72, height: paper.height / 72 } }) } finally { p.destroy() }
}
ipcMain.handle('print', async (e, { html, paper }) => {
  const p = await printWindow(html)
  p.webContents.print({ margins: { marginType: 'none' }, printBackground: true, pageSize: { width: Math.round(paper.width / 72 * 25400), height: Math.round(paper.height / 72 * 25400) } }, () => p.destroy())
})
ipcMain.on('do', (e, what, arg) => {
  const w = owner(e)
  if (what === 'open') openDialog(w)
  if (what === 'import') openDialog(w, 'import')
  if (what === 'new') newWindow({ blank: true })
  if (what === 'recent' && prefs.recent.includes(arg)) openPath(arg, w)
  if (what === 'drop' && typeof arg === 'string' && ['.waraq', '.doc', '.rtf', ...IMPORTS.map(x => '.' + x)].includes(path.extname(arg).toLowerCase())) openPath(arg, w)
})
ipcMain.on('view', (_, v) => { prefs.view = v; savePrefs() })
ipcMain.handle('alert', (e, m) => dialog.showMessageBox(owner(e), { type: 'warning', message: String(m.message), detail: String(m.detail || ''), buttons: [L('حسنًا', 'OK')], noLink: true }))

// MARK: menus

function buildMenu() {
  const w = BrowserWindow.getFocusedWindow(), c = docs.get(w?.id)?.checks || {}
  const cmd = (ar, en, id, accelerator, check) => ({ label: L(ar, en), accelerator, click: (_, win) => win?.webContents.send('cmd', id), ...(check ? { type: 'checkbox', checked: !!c[check] } : {}) })
  const sep = { type: 'separator' }
  const kinds = [['عنوان مشهد', 'Scene Heading', 'scene'], ['وصف', 'Action', 'action'], ['شخصية', 'Character', 'character'], ['إشارة أداء', 'Parenthetical', 'parenthetical'], ['حوار', 'Dialogue', 'dialogue'], ['انتقال', 'Transition', 'transition'], ['لقطة', 'Shot', 'shot'], ['نص في الوسط', 'Centered', 'centered']]
  const radio = (label, on, click) => ({ label, type: 'radio', checked: on, click })
  const appearance = v => { prefs.appearance = v; nativeTheme.themeSource = v; savePrefs(); buildMenu() }
  const language = v => { prefs.lang = v; savePrefs(); buildMenu(); for (const x of BrowserWindow.getAllWindows()) x.webContents.send('cmd', 'lang:' + v) }
  Menu.setApplicationMenu(Menu.buildFromTemplate([
    { label: L('ملف', 'File'), submenu: [
      { label: L('سيناريو جديد', 'New Script'), accelerator: 'Ctrl+N', click: () => newWindow({ blank: true }) },
      { label: L('فتح…', 'Open…'), accelerator: 'Ctrl+O', click: (_, win) => openDialog(win) },
      { label: L('استيراد…', 'Import…'), accelerator: 'Ctrl+Shift+I', click: (_, win) => openDialog(win, 'import') }, sep,
      cmd('حفظ', 'Save', 'save', 'Ctrl+S'), cmd('حفظ باسم…', 'Save As…', 'saveAs', 'Ctrl+Shift+S'), sep,
      { label: L('تصدير', 'Export'), submenu: [cmd('PDF…', 'PDF…', 'export:pdf', 'Ctrl+E'), cmd('وورد…', 'Word…', 'export:docx'), cmd('فاينل درافت…', 'Final Draft…', 'export:fdx'), cmd('فاونتن…', 'Fountain…', 'export:fountain')] },
      cmd('طباعة…', 'Print…', 'print', 'Ctrl+P'), sep, { label: L('إغلاق', 'Close'), role: 'close', accelerator: 'Ctrl+W' }, { label: L('خروج', 'Exit'), click: () => app.quit() }] },
    { label: L('تحرير', 'Edit'), submenu: [
      cmd('تراجع', 'Undo', 'undo', 'Ctrl+Z'), cmd('إعادة', 'Redo', 'redo', 'Ctrl+Y'), sep,
      { label: L('قص', 'Cut'), role: 'cut' }, { label: L('نسخ', 'Copy'), role: 'copy' }, { label: L('لصق', 'Paste'), role: 'paste' }, { label: L('تحديد الكل', 'Select All'), role: 'selectAll' }, sep,
      cmd('أسود عريض', 'Bold', 'bold', 'Ctrl+B'), cmd('تحته خط', 'Underline', 'underline', 'Ctrl+U'), cmd('يتوسطه خط', 'Strikethrough', 'strike', 'Ctrl+Shift+X'), sep, cmd('بحث واستبدال…', 'Find and Replace…', 'find', 'Ctrl+F')] },
    { label: L('السيناريو', 'Script'), submenu: [
      ...kinds.map(([ar, en, k], i) => cmd(ar, en, 'kind:' + k, 'Ctrl+' + (i + 1))), sep,
      cmd('صفحة العنوان', 'Title Page', 'title', 'Ctrl+T'), cmd('ترقيم المشاهد', 'Scene Numbers', 'sceneNumbers', undefined, 'sceneNumbers'),
      cmd('«يتبع» و«تابع» بين الصفحات', 'Mark Speeches That Cross Pages', 'pageMarks', undefined, 'pageMarks'),
      { label: L('حجم الورق', 'Paper Size'), submenu: [cmd('ليتر', 'US Letter', 'paper:letter', undefined, 'letter'), cmd('A4', 'A4', 'paper:a4', undefined, 'a4')] },
      { label: L('الأرقام', 'Numerals'), submenu: [cmd('١ ٢ ٣', '١ ٢ ٣', 'digits:arabic', undefined, 'arabic'), cmd('1 2 3', '1 2 3', 'digits:latin', undefined, 'latin')] }, sep,
      cmd('وضع علامة أو إزالتها', 'Add or Remove Bookmark', 'mark:0', 'Ctrl+F2'), cmd('العلامة التالية', 'Next Bookmark', 'mark:1', 'F2'), cmd('العلامة السابقة', 'Previous Bookmark', 'mark:-1', 'Shift+F2'), sep,
      cmd('المدقق', 'Checker', 'checker', 'Ctrl+K'), cmd('تصحيح الكل', 'Fix All', 'fixAll', 'Ctrl+Shift+K'), cmd('الإحصاءات', 'Statistics', 'stats', 'Ctrl+Alt+U')] },
    { label: L('عرض', 'View'), submenu: [
      cmd('الكتابة', 'Write', 'write', 'Ctrl+Alt+1'), cmd('البطاقات', 'Cards', 'cards', 'Ctrl+Alt+2'), sep,
      cmd('تقسيم الشاشة', 'Split View', 'split', 'Ctrl+\\', 'split'), cmd('قائمة المشاهد', 'Scene List', 'nav', 'Ctrl+L', 'nav'), cmd('الخط الزمني', 'Timeline', 'timeline', 'Ctrl+Alt+L', 'timeline'),
      cmd('وضع الآلة الكاتبة', 'Typewriter Mode', 'typewriter', 'Ctrl+Alt+T', 'typewriter'), cmd('وضع التركيز', 'Focus Mode', 'focus', 'Ctrl+Shift+D', 'focus'), cmd('ورق أبيض دائمًا', 'Always White Paper', 'white', undefined, 'white'), sep,
      cmd('تكبير', 'Zoom In', 'zoomIn', 'Ctrl+='), cmd('تصغير', 'Zoom Out', 'zoomOut', 'Ctrl+-'), cmd('الحجم المعتاد', 'Normal Size', 'zoomReset', 'Ctrl+0'), cmd('ملء العرض', 'Fit Width', 'zoomFit', 'Ctrl+9'), sep,
      { label: L('المظهر', 'Appearance'), submenu: [radio(L('حسب النظام', 'Match System'), prefs.appearance === 'system', () => appearance('system')), radio(L('فاتح', 'Light'), prefs.appearance === 'light', () => appearance('light')), radio(L('داكن', 'Dark'), prefs.appearance === 'dark', () => appearance('dark'))] },
      { label: L('اللغة', 'Language'), submenu: [radio('العربية', prefs.lang === 'ar', () => language('ar')), radio('English', prefs.lang === 'en', () => language('en'))] },
      { label: L('ملء الشاشة', 'Full Screen'), role: 'togglefullscreen' }] },
  ]))
}

// MARK: start

const fileArg = argv => argv.slice(1).find(a => /\.(waraq|docx|pdf|fdx|fountain|hekaya)$/i.test(a) && fs.existsSync(a))
if (!app.requestSingleInstanceLock()) app.quit()
else {
  app.on('second-instance', (_, argv, cwd) => { const f = fileArg(argv); if (f) openPath(path.resolve(cwd, f)); else newWindow() })
  app.whenReady().then(() => {
    try { prefs = { ...prefs, ...JSON.parse(fs.readFileSync(PREFS(), 'utf8')) } } catch {}
    nativeTheme.themeSource = prefs.appearance
    protocol.handle('app', r => {
      const f = path.normalize(path.join(__dirname, decodeURIComponent(new URL(r.url).pathname)))
      return f.startsWith(__dirname + path.sep) ? net.fetch(pathToFileURL(f).toString()) : new Response('', { status: 404 })
    })
    buildMenu()
    // Unsaved work left by a crash or power cut opens again as an unsaved script.
    let restored = 0
    try {
      for (const n of fs.readdirSync(RECOVERY())) {
        const f = path.join(RECOVERY(), n); if (!n.endsWith('.waraq')) continue
        const w = newWindow({ name: L('نسخة مستعادة', 'Recovered script'), ext: 'waraq', data: fs.readFileSync(f).toString('base64'), recovered: true }); docs.get(w.id).recovery = f; restored++
      }
    } catch {}
    const f = fileArg(process.argv)
    if (f) openPath(f); else if (!restored) newWindow()
  })
  app.on('window-all-closed', () => app.quit())
}
