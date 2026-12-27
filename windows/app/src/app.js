import { loadEngine } from './engine.js'
import { Editor, GAP } from './editor.js'
import { Layout } from './layout.js'
import nav from 'lucide-static/icons/list.svg'
import titleIcon from 'lucide-static/icons/file-text.svg'
import write from 'lucide-static/icons/pen-line.svg'
import cards from 'lucide-static/icons/layout-grid.svg'
import bold from 'lucide-static/icons/bold.svg'
import underline from 'lucide-static/icons/underline.svg'
import timeline from 'lucide-static/icons/chart-no-axes-gantt.svg'
import checker from 'lucide-static/icons/spell-check.svg'
import stats from 'lucide-static/icons/chart-column.svg'
import focus from 'lucide-static/icons/maximize.svg'
import share from 'lucide-static/icons/share.svg'
import sun from 'lucide-static/icons/sun.svg'
import moon from 'lucide-static/icons/moon.svg'
import sunset from 'lucide-static/icons/sunset.svg'
import dashed from 'lucide-static/icons/circle-dashed.svg'
import error from 'lucide-static/icons/octagon-x.svg'
import warning from 'lucide-static/icons/triangle-alert.svg'
import info from 'lucide-static/icons/info.svg'
import close from 'lucide-static/icons/x.svg'
import up from 'lucide-static/icons/chevron-up.svg'
import down from 'lucide-static/icons/chevron-down.svg'
import pen from 'lucide-static/icons/square-pen.svg'
import importIcon from 'lucide-static/icons/file-input.svg'
import undo from 'lucide-static/icons/undo-2.svg'
import redo from 'lucide-static/icons/redo-2.svg'
import strike from 'lucide-static/icons/strikethrough.svg'
import split from 'lucide-static/icons/columns-2.svg'
import eye from 'lucide-static/icons/eye.svg'
import bookmark from 'lucide-static/icons/bookmark.svg'
import before from 'lucide-static/icons/chevron-left.svg'
import after from 'lucide-static/icons/chevron-right.svg'
import typewriter from 'lucide-static/icons/keyboard.svg'
import folder from 'lucide-static/icons/folder-open.svg'

const icons = { undo, redo, strike, split, show: eye, bookmark, before, after, typewriter, nav, title: titleIcon, write, cards, bold, underline, timeline, checker, stats, focus, share, day: sun, night: moon, edge: sunset, unknown: dashed, error, warning, info, close, up, down, pen, import: importIcon, folder }
const host = window.host
const $ = q => document.querySelector(q)
let lang = 'ar'
const L = (ar, en) => (lang === 'en' ? en : ar)
const num = n => (lang === 'en' ? String(n) : String(n).replace(/\d/g, d => '٠١٢٣٤٥٦٧٨٩'[d]))
const digits = t => (settings().digits === 'arabic' ? String(t).replace(/\d/g, d => '٠١٢٣٤٥٦٧٨٩'[d]) : String(t))

/** Builds an element. Text always goes in as text, never as markup. */
function h(tag, props = {}, ...kids) {
  const [name, ...cls] = tag.split('.'), e = document.createElement(name || 'div'); if (cls.length) e.className = cls.join(' ')
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v); else if (k === 'style') e.style.cssText = v; else if (k in e && k !== 'list') e[k] = v; else e.setAttribute(k, v === true ? '' : v)
  }
  e.append(...kids.flat().filter(k => k != null && k !== false)); return e
}
function icon(name, label) { const s = h('span.icon', label ? { role: 'img', 'aria-label': label } : { 'aria-hidden': 'true' }); s.innerHTML = icons[name]; return s }
const fill = (e, ...kids) => e.replaceChildren(...kids.flat().filter(Boolean))

// MARK: state

let kindCSS = '', engine, setup, ed, worker, credits = ['تأليف', 'سيناريو وحوار', 'قصة وسيناريو وحوار', 'سيناريو', 'كتابة']
const emptyTitle = () => ({ title: '', format: '', credit: 'تأليف', writers: [], writersAreTeam: false, basedOn: '', draft: '', date: '', contact: '' })
const S = {
  mode: 'welcome', name: '', title: emptyTitle(), dirty: false, version: 0, focus: false, split: false, typewriter: false, panel: 'none', recent: [], app: '',
  view: { nav: true, timeline: true, white: false, zoom: 1 }, check: { issues: [], characters: [], overview: null }, openingWords: null, saving: null,
}
const settings = () => ed.settings
const titleEmpty = () => { const t = S.title; return !(t.title || t.format || t.writers.length || t.basedOn || t.draft || t.date || t.contact) }
const script = () => ({ version: 1, titlePage: S.title, settings: { paper: settings().paper, digits: settings().digits, sceneNumbers: settings().sceneNumbers, pageMarks: settings().pageMarks }, blocks: ed.blocks() })
const scenes = () => ed.pages.scenes
const sceneIndex = () => { const i = ed.index, s = scenes(); let a = -1; for (let k = 0; k < s.length && s[k].block <= i; k++) a = k; return a }
const docName = () => S.name || S.title.title || L('بلا عنوان', 'Untitled')

function changed() { S.version++; S.dirty = true; tell(); later('check', check, 350); later('save', autosave, 2000) }
const timers = {}
function later(k, f, ms) { clearTimeout(timers[k]); timers[k] = setTimeout(f, ms) }
function tell() {
  const v = S.view, c = settings()
  host.state({ dirty: S.dirty, welcome: S.mode === 'welcome', title: S.mode === 'welcome' ? 'Waraq' : docName(), checks: { nav: v.nav, timeline: v.timeline, white: v.white, typewriter: S.typewriter, focus: S.focus, split: S.split, sceneNumbers: c.sceneNumbers, pageMarks: c.pageMarks, [c.paper]: true, [c.digits]: true } })
}

// MARK: files

async function load(f) {
  let s
  try { s = f.blank ? { titlePage: emptyTitle(), settings: {}, blocks: [{ kind: 'transition', text: 'ظهور تدريجي:' }, { kind: 'scene', text: '' }] } : await engine.open({ ext: f.ext, data: f.data }) } catch (e) {
    if (!e.ar) console.error(e)
    host.alert({ message: L('تعذّر فتح هذا الملف', 'This file can’t be opened'), detail: L(e.ar || 'الملف تالف أو بصيغة لا يعرفها ورق.', e.en || 'It is damaged, or in a format Waraq doesn’t know.') }); tell(); return
  }
  S.name = f.blank ? '' : f.name.replace(/\.[^.]+$/, ''); S.title = { ...emptyTitle(), ...s.titlePage }; S.openingWords = null; S.check = { issues: [], characters: [], overview: null }
  ed.lead = titleEmpty() ? 0 : 1; ed.load(s.blocks, s.settings)
  S.version++; S.dirty = !f.blank && (f.ext !== 'waraq' || !!f.recovered)
  if (f.ext === 'waraq' && !f.recovered) host.attach()
  setMode('write', true); fit(); check(); if (S.dirty) later('save', autosave, 1500)
  if (f.blank) ed.go(ed.view.state.doc.childCount - 1); else ed.go(0)
  scroller.scrollTop = 0
  tell()
}
async function save({ as, auto } = {}) {
  if (S.mode === 'welcome' || (auto && !S.dirty)) return
  // One save at a time, so an older copy can never land on top of a newer one.
  while (S.saving) await S.saving
  const v = S.version, job = host.save({ data: engine('write', { ext: 'waraq', script: script() }), name: docName(), as, auto })
  S.saving = job.catch(() => null).finally(() => { S.saving = null })
  const r = await S.saving
  if (r?.path) { S.name = r.name; if (S.version === v) S.dirty = false; tell() }
}
const autosave = () => save({ auto: true })
async function exportAs(ext) {
  if (S.mode === 'welcome') return
  const g = ed.geometry()
  if (ext === 'pdf') return host.export({ ext, name: docName(), html: printed(), paper: g })
  return host.export({ ext, name: docName(), data: engine('write', { ext, script: script() }) })
}

// MARK: paper

function titleSheet(t, ghost) {
  return h('div.title-lines' + (ghost ? '.ghost' : ''), {}, engine('titleLines', { titlePage: t }).map(l =>
    h('div', { dir: 'rtl', style: `font-family:"${l.font}";font-size:${l.size}px;font-weight:${l.bold ? 700 : 400};text-align:${l.center ? 'center' : 'start'};margin-top:${l.before}px;line-height:${l.size > 20 ? 'normal' : setup.line + 'px'}` }, l.text || '\u00a0')))
}
function furniture(p, i, numbers) {
  const o = []
  if (i > 0) o.push(h('div.page-no', {}, digits(i + 1) + '.'))
  const aside = (text, y) => { const e = ed.layout.element('character', [[text, false, false]]); e.classList.add('placed'); e.style.top = `${ed.geometry().top + y}px`; return e }
  if (p.more != null) o.push(aside(`(${setup.more})`, p.more)); if (p.cue) o.push(aside(p.cue, 0))
  if (settings().sceneNumbers) for (const [b, lo, , y] of p.f) if (lo === 0 && numbers.has(b)) for (const side of ['near', 'far']) o.push(h('div.scene-no.' + side, { style: `top:${ed.geometry().top + y}px` }, digits(numbers.get(b))))
  return o
}
const numbered = () => new Map(scenes().map((s, i) => [s.block, i + 1]))
let sheetKey = []
function drawSheets() {
  const g = ed.geometry(), P = ed.pages.pages, n = numbered(), all = P.length + ed.lead
  const root = document.documentElement.style
  root.setProperty('--w', g.width + 'px'); root.setProperty('--h', g.height + 'px'); root.setProperty('--binding', g.binding + 'px'); root.setProperty('--outer', g.outer + 'px'); root.setProperty('--gap', GAP + 'px')
  while (sheets.children.length > all) { sheets.lastChild.remove(); sheetKey.pop() }
  while (sheets.children.length < all) { sheets.append(h('div.sheet')); sheetKey.push(null) }
  for (let i = 0; i < all; i++) {
    const p = P[i - ed.lead], key = p ? JSON.stringify([i - ed.lead, p.more, p.cue, settings().digits, g.height, settings().sceneNumbers && p.f.map(f => [f[0], f[1], f[3], n.get(f[0])])]) : 'title' + g.height + JSON.stringify(S.title)
    if (sheetKey[i] === key) continue
    sheetKey[i] = key; const e = sheets.children[i]; e.style.top = `${i * (g.height + GAP)}px`; fill(e, p ? furniture(p, i - ed.lead, n) : titleSheet(S.title)); e.classList.toggle('titled', !p)
  }
  size()
}
let shown = 1
function size() {
  const s = shown * 4 / 3, g = ed.geometry()
  stack.style.transform = `scale(${s})`; stack.style.height = ed.height + 'px'
  frame.style.width = g.width * s + 'px'; frame.style.height = ed.height * s + 'px'
}
/** The lane: where the current element lives on the page. */
function drawLane() {
  const i = ed.index, k = ed.kinds[ed.kind], g = ed.geometry(), o = []
  ed.pages.pages.forEach((p, n) => { for (const [b, lo, hi, y] of p.f) {
    if (b !== i) continue
    const top = ed.bodyTop(n) + y, hgt = (hi - lo) * setup.line, right = g.binding + k.start, left = g.outer + k.end
    o.push(h('i.lane', { style: `top:${top + 2}px;height:${hgt - 4}px;right:${right - 7}px` }), h('i.far', { style: `top:${top + 2}px;height:${hgt - 4}px;left:${left - 6}px` }))
    if (lo === 0) {
      o.push(h('i.tick', { style: `top:${ed.bodyTop(n) - 18}px;right:${right - 6}px` }), h('i.tick', { style: `top:${ed.bodyTop(n) - 18}px;left:${left - 6}px` }))
      if (!(ed.kind === 'scene' && settings().sceneNumbers)) o.push(h('span.lane-name', { style: `top:${top}px`, dir: lang === 'en' ? 'ltr' : 'rtl' }, L(k.ar, k.en)))
    }
  } })
  ed.pages.pages.forEach((p, n) => { for (const [b, lo, , y] of p.f) if (lo === 0 && ed.view.state.doc.child(b).attrs.bookmark) o.push(h('i.flag', { style: `top:${ed.bodyTop(n) + y + 3}px` })) })
  fill(lane, o)
}
/** Every page as fixed lines, so paper breaks exactly where the screen does. */
function printed() {
  const g = ed.geometry(), out = h('div'), n = numbered(), doc = ed.view.state.doc, lines = new Map()
  const add = (...kids) => out.append(h('div.sheet', {}, ...kids))
  if (!titleEmpty()) add(titleSheet(S.title))
  ed.pages.pages.forEach((p, i) => add(...furniture(p, i, n), ...p.f.flatMap(([b, lo, hi, y]) => {
    if (!lines.has(b)) lines.set(b, ed.layout.lines(doc.child(b)))
    return lines.get(b).slice(lo, hi).map((e, j) => { e.classList.add('placed'); e.style.top = `${g.top + y + j * setup.line}px`; return e })
  })))
  return `<style>${kindCSS}</style><div class="paper" style="--w:${g.width}px;--h:${g.height}px;--binding:${g.binding}px;--outer:${g.outer}px">${out.innerHTML}</div>`
}

// MARK: frame

let panes, pane, paneFrame, menu, toolbar, line, navigator, scroller, frame, stack, sheets, lane, pageHost, cardsView, titleView, welcome, bar, side, finder, popup
function build() {
  toolbar = h('header.toolbar'); line = h('div.timeline'); navigator = h('nav.navigator'); sheets = h('div.sheets', { 'aria-hidden': 'true' }); lane = h('div.lanes', { 'aria-hidden': 'true' }); pageHost = h('div.page-host')
  stack = h('div.stack', {}, sheets, lane, pageHost); frame = h('div.frame', {}, stack); scroller = h('div.scroller', {}, frame)
  cardsView = h('div.cards'); titleView = h('div.title-view'); welcome = h('div.welcome'); bar = h('footer.bar'); side = h('aside.side'); finder = h('div.finder', { hidden: true }); popup = h('div.popup', { role: 'listbox', hidden: true, dir: 'rtl' })
  paneFrame = h('div.frame'); pane = h('div.pane', { hidden: true, 'aria-label': L('عرض للقراءة', 'Reading view') }, paneFrame); panes = h('div.panes', {}, scroller, pane); menu = h('div.menu', { role: 'menu', hidden: true }); document.body.append(menu)
  pane.addEventListener('scroll', drawPane); pane.addEventListener('click', paneClick)
  addEventListener('mousedown', e => { if (!menu.contains(e.target)) menu.hidden = true }, true)
  $('#app').replaceChildren(toolbar, line, h('div.main', {}, navigator, h('main.centre', {}, finder, panes, cardsView, titleView, bar), side), welcome); document.body.append(popup)
  scroller.addEventListener('scroll', () => hidePopup())
  scroller.addEventListener('mousedown', e => { if (e.target === scroller || e.target === frame) { e.preventDefault(); ed.view.focus() } })
  scroller.addEventListener('wheel', e => { if (e.ctrlKey) { e.preventDefault(); setZoom(shown * Math.exp(-e.deltaY / 400)) } }, { passive: false })
  pageHost.addEventListener('keydown', popupKeys, true)
  addEventListener('blur', () => hidePopup())
  addEventListener('keydown', e => { if (e.key === 'Escape') { if (!menu.hidden) menu.hidden = true; else if (!finder.hidden) closeFind(); else if (S.focus) command('focus') } })
  let depth = 0
  const over = on => document.body.classList.toggle('dropping', on), files = e => e.dataTransfer?.types.includes('Files')
  addEventListener('dragenter', e => { if (files(e)) { depth++; over(true) } })
  addEventListener('dragleave', e => { if (files(e) && --depth <= 0) { depth = 0; over(false) } })
  addEventListener('dragover', e => { if (files(e)) e.preventDefault() })
  addEventListener('drop', e => { if (!files(e)) return; e.preventDefault(); e.stopPropagation(); depth = 0; over(false); if (e.dataTransfer.files[0]) host.drop(e.dataTransfer.files[0]) }, true)
}
function setMode(m, still) {
  S.mode = m; document.body.dataset.mode = m; hidePopup(); if (m !== 'write' && !finder.hidden) closeFind()
  if (m === 'cards') drawCards(); if (m === 'title') drawTitle()
  refresh(true); tell(); if (m === 'write') { ed.view.focus(); if (!still) requestAnimationFrame(() => ed.view.dispatch(ed.view.state.tr.scrollIntoView())) }
}
function refresh(all) {
  const c = document.body.classList; c.toggle('focus', S.focus); c.toggle('white', S.view.white); c.toggle('typewriter', S.typewriter); c.toggle('no-nav', !S.view.nav); c.toggle('no-timeline', !S.view.timeline); c.toggle('no-side', S.panel === 'none')
  document.documentElement.lang = lang; document.documentElement.dir = lang === 'en' ? 'ltr' : 'rtl'
  if (S.mode === 'welcome') { drawWelcome(); return }
  if (all) { drawToolbar(); drawSheets(); drawSide() }
  pane.hidden = !S.split || S.mode !== 'write' || S.focus
  drawTimeline(); drawNavigator(); drawBar(); drawLane(); drawPane()
}

function drawToolbar() {
  const b = (id, label, on, key) => h('button.tool' + (on ? '.on' : ''), { type: 'button', 'data-cmd': id, title: label + (key ? `  (${key})` : ''), 'aria-pressed': on == null ? null : String(!!on), onmousedown: e => e.preventDefault(), onclick: () => command(id) }, icon(id.split(':')[0]), h('span', {}, label))
  const kind = h('select.kind', { 'aria-label': L('العنصر', 'Element'), onchange: e => { ed.setKind(e.target.value) } }, setup.kinds.map(k => h('option', { value: k.id }, L(k.ar, k.en))))
  kind.value = ed.kind
  const mode = (id, label) => h('button', { type: 'button', 'aria-pressed': String(S.mode === id), onclick: () => command(id) }, icon(id), h('span', {}, label))
  const seg = (title, ...parts) => h('div.seg', { role: 'group', 'aria-label': title }, h('div', {}, parts.map(([id, pic, label, key, flip]) => h('button', { type: 'button', 'data-cmd': id, title: label + (key ? `  (${key})` : ''), 'aria-label': label, onmousedown: e => e.preventDefault(), onclick: () => command(id) }, flip ? Object.assign(icon(pic), { className: 'icon flip' }) : icon(pic)))), h('span', { 'aria-hidden': 'true' }, title))
  fill(toolbar,
    h('div.group', {}, b('nav', L('المشاهد', 'Scenes'), S.view.nav, 'Ctrl+L'),
      seg(L('تراجع وإعادة', 'Undo, Redo'), ['undo', 'undo', L('تراجع', 'Undo'), 'Ctrl+Z', true], ['redo', 'redo', L('إعادة', 'Redo'), 'Ctrl+Y', true]),
      seg(L('النمط', 'Styles'), ['bold', 'bold', L('عريض', 'Bold'), 'Ctrl+B'], ['underline', 'underline', L('تحته خط', 'Underline'), 'Ctrl+U'], ['strike', 'strike', L('يتوسطه خط', 'Strikethrough'), 'Ctrl+Shift+X']),
      h('div.seg', {}, h('div', {}, kind), h('span', { 'aria-hidden': 'true' }, L('العنصر', 'Element'))),
      seg(L('العلامات', 'Bookmarks'), ['mark:-1', 'before', L('العلامة السابقة', 'Previous bookmark'), 'Shift+F2', true], ['mark:0', 'bookmark', L('ضع علامة أو أزلها', 'Add or remove bookmark'), 'Ctrl+F2'], ['mark:1', 'after', L('العلامة التالية', 'Next bookmark'), 'F2', true])),
    h('div.modes', { role: 'group', 'aria-label': L('العرض', 'View') }, mode('title', L('العنوان', 'Title')), mode('write', L('الكتابة', 'Write')), mode('cards', L('البطاقات', 'Cards'))),
    h('div.group.end', {}, b('split', L('تقسيم', 'Split'), S.split, 'Ctrl+\\'), b('show', L('إظهار', 'Show')), b('typewriter', L('آلة كاتبة', 'Typewriter'), S.typewriter), b('checker', L('المدقق', 'Checker'), S.panel === 'checker', 'Ctrl+K'), b('stats', L('إحصاءات', 'Statistics'), S.panel === 'stats'), b('focus', L('تركيز', 'Focus'), S.focus, 'Ctrl+Shift+D'), b('share:pdf', 'PDF', null, 'Ctrl+E')))
}
function syncTools() {
  const k = toolbar.querySelector('.kind'); if (k && k.value !== ed.kind) k.value = ed.kind
  const st = ed.view.state, marks = st.storedMarks || st.selection.$from.marks(), takes = ed.kinds[ed.kind].emphasis
  for (const m of ['bold', 'underline', 'strike']) {
    const { from, to, empty } = st.selection, on = empty ? marks.some(x => x.type.name === m) : st.doc.rangeHasMark(from, to, st.schema.marks[m]), e = toolbar.querySelector(`[data-cmd=${m}]`)
    if (e) { e.classList.toggle('on', on); e.setAttribute('aria-pressed', String(on)); e.disabled = S.mode !== 'write' || (empty && !takes) }
  }
  if (k) k.disabled = S.mode !== 'write'
  const f = toolbar.querySelector('[data-cmd="mark:0"]'); if (f) f.classList.toggle('on', S.mode === 'write' && ed.block().node.attrs.bookmark)
}
/** What can be shown or hidden, in one place. */
function showMenu() {
  if (!menu.hidden) { menu.hidden = true; return }
  const v = S.view, item = (id, label, on) => h('button', { type: 'button', role: 'menuitemcheckbox', 'aria-checked': String(!!on), onclick: () => { menu.hidden = true; command(id) } }, label)
  fill(menu, item('nav', L('قائمة المشاهد', 'Scene list'), v.nav), item('timeline', L('الخط الزمني', 'Timeline'), v.timeline), item('sceneNumbers', L('ترقيم المشاهد', 'Scene numbers'), settings().sceneNumbers), item('white', L('ورق أبيض دائمًا', 'Always white paper'), v.white))
  const r = toolbar.querySelector('[data-cmd=show]').getBoundingClientRect(); menu.hidden = false
  menu.style.top = r.bottom + 4 + 'px'; menu.style.left = Math.max(4, Math.min(innerWidth - menu.offsetWidth - 4, lang === 'en' ? r.left : r.right - menu.offsetWidth)) + 'px'
}

// MARK: split view

/** A second look at the script beside the one being written. Only the pages in sight are built. */
let paneScale = 1, paneSheets = new Map()
function drawPane() {
  if (pane.hidden) return
  const g = ed.geometry(), P = ed.pages.pages, step = g.height + GAP, doc = ed.view.state.doc, n = numbered(), was = paneScale
  paneScale = Math.min(1.4, Math.max(0.4, (pane.clientWidth - 32) / g.width))
  paneFrame.style.width = g.width * paneScale + 'px'; paneFrame.style.height = (P.length * step - GAP) * paneScale + 'px'
  if (Math.abs(was - paneScale) > 0.001) pane.scrollTop *= paneScale / was
  const a = Math.max(0, Math.floor(pane.scrollTop / paneScale / step) - 1), z = Math.min(P.length - 1, Math.ceil((pane.scrollTop + pane.clientHeight) / paneScale / step))
  for (const [i, s] of paneSheets) if (i < a || i > z) { s.e.remove(); paneSheets.delete(i) }
  for (let i = a; i <= z; i++) {
    const p = P[i], nodes = p.f.map(f => doc.child(f[0])), key = JSON.stringify([p, i, settings(), p.f.map(f => n.get(f[0]))]), old = paneSheets.get(i)
    if (!(old && old.key === key && old.nodes.every((x, j) => x === nodes[j]) && old.nodes.length === nodes.length)) {
      const e = h('div.sheet', {}, furniture(p, i, n), p.f.map(([, lo, hi, y], j) => {
        const x = ed.layout.element(nodes[j].attrs.kind, Layout.runs(nodes[j])); x.style.color = 'var(--text)'; x.style.whiteSpace = 'pre-wrap'; if (lo) x.style.top = -lo * setup.line + 'px'
        return lo || hi < ed.layout.cache.get(nodes[j]) ? h('div.clip', { style: `top:${g.top + y}px;height:${(hi - lo) * setup.line}px` }, x) : h('div.clip', { style: `top:${g.top + y}px;overflow:visible` }, x)
      }), p.f.filter((f, j) => f[1] === 0 && nodes[j].attrs.bookmark).map(f => h('i.flag', { style: `top:${g.top + f[3] + 3}px` })))
      e.style.transformOrigin = '0 0'; old?.e.remove(); paneFrame.append(e); paneSheets.set(i, { e, key, nodes })
    }
    const e = paneSheets.get(i).e; e.style.top = i * step * paneScale + 'px'; e.style.transform = `scale(${paneScale})`
  }
}
function paneClick(e) {
  const g = ed.geometry(), at = (e.clientY - paneFrame.getBoundingClientRect().top) / paneScale, p = ed.pages.pages[Math.floor(at / (g.height + GAP))]; if (!p) return
  const y = at % (g.height + GAP) - g.top, f = p.f.filter(f => f[3] <= y).at(-1) || p.f[0]; ed.go(f[0]); reveal(f[0])
}

function drawTimeline() {
  if (!S.view.timeline || S.mode === 'title' || S.focus) return
  const P = ed.pages.pages.length, at = p => (p / P * 100).toFixed(3) + '%', w = line.clientWidth || 1200, step = [1, 2, 5, 10, 20, 50].find(s => s * w / P >= 34) || 100, here = sceneIndex(), p = ed.place(), o = []
  for (let i = 0; i < P; i++) if (i % step === 0 || P < 200) o.push(h('i.mark' + (i % step ? '' : '.major'), { style: `inset-inline-start:${at(i)}` }, i % step ? '' : num(i + 1)))
  scenes().forEach((s, i) => o.push(h(`button.span.${s.part}.c${color(s)}` + (i === here ? '.here' : ''), { type: 'button', tabIndex: -1, title: s.text, style: `inset-inline-start:${at(s.start)};width:calc(${at(s.length)} - 1.5px)`, onclick: () => openScene(i) }, s.location || s.text)))
  o.push(h('i.now', { style: `inset-inline-start:${at(p.page + Math.min(1, p.y / setup.bodyHeight))}` }))
  fill(line, h('div.track', {}, o))
}
const color = s => ed.view.state.doc.maybeChild(s.block)?.attrs.color || 0

let navKey = ''
function drawNavigator() {
  if (!S.view.nav || S.focus) return
  const all = scenes(), here = S.mode === 'title' ? -1 : sceneIndex(), key = JSON.stringify([lang, S.title.title, S.mode === 'title', all.map(s => [s.text, Math.floor(s.start), s.eighths, color(s)])])
  if (key !== navKey) {
    navKey = key
    fill(navigator,
      h('button.title-row' + (S.mode === 'title' ? '.on' : ''), { type: 'button', onclick: () => command('title') }, icon('title'), h('span.two', {}, h('b', { dir: 'auto' }, S.title.title || L('أضف صفحة عنوان', 'Add a title page')), h('small', {}, L('صفحة العنوان', 'Title Page')))),
      h('h2', {}, L('المشاهد', 'Scenes'), h('small', {}, num(all.length))),
      all.length ? null : h('p.empty', {}, L('اكتب «داخلي.» أو «خارجي.» في أول السطر ليبدأ مشهد جديد.', 'Type داخلي. or خارجي. at the start of a line to begin a scene.')),
      h('div.rows', {}, all.map((s, i) => h('button.row', { type: 'button', title: s.text, onclick: () => openScene(i) },
        h('span.no', {}, num(i + 1), icon(s.part)),
        h('span.two', {}, h('b', { dir: 'rtl' }, s.location || s.text || L('بلا عنوان', 'Untitled')), h('small', {}, h('span', {}, [s.place, s.time].filter(Boolean).join('، ')), h('span', {}, L('ص ' + num(Math.floor(s.start) + 1), 'p. ' + (Math.floor(s.start) + 1))))),
        color(s) ? h('i.dot.c' + color(s)) : null))))
  }
  navigator.querySelectorAll('.row').forEach((e, i) => { const on = i === here; if (on !== e.classList.contains('on')) { e.classList.toggle('on', on); if (on) e.scrollIntoView({ block: 'nearest' }) } })
}
function openScene(i) { if (!scenes()[i]) return; if (S.mode !== 'write') setMode('write'); ed.go(scenes()[i].block); reveal(scenes()[i].block) }
function reveal(b) { const s = shown * 4 / 3; scroller.scrollTop = Math.max(0, ed.place(b).top * s - scroller.clientHeight * 0.25) }

function drawBar() {
  if (S.mode !== 'write') return
  const k = ed.kind, empty = ed.block().text === '', hint = (sym, key) => { const n = ed.kinds[ed.kinds[k][key][empty ? 1 : 0][1]]; return h('span.hint', {}, h('kbd', {}, sym), L(n.ar, n.en)) }
  const p = ed.place(), z = Math.round(shown * 100)
  if (!bar.firstChild || bar.dataset.lang !== lang) {
    bar.dataset.lang = lang
    fill(bar, h('div.kinds', {}, setup.kinds.map((x, i) => h('button', { type: 'button', 'data-kind': x.id, title: `${L(x.ar, x.en)}  (Ctrl+${i + 1})`, onmousedown: e => e.preventDefault(), onclick: () => ed.setKind(x.id) }, L(x.ar, x.en)))), h('div.hints'), h('span.count'),
      h('input.zoom', { type: 'range', min: 50, max: 300, value: z, 'aria-label': L('التكبير', 'Zoom'), title: L('ملء العرض: Ctrl+9', 'Fit width: Ctrl+9'), oninput: e => setZoom(e.target.value / 100) }), h('span.percent'))
  }
  bar.querySelectorAll('[data-kind]').forEach(e => { const on = e.dataset.kind === k; e.classList.toggle('on', on); e.setAttribute('aria-pressed', String(on)) })
  fill(bar.querySelector('.hints'), hint('⏎', 'enter'), hint('⇥', 'tab'))
  bar.querySelector('.count').textContent = L(`صفحة ${num(p.page + 1)} من ${num(ed.pages.pages.length)}`, `Page ${p.page + 1} of ${ed.pages.pages.length}`)
  bar.querySelector('.zoom').value = z; bar.querySelector('.percent').textContent = L('٪' + num(z), z + '%')
}
function setZoom(z) {
  z = Math.min(3, Math.max(0.5, z)); const mid = (scroller.scrollTop + scroller.clientHeight / 2) / shown
  S.view.zoom = shown = z; wide = z > fitZoom() + 0.01; size(); sideways(); scroller.scrollTop = mid * z - scroller.clientHeight / 2; hidePopup(); drawBar(); later('view', () => host.view(S.view), 400)
}
const fitZoom = () => (scroller.clientWidth - 40) / (ed.geometry().width * 4 / 3)
/** The page shrinks to fit beside open panels, unless the writer chose a size larger than the window. */
let wide = false
const sideways = () => { scroller.style.overflowX = shown > fitZoom() + 0.01 ? 'auto' : 'hidden' }
function fit() {
  if (S.mode !== 'write' || !scroller.clientWidth) return
  const z = wide ? S.view.zoom : Math.max(0.5, Math.min(S.view.zoom, fitZoom())); if (Math.abs(z - shown) < 0.002) return
  const at = scroller.scrollTop / shown; shown = z; size(); sideways(); scroller.scrollTop = at * z; hidePopup(); drawBar()
}

// MARK: checker and statistics

function check() { const id = S.version; worker.postMessage({ id, blocks: ed.blocks().map(b => [b.kind, b.text]) }) }
function checked(e) {
  if (e.data.id !== S.version) return
  S.check = e.data; S.openingWords ??= e.data.overview.words; drawSide()
}
function drawSide() {
  const { issues, characters, overview: o } = S.check, heading = (t, n) => h('h2', {}, t, h('small', {}, num(n))), top = side.querySelector('.scroll')?.scrollTop || 0
  if (S.panel === 'checker') {
    const doc = ed.view.state.doc, fixes = issues.filter(i => i.fix != null).length
    fill(side, heading(L('المدقق', 'Checker'), issues.length),
      issues.length ? null : h('p.empty', {}, L('السيناريو مطابق للمعيار.', 'This script follows the standard.')),
      fixes ? h('button.button', { type: 'button', onclick: () => command('fixAll') }, L(`تصحيح ${num(fixes)} تلقائيًا`, `Fix ${fixes} automatically`)) : null,
      h('div.scroll', {}, issues.map(i => { const lv = ['error', 'warning', 'info'][i.severity]; return h('div.issue.' + lv, { onclick: () => { if (S.mode !== 'write') setMode('write'); if (i.block < ed.view.state.doc.childCount) { ed.go(i.block, true); reveal(i.block) } } },
        icon(lv, [L('خطأ', 'Error'), L('تنبيه', 'Warning'), L('ملاحظة', 'Note')][i.severity]),
        h('div', {}, h('b', { dir: 'rtl' }, doc.maybeChild(i.block)?.textContent || '…'), h('p', {}, L(i.ar, i.en)), i.fix != null ? h('button.link', { type: 'button', onclick: e => { e.stopPropagation(); ed.setText(i.block, i.fix, true) } }, L('تصحيح', 'Fix')) : null)) })))
  } else if (S.panel === 'stats' && o) {
    const row = (l, n) => h('div.stat', {}, l, h('b', {}, num(n))), split = (a, x, b, y) => h('div.split', {}, h('div', {}, h('span', {}, `${a} ${num(x)}`), h('span', {}, `${b} ${num(y)}`)), h('div.two-bar', { 'aria-hidden': 'true' }, h('i', { style: `width:${x / Math.max(1, x + y) * 100}%` }), h('i')))
    const most = Math.max(1, characters[0]?.words || 1)
    fill(side, h('div.scroll', {}, heading(L('الإحصاءات', 'Statistics'), o.words),
      h('div.stats', {}, row(L('الصفحات', 'Pages'), ed.pages.pages.length), row(L('المشاهد', 'Scenes'), o.scenes), row(L('كلمات هذه الجلسة', 'Words this session'), Math.max(0, o.words - S.openingWords)),
        split(L('حوار', 'Dialogue'), o.dialogue, L('وصف', 'Action'), o.action), split(L('داخلي', 'Interior'), o.interior, L('خارجي', 'Exterior'), o.exterior), split(L('نهار', 'Day'), o.day, L('ليل', 'Night'), o.night)),
      heading(L('الشخصيات', 'Characters'), characters.length),
      characters.length ? null : h('p.empty', {}, L('تظهر هنا كل شخصية بمجرد أن تتكلم.', 'Each character appears here once they speak.')),
      characters.map(c => h('div.person', {}, h('b', { dir: 'rtl' }, c.name), h('i', { 'aria-hidden': 'true', style: `width:${Math.max(1, c.words / most * 100)}%` }), h('small', {}, L(`${num(c.words)} كلمة، ${num(c.speeches)} مرة كلام، ${num(c.scenes)} مشهد`, `${c.words} words, ${c.speeches} speeches, ${c.scenes} scenes`))))))
  } else fill(side)
  const sc = side.querySelector('.scroll'); if (sc) sc.scrollTop = top
}

// MARK: cards

function drawCards() {
  const all = scenes(), doc = ed.view.state.doc; let from = null
  const move = (a, b) => { ed.replaceAll(engine('moveScene', { script: script(), from: a, to: b })); drawCards() }
  fill(cardsView, all.length ? null : h('p.empty', {}, L('لا توجد مشاهد بعد.', 'No scenes yet.')), h('div.grid', {}, all.map((s, i) => {
    const n = doc.child(s.block).attrs, card = h('article.card.c' + n.color, {
      draggable: true, tabIndex: 0, 'aria-label': s.text,
      ondragstart: e => { if (e.target !== card) return; from = i; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/x-scene', String(i)); card.classList.add('lifted') },
      ondragend: () => { from = null; cardsView.querySelectorAll('.lifted,.target').forEach(x => x.classList.remove('lifted', 'target')) },
      ondragover: e => { if (from != null) { e.preventDefault(); if (from !== i) card.classList.add('target') } }, ondragleave: () => card.classList.remove('target'),
      // Dropping on a later card places the scene after it.
      ondrop: e => { if (from == null) return; e.preventDefault(); const a = from; from = null; if (a !== i) move(a, a < i ? i + 1 : i) },
      onkeydown: e => { if (e.target !== card) return; const back = lang === 'en' ? 'ArrowLeft' : 'ArrowRight', on = lang === 'en' ? 'ArrowRight' : 'ArrowLeft'
        if (e.key === 'Enter') openScene(i); if (e.altKey && e.key === back && i > 0) { e.preventDefault(); move(i, i - 1); cardsView.querySelectorAll('.card')[i - 1]?.focus() } if (e.altKey && e.key === on && i < all.length - 1) { e.preventDefault(); move(i, i + 2); cardsView.querySelectorAll('.card')[i + 1]?.focus() } },
    },
    h('header', { ondblclick: () => openScene(i) }, h('span', {}, num(i + 1)), h('b', { dir: 'rtl' }, s.text || L('بلا عنوان', 'Untitled'))),
    h('textarea', { value: n.synopsis, dir: 'auto', placeholder: L('ماذا يحدث في هذا المشهد؟', 'What happens in this scene?'), 'aria-label': L('ملخص المشهد', 'Synopsis'), oninput: e => ed.setMeta(n.id, { synopsis: e.target.value }), onfocus: () => { card.draggable = false }, onblur: () => { card.draggable = true } }),
    h('footer', {}, h('span.colors', {}, [0, 1, 2, 3, 4, 5].map(c => h('button.dot.c' + c + (n.color === c ? '.on' : ''), { type: 'button', 'aria-label': L('لون ' + num(c + 1), 'Colour ' + (c + 1)), 'aria-pressed': String(n.color === c), onclick: () => { ed.setMeta(n.id, { color: c }); card.className = 'card c' + c; card.querySelectorAll('.dot').forEach((d, j) => { d.classList.toggle('on', j === c); d.setAttribute('aria-pressed', String(j === c)) }) } }))),
      h('button.link', { type: 'button', onclick: () => openScene(i) }, L('افتح', 'Open')), h('small', {}, L(s.eighthsAr + ' صفحة', s.eighthsEn + ' pp'))))
    return card
  })))
}

// MARK: title page

function drawTitle() {
  const t = S.title, sheet = h('div.sheet.titled'), wrap = h('div.preview', {}, h('div.preview-frame', {}, sheet))
  const draw = () => { const g = ed.geometry(), s = Math.min((wrap.clientWidth - 64) / g.width, (wrap.clientHeight - 56) / g.height); if (s <= 0) return
    wrap.firstChild.style.cssText = `width:${g.width * s}px;height:${g.height * s}px`; sheet.style.transform = `scale(${s})`
    fill(sheet, titleEmpty() ? titleSheet({ ...emptyTitle(), title: 'العنوان', format: 'سيناريو فيلم', writers: ['اسم الكاتب'], draft: 'المسودة الأولى' }, true) : titleSheet(t)) }
  const set = (k, v) => { t[k] = v; const lead = titleEmpty() ? 0 : 1; if (lead !== ed.lead) { ed.lead = lead; ed.repaginate() } drawSheets(); drawNavigator(); draw(); changed() }
  const label = (l, e) => h('label', {}, h('span', {}, l), e)
  const field = (l, k, hint, area) => label(l, h(area ? 'textarea' : 'input', { value: t[k], dir: 'auto', placeholder: hint || '', oninput: e => set(k, e.target.value) }))
  const team = h('fieldset', { hidden: t.writers.length < 2 }, [[true, L('فريق واحد (&)', 'As a team (&)')], [false, L('كلٌّ على حدة (و)', 'Separately (و)')]].map(([v, l]) => h('label.radio', {}, h('input', { type: 'radio', name: 'team', checked: t.writersAreTeam === v, onchange: () => set('writersAreTeam', v) }), l)))
  const credit = h('select', { onchange: e => set('credit', e.target.value) }, [...new Set([...credits, t.credit])].map(c => h('option', { value: c }, c))); credit.value = t.credit
  fill(titleView, h('form', { onsubmit: e => e.preventDefault() }, h('h1', {}, L('صفحة العنوان', 'Title Page')),
    field(L('العنوان', 'Title'), 'title'), field(L('النوع', 'Kind'), 'format', 'سيناريو فيلم قصير'), label(L('الصفة', 'Credit'), credit),
    label(L('الكتّاب، بينهم فاصلة', 'Writers, separated by commas'), h('input', { value: t.writers.join('، '), dir: 'auto', oninput: e => { set('writers', e.target.value.split(/[,،]/).map(x => x.trim()).filter(Boolean)); team.hidden = t.writers.length < 2 } })), team,
    field(L('مأخوذ عن', 'Based on'), 'basedOn'), field(L('المسودة', 'Draft'), 'draft', 'المسودة الأولى'), field(L('التاريخ', 'Date'), 'date'), field(L('للتواصل', 'Contact'), 'contact', '', true),
    h('button.button.big', { type: 'button', onclick: () => command('write') }, L('إلى السيناريو', 'Go to the script'))), wrap)
  drawTitle.watch?.disconnect(); drawTitle.watch = new ResizeObserver(draw); drawTitle.watch.observe(wrap); draw()
}

// MARK: welcome

function drawWelcome() {
  const act = (i, l, f) => h('button.act', { type: 'button', onclick: f }, icon(i), l), file = p => p.split(/[\\/]/).pop().replace(/\.[^.]+$/, '')
  fill(welcome, h('div.start', {}, h('h1', { lang: 'ar' }, 'ورق'), h('p', {}, L('السيناريو العربي بمعيار واحد.', 'Arabic screenplays, one standard.')),
    act('pen', L('سيناريو جديد', 'New script'), () => load({ blank: true })), act('import', L('استيراد من وورد أو PDF أو فاينل درافت', 'Import from Word, PDF or Final Draft'), () => host.do('import')), act('folder', L('فتح…', 'Open…'), () => host.do('open')),
    h('small', {}, L('أو أفلت ملفًا هنا.', 'Or drop a file here.'), h('span', { dir: 'ltr' }, S.app))),
  h('div.recent', {}, h('h2', {}, L('الأخيرة', 'Recent')), S.recent.length ? S.recent.slice(0, 8).map(p => h('button', { type: 'button', title: p, dir: 'auto', onclick: () => host.do('recent', p) }, file(p))) : h('p.empty', {}, L('لا شيء بعد.', 'Nothing yet.'))))
}

// MARK: suggestions

let items = [], pick = -1
function hidePopup() { popup.hidden = true; items = [] }
function suggest(typed) {
  const b = ed.block(), s = ed.view.state.selection
  if (!typed || S.mode !== 'write' || !s.empty || s.from !== b.to || !document.hasFocus()) return hidePopup()
  items = engine('suggest', { index: ed.index }); if (!items.length) return hidePopup()
  pick = b.text ? 0 : -1
  const c = ed.view.coordsAtPos(s.from); popup.hidden = false; drawPopup()
  const w = popup.offsetWidth, hgt = popup.offsetHeight
  popup.style.left = Math.min(Math.max(4, c.right - w + 10), innerWidth - w - 4) + 'px'; popup.style.top = (c.bottom + 6 + hgt > innerHeight ? c.top - hgt - 6 : c.bottom + 6) + 'px'
}
function drawPopup() { fill(popup, items.map((s, i) => h('div', { role: 'option', 'aria-selected': String(i === pick), onmousedown: e => { e.preventDefault(); ed.accept(s) } }, s.label))) }
function popupKeys(e) {
  if (popup.hidden || e.ctrlKey || e.altKey || e.metaKey || e.isComposing) return
  const stop = () => { e.preventDefault(); e.stopPropagation() }
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { stop(); const d = e.key === 'ArrowDown' ? 1 : -1; pick = pick < 0 ? (d > 0 ? 0 : items.length - 1) : (pick + d + items.length) % items.length; drawPopup() } else if (e.key === 'Escape') { stop(); hidePopup() } else if ((e.key === 'Enter' || e.key === 'Tab') && !e.shiftKey && pick >= 0) { stop(); ed.accept(items[pick]) }
}

// MARK: find

function openFind() {
  if (S.mode !== 'write') setMode('write')
  const count = h('span.found-count'), show = f => { count.textContent = f.query ? L(`${num(f.now + 1)} من ${num(f.list.length)}`, `${f.now + 1} of ${f.list.length}`) : ''; requestAnimationFrame(() => pageHost.querySelector('.found.now')?.scrollIntoView({ block: 'center' })) }
  const q = h('input', { type: 'text', dir: 'auto', value: ed.found.query, placeholder: L('بحث', 'Find'), 'aria-label': L('بحث', 'Find'), oninput: () => show(ed.find(q.value)), onkeydown: e => { if (e.key === 'Enter') { e.preventDefault(); show(ed.find(q.value, e.shiftKey ? -1 : 1)) } } })
  const r = h('input', { type: 'text', dir: 'auto', placeholder: L('استبدال بـ', 'Replace with'), 'aria-label': L('استبدال بـ', 'Replace with') })
  const b = (i, l, f) => h('button.tool', { type: 'button', title: l, 'aria-label': l, onclick: f }, icon(i))
  finder.hidden = false
  fill(finder, q, count, b('up', L('السابق', 'Previous'), () => show(ed.find(q.value, -1))), b('down', L('التالي', 'Next'), () => show(ed.find(q.value, 1))), r,
    h('button.button', { type: 'button', onclick: () => { ed.replaceFound(r.value, false); show(ed.find(q.value)) } }, L('استبدال', 'Replace')), h('button.button', { type: 'button', onclick: () => { ed.replaceFound(r.value, true); show(ed.find(q.value)) } }, L('استبدال الكل', 'Replace All')), b('close', L('إغلاق', 'Close'), closeFind))
  q.focus(); q.select(); if (q.value) show(ed.find(q.value))
}
function closeFind() { finder.hidden = true; ed.find(''); ed.view.focus() }

// MARK: commands

function configure(k, v) { ed.settings[k] = v; ed.repaginate(); changed(); refresh(true); if (S.mode === 'cards') drawCards(); if (S.mode === 'title') drawTitle() }
const typing = () => { const a = document.activeElement; return a && /^(INPUT|TEXTAREA)$/.test(a.tagName) }
function command(id) {
  const [c, arg] = id.split(':'), v = S.view, keep = () => { host.view(v); refresh(true); tell() }
  if (c === 'lang') { lang = arg; navKey = ''; if (S.mode === 'title') drawTitle(); if (S.mode === 'cards') drawCards(); refresh(true); tell(); return }
  if (S.mode === 'welcome') return
  switch (c) {
    case 'save': return save()
    case 'saveAs': return save({ as: true })
    case 'export': return exportAs(arg)
    case 'share': return exportAs('pdf')
    case 'print': return host.print({ html: printed(), paper: ed.geometry() })
    case 'undo': case 'redo': if (typing()) document.execCommand(c); else { ed[c](); if (S.mode === 'cards') drawCards() } return
    case 'bold': case 'underline': case 'strike': if (S.mode === 'write' && !typing()) ed.mark(c); return
    case 'find': return openFind()
    case 'show': return showMenu()
    case 'mark': { if (S.mode !== 'write') setMode('write'); if (arg === '0') { ed.toggleBookmark(); return } const i = ed.bookmark(+arg); if (i >= 0) { ed.go(i); reveal(i) } return }
    case 'split': S.split = !S.split; if (S.focus) S.focus = false; if (S.mode !== 'write') setMode('write'); wide = false; refresh(true); if (S.split) { pane.scrollTop = scroller.scrollTop / shown * paneScale * 0.75; drawPane() } return tell()
    case 'kind': if (S.mode === 'write') ed.setKind(arg); return
    case 'title': case 'write': case 'cards': return setMode(c)
    case 'nav': case 'timeline': case 'white': v[c] = !v[c]; navKey = ''; return keep()
    case 'typewriter': case 'focus': S[c] = !S[c]; navKey = ''; if (c === 'focus' && S.focus && S.mode !== 'write') setMode('write'); refresh(true); tell(); if (S.mode === 'write') { ed.view.focus(); centre() } return
    case 'checker': case 'stats': S.panel = S.panel === c ? 'none' : c; return refresh(true)
    case 'sceneNumbers': case 'pageMarks': return configure(c, !settings()[c])
    case 'paper': case 'digits': return configure(c, arg)
    case 'fixAll': { const r = engine('fixAll'), n = ed.view.state.doc.childCount; if (!r.count || r.blocks.length !== n) return; ed.setAll(r.blocks); return }
    case 'zoomIn': return setZoom(Math.round(shown * 10 + 1) / 10)
    case 'zoomOut': return setZoom(Math.round(shown * 10 - 1) / 10)
    case 'zoomReset': return setZoom(1)
    case 'zoomFit': return setZoom(fitZoom())
  }
}
function centre() { if (!S.typewriter || S.mode !== 'write') return; const c = ed.view.coordsAtPos(ed.view.state.selection.head), b = scroller.getBoundingClientRect(); scroller.scrollTop += (c.top + c.bottom) / 2 - (b.top + b.height / 2) }

// MARK: start

async function start() {
  build()
  const [e, info] = await Promise.all([loadEngine('engine.wasm'), host.ready(), ...['Amiri', 'Reem Kufi', 'Aref Ruqaa'].flatMap(f => ['400', '700'].map(w => document.fonts.load(`${w} 15px "${f}"`, 'ورق')))])
  engine = e; setup = engine('setup'); lang = info.prefs.lang; S.recent = info.recent; S.app = info.version; Object.assign(S.view, info.prefs.view)
  const css = setup.kinds.map(k => `.b.${k.id}{font-family:"${k.font}";font-size:${k.size}px;font-weight:${k.bold ? 700 : 400};margin-top:${k.before}px;padding-right:${k.start}px;padding-left:${k.end}px}`).join('')
  kindCSS = css; document.head.append(h('style', {}, css + `.script{line-height:${setup.line}px}.measure{width:${setup.bodyWidth}px}`))
  worker = new Worker('dist/check-worker.js'); worker.onmessage = checked
  ed = new Editor(pageHost, engine, setup)
  let drawn = 0
  ed.onChange = () => changed()
  ed.onMove = tr => { if (S.mode === 'welcome') return; if (!tr || tr.docChanged || tr.steps) drawSheets(); syncTools(); cancelAnimationFrame(drawn); drawn = requestAnimationFrame(() => { refresh(); syncTools(); if (tr?.docChanged || tr?.selectionSet) centre() }) }
  ed.onSuggest = suggest
  host.on('cmd', command); host.on('load', load)
  document.body.dataset.mode = 'welcome'
  if (info.load) load(info.load); else refresh()
  new ResizeObserver(() => { if (S.mode !== 'welcome') drawTimeline() }).observe(line)
  new ResizeObserver(fit).observe(scroller); new ResizeObserver(drawPane).observe(pane)
  // For the tests, which drive the app through its own window.
  Object.defineProperty(window, 'waraq', { value: { S, get ed() { return ed }, engine, command, script, printed } })
  document.body.classList.add('ready')
}
start()
