import { Schema, Fragment, Slice } from 'prosemirror-model'
import { EditorState, Plugin, PluginKey, TextSelection } from 'prosemirror-state'
import { EditorView, Decoration, DecorationSet } from 'prosemirror-view'
import { keymap } from 'prosemirror-keymap'
import { baseKeymap, toggleMark } from 'prosemirror-commands'
import { history, undo, redo, closeHistory } from 'prosemirror-history'
import { Layout } from './layout.js'

export const GAP = 28
const pages = new PluginKey('pages'), finds = new PluginKey('finds')
/** Letters that writers type interchangeably count as the same when searching; marks are ignored. */
export function fold(t) {
  let s = ''; const at = []
  for (let i = 0; i < t.length; i++) {
    const c = t[i]; if (/[\u064B-\u0652\u0670\u0640]/.test(c)) continue
    s += /[أإآٱ]/.test(c) ? 'ا' : c === 'ى' ? 'ي' : c === 'ة' ? 'ه' : c.toLowerCase().length === 1 ? c.toLowerCase() : c; at.push(i)
  }
  at.push(t.length); return { s, at }
}
const uid = () => crypto.randomUUID().toUpperCase()

export const schema = new Schema({
  nodes: {
    doc: { content: 'block+' },
    block: {
      content: 'text*', whitespace: 'pre', defining: true,
      attrs: { kind: { default: 'action' }, id: { default: null }, synopsis: { default: '' }, color: { default: 0 }, bookmark: { default: false } },
      toDOM: n => ['p', { class: 'b ' + n.attrs.kind, 'data-kind': n.attrs.kind }, 0],
      parseDOM: [{ tag: 'p[data-kind]', getAttrs: e => ({ kind: e.dataset.kind }), preserveWhitespace: 'full' }],
    },
    text: {},
  },
  marks: {
    bold: { toDOM: () => ['strong', 0], parseDOM: [{ tag: 'strong' }, { tag: 'b' }] },
    underline: { toDOM: () => ['u', 0], parseDOM: [{ tag: 'u' }] },
    strike: { toDOM: () => ['s', 0], parseDOM: [{ tag: 's' }] },
  },
})

/** The writing surface. Every paragraph is one element of the screenplay. */
export class Editor {
  constructor(host, engine, setup) {
    this.host = host; this.engine = engine; this.setup = setup; this.layout = new Layout(engine, setup); this.kinds = this.layout.kind
    this.settings = { paper: 'letter', digits: 'arabic', sceneNumbers: false, pageMarks: true }
    this.lead = 0; this.synced = null; this.onChange = () => {}; this.onMove = () => {}; this.onSuggest = () => {}
    const self = this
    this.plugins = [
      keymap({
        Enter: () => this.step('enter'), Tab: () => this.step('tab'), 'Shift-Tab': () => this.setKind('action'),
        'Shift-Enter': (s, d) => { d(s.tr.insertText('\n').scrollIntoView()); return true },
        'Mod-z': () => this.undo(), 'Mod-y': () => this.redo(), 'Mod-Shift-z': () => this.redo(),
        // Taken here, or the browser's own bold would run as well.
        'Mod-b': () => { this.mark('bold'); return true }, 'Mod-u': () => { this.mark('underline'); return true }, 'Mod-i': () => true,
      }),
      keymap(baseKeymap), history({ newGroupDelay: 700, depth: 2000 }),
      new Plugin({ appendTransaction: (trs, _, s) => (trs.some(t => t.docChanged) ? this.normalise(s) : null) }),
      new Plugin({
        key: pages,
        state: {
          init: (_, s) => self.paginate(s.doc),
          apply: (tr, v, _, s) => (tr.docChanged || tr.getMeta(pages) ? self.paginate(s.doc) : v),
        },
        props: { decorations: s => pages.getState(s).decorations },
      }),
      new Plugin({ key: finds, state: {
        init: () => ({ query: '', now: -1, list: [], decorations: DecorationSet.empty }),
        apply: (tr, v, _, s) => { const m = tr.getMeta(finds); return m || (tr.docChanged && v.query) ? self.search(s.doc, { ...v, ...m }) : v },
      }, props: { decorations: s => finds.getState(s).decorations } }),
      new Plugin({ props: {
        handleTextInput: (v, from, to, text) => this.typed(v, from, to, text),
        handlePaste: (v, e, slice) => this.paste(e, slice),
        clipboardTextSerializer: sl => { const o = []; sl.content.forEach(n => o.push(n.textContent)); return o.join('\n') },
      } }),
    ]
    this.view = new EditorView(host, {
      state: this.state([{ kind: 'action', text: '' }]),
      attributes: { class: 'script', dir: 'rtl', lang: 'ar', spellcheck: 'false', role: 'textbox', 'aria-multiline': 'true' },
      dispatchTransaction: tr => {
        const s = this.view.state.apply(tr); this.view.updateState(s)
        if (tr.docChanged) this.onChange(tr)
        if (tr.docChanged || tr.selectionSet || tr.getMeta(pages)) this.onMove(tr)
        if (tr.docChanged && !tr.getMeta('history$') && !tr.getMeta('quiet')) this.onSuggest(true); else if (tr.selectionSet || tr.docChanged) this.onSuggest(false)
      },
    })
  }

  // MARK: blocks in and out

  node(b) {
    const k = this.kinds[b.kind] ? b.kind : 'action', t = b.text || '', cuts = new Set([0, t.length]), out = []
    const e = this.kinds[k].emphasis ? b.emphasis || [] : []
    for (const x of e) { cuts.add(Math.min(x.start, t.length)); cuts.add(Math.min(x.start + x.length, t.length)) }
    const c = [...cuts].sort((a, b) => a - b)
    for (let i = 0; i + 1 < c.length; i++) {
      const on = e.filter(x => x.start <= c[i] && x.start + x.length >= c[i + 1])
      out.push(schema.text(t.slice(c[i], c[i + 1]), [...(on.some(x => x.bold) ? [schema.mark('bold')] : []), ...(on.some(x => x.underline) ? [schema.mark('underline')] : []), ...(on.some(x => x.strike) ? [schema.mark('strike')] : [])]))
    }
    return schema.node('block', { kind: k, id: k === 'scene' ? b.id || uid() : null, synopsis: b.meta?.synopsis || '', color: b.meta?.color || 0, bookmark: !!b.bookmark }, out)
  }
  doc(blocks) { return schema.node('doc', null, (blocks.length ? blocks : [{ kind: 'action', text: '' }]).map(b => this.node(b))) }
  state(blocks) { const doc = this.doc(blocks); return EditorState.create({ doc, plugins: this.plugins, selection: TextSelection.atStart(doc) }) }
  load(blocks, settings) {
    this.settings = { ...this.settings, ...settings }
    this.view.updateState(this.state(blocks)); this.onMove(); this.onSuggest(false)
  }
  blocks() {
    const o = []
    this.view.state.doc.forEach(n => {
      const b = { kind: n.attrs.kind, text: n.textContent }, e = []; let at = 0
      n.forEach(t => {
        const has = k => t.marks.some(m => m.type.name === k), bold = has('bold'), underline = has('underline'), strike = has('strike')
        if (bold || underline || strike) e.push({ start: at, length: t.nodeSize, bold, underline, strike }); at += t.nodeSize
      })
      if (e.length) b.emphasis = e
      if (n.attrs.bookmark) b.bookmark = true
      if (n.attrs.kind === 'scene') { b.id = n.attrs.id; if (n.attrs.synopsis || n.attrs.color) b.meta = { synopsis: n.attrs.synopsis, color: n.attrs.color } }
      o.push(b)
    })
    return o
  }
  /** Sends the engine only the paragraphs that changed. */
  sync(doc) {
    const old = this.synced; if (old === doc) return
    const n = doc.childCount, m = old ? old.childCount : 0
    let a = 0, z = 0
    while (a < n && a < m && doc.child(a) === old.child(a)) a++
    while (z < n - a && z < m - a && doc.child(n - 1 - z) === old.child(m - 1 - z)) z++
    const blocks = []; for (let i = a; i < n - z; i++) blocks.push([doc.child(i).attrs.kind, doc.child(i).textContent])
    this.engine('patch', { from: a, removed: m - a - z, blocks }); this.synced = doc
  }
  normalise(s) {
    const tr = s.tr, seen = new Set(); let before = null
    s.doc.forEach((n, pos) => {
      const k = this.kinds[n.attrs.kind]
      if (n.attrs.kind === 'scene') {
        // Splitting or pasting a heading copies its identity; every scene needs its own.
        if (!n.attrs.id || seen.has(n.attrs.id)) tr.setNodeMarkup(pos, null, seen.has(n.attrs.id) ? { ...n.attrs, id: uid(), synopsis: '', color: 0 } : { ...n.attrs, id: uid() })
        seen.add(n.attrs.id)
      } else if (n.attrs.id) tr.setNodeMarkup(pos, null, { ...n.attrs, id: null, synopsis: '', color: 0 })
      // Splitting a line copies its attributes. The bookmark stays on the first half.
      if (n.attrs.bookmark && (!n.content.size || this.splitting && before?.attrs.bookmark)) tr.setNodeMarkup(pos, null, { ...tr.doc.nodeAt(pos).attrs, bookmark: false })
      before = n
      if (!k.emphasis && n.content.content.some(t => t.marks.length)) tr.removeMark(pos + 1, pos + n.nodeSize - 1)
    })
    return tr.docChanged ? tr : null
  }

  // MARK: pages

  geometry() { return this.setup.pages[this.settings.paper] }
  pageTop(p) { return (p + this.lead) * (this.geometry().height + GAP) }
  bodyTop(p) { return this.pageTop(p) + this.geometry().top }
  paginate(doc) {
    this.sync(doc)
    const counts = this.layout.counts(doc), r = this.flowed(doc, counts), line = this.setup.line, d = [], starts = []
    doc.forEach((n, pos) => {
      starts.push(pos)
      if (n.attrs.kind === 'transition') d.push(Decoration.node(pos, pos + n.nodeSize, { class: 'al-' + this.layout.alignment('transition', n.textContent) }))
    })
    let end = 0
    r.pages.forEach((p, i) => p.f.forEach(([b, lo, hi, y], j) => {
      const top = this.bodyTop(i) + y, node = doc.child(b)
      if (j === 0 && lo === 0) d.push(Decoration.node(starts[b], starts[b] + node.nodeSize, { style: `margin-top:calc(var(--u)*${top - end})` }))
      else if (j === 0) {
        const at = this.layout.lineStart(node, lo), h = top - end
        d.push(Decoration.widget(starts[b] + 1 + at, () => { const e = document.createElement('span'); e.className = 'page-gap'; e.style.height = `calc(var(--u)*${h})`; return e }, { side: -1, ignoreSelection: true, key: 'gap' + h }))
      }
      end = top + (hi - lo) * line
    }))
    return { ...r, starts, decorations: DecorationSet.create(doc, d) }
  }
  /** Page breaks depend on line counts, elements and names. Typing inside a line changes none of these, so the last answer stands. */
  flowed(doc, counts) {
    const names = []
    doc.forEach(n => names.push(n.attrs.kind === 'scene' || n.attrs.kind === 'character' ? n.attrs.kind + n.textContent : n.attrs.kind))
    const key = JSON.stringify([counts, names, this.settings.pageMarks])
    if (key !== this.flowKey) { this.flow = this.engine('paginate', { counts, marks: this.settings.pageMarks }); this.flowKey = key }
    return this.flow
  }
  get pages() { return pages.getState(this.view.state) }
  repaginate() { this.view.dispatch(this.view.state.tr.setMeta(pages, true).setMeta('addToHistory', false)) }
  get height() { return this.pageTop(this.pages.pages.length) - GAP }

  // MARK: where the writer is

  get index() { const s = this.view.state; return Math.min(s.selection.$head.index(0), s.doc.childCount - 1) }
  get kind() { return this.view.state.doc.child(this.index).attrs.kind }
  block(i = this.index) { const n = this.view.state.doc.child(i), pos = this.pages.starts[i]; return { node: n, pos, from: pos + 1, to: pos + n.nodeSize - 1, text: n.textContent } }
  /** Page and height of a block, in points from the top of the sheet stack. */
  place(i = this.index) {
    const P = this.pages.pages
    for (let p = 0; p < P.length; p++) for (const [b, lo, hi, y] of P[p].f) if (b === i && lo === 0) return { page: p, y, top: this.bodyTop(p) + y, lines: hi - lo }
    return { page: 0, y: 0, top: this.bodyTop(0), lines: 1 }
  }
  go(i, select) {
    const b = this.block(i), s = this.view.state
    this.view.dispatch(s.tr.setSelection(TextSelection.create(s.doc, select ? b.from : b.to, b.to)).setMeta('quiet', true)); this.view.focus()
  }

  // MARK: moving between elements

  setKind(k) {
    const s = this.view.state, { from, to } = s.selection, tr = s.tr
    s.doc.nodesBetween(from, to, (n, pos) => {
      if (n.type.name !== 'block') return false
      tr.setNodeMarkup(pos, null, { ...n.attrs, kind: k, id: k === 'scene' ? n.attrs.id : null }); if (!this.kinds[k].emphasis) tr.setStoredMarks([])
      return false
    })
    if (k === 'parenthetical' && this.block().text === '') { tr.insertText('()', tr.selection.from); tr.setSelection(TextSelection.create(tr.doc, tr.selection.from - 1)) }
    this.view.dispatch(tr.scrollIntoView()); this.view.focus(); return true
  }
  /** Return and Tab. The rules come from the engine; this carries them out as one undoable edit. */
  step(key) {
    const s = this.view.state, sel = s.selection, i = this.index, k = this.kind
    let b = this.block(), tr = s.tr, text = b.text, end = b.to
    if (!sel.empty) { tr.deleteSelection(); this.view.dispatch(tr); return this.step(key) }
    const replace = t => { if (t !== text) { tr.insertText(t, b.from, end); end = b.from + t.length; text = t } }
    if (k === 'parenthetical' && /^[() ]*$/.test(text)) replace('')
    const [what, next] = this.kinds[k][key][text === '' ? 1 : 0]
    if (what === 'convert') { if (tr.docChanged) this.view.dispatch(tr); return this.setKind(next) }
    if ((k === 'action' || k === 'dialogue') && sel.from < b.to) { this.splitting = true; this.view.dispatch(closeHistory(tr.split(sel.from)).scrollIntoView()); this.splitting = false; return true }
    if (k === 'character') replace(this.engine('finishCue', { text, index: i }))
    if (k === 'scene') {
      const h = this.engine('finishHeading', { text: text.trim() })
      // A heading needs a time of day. Ask for it once, but never trap the writer.
      if (h.ask && !text.trim().endsWith('-')) { replace(h.text + ' - '); tr.setSelection(TextSelection.create(tr.doc, end)); this.view.dispatch(tr); return true }
      if (!h.ask) replace(h.text)
    }
    const at = tr.doc.resolve(b.from).after()
    tr.insert(at, schema.node('block', { kind: next, id: next === 'scene' ? uid() : null }, next === 'parenthetical' ? schema.text('()') : null))
    tr.setSelection(TextSelection.create(tr.doc, at + 1 + (next === 'parenthetical' ? 1 : 0)))
    this.view.dispatch(closeHistory(tr).setStoredMarks([]).scrollIntoView())
    // What is typed next is its own step, so undoing it leaves the new line in place.
    this.view.dispatch(closeHistory(this.view.state.tr)); return true
  }
  typed(v, from, to, text) {
    const b = this.block(), k = this.kind
    if (to !== b.to || from < b.from || (k !== 'action' && k !== 'dialogue')) return false
    const now = b.text.slice(0, from - b.from) + text, kind = now.length < 12 ? this.engine('detect', { text: now, kind: k }) : null
    if (!kind) return false
    const tr = v.state.tr.insertText(text + (kind === 'parenthetical' ? ')' : ''), from, to)
    tr.setNodeMarkup(b.pos, null, { ...b.node.attrs, kind }); tr.setSelection(TextSelection.create(tr.doc, from + text.length))
    v.dispatch(tr.scrollIntoView()); return true
  }
  /** Replaces a block's text. Only the letters that differ are touched, so bold and underline stay. */
  setText(i, t, quiet) {
    const b = this.block(i), tr = this.view.state.tr
    if (t === b.text) return
    let a = 0, z = 0
    while (a < b.text.length && a < t.length && b.text[a] === t[a]) a++
    while (z < b.text.length - a && z < t.length - a && b.text[b.text.length - 1 - z] === t[t.length - 1 - z]) z++
    const mid = t.slice(a, t.length - z)
    if (mid) tr.insertText(mid, b.from + a, b.to - z); else tr.delete(b.from + a, b.to - z)
    if (quiet) tr.setMeta('quiet', true); else tr.setSelection(TextSelection.create(tr.doc, b.from + t.length))
    this.view.dispatch(closeHistory(tr))
  }
  accept(s) { const i = this.index; this.setText(i, s.text, s.finishes); if (s.finishes) { const b = this.block(i); this.view.dispatch(this.view.state.tr.setSelection(TextSelection.create(this.view.state.doc, b.to)).setMeta('quiet', true)); this.step('enter') } }
  replaceAll(blocks) {
    const s = this.view.state, tr = s.tr.replaceWith(0, s.doc.content.size, this.doc(blocks).content)
    this.view.dispatch(closeHistory(tr).setSelection(TextSelection.near(tr.doc.resolve(Math.min(s.selection.from, tr.doc.content.size)))).setMeta('quiet', true))
  }
  /** Puts corrected text into many blocks as one undoable step, touching only what differs. */
  setAll(texts) {
    const tr = this.view.state.tr, starts = this.pages.starts
    for (let i = texts.length - 1; i >= 0; i--) {
      const n = this.view.state.doc.child(i), old = n.textContent, t = texts[i]; if (old === t) continue
      let a = 0, z = 0
      while (a < old.length && a < t.length && old[a] === t[a]) a++
      while (z < old.length - a && z < t.length - a && old[old.length - 1 - z] === t[t.length - 1 - z]) z++
      const from = starts[i] + 1 + a, to = starts[i] + 1 + old.length - z, mid = t.slice(a, t.length - z)
      if (mid) tr.insertText(mid, from, to); else tr.delete(from, to)
    }
    if (tr.docChanged) this.view.dispatch(closeHistory(tr).setMeta('quiet', true))
  }
  setMeta(id, meta) {
    this.view.state.doc.forEach((n, pos) => { if (n.attrs.id === id) this.view.dispatch(this.view.state.tr.setNodeMarkup(pos, null, { ...n.attrs, ...meta }).setMeta('quiet', true)) })
  }
  mark(m) { if (!this.kinds[this.kind].emphasis && this.view.state.selection.empty) return false; toggleMark(schema.marks[m])(this.view.state, this.view.dispatch); this.view.focus(); return true }
  toggleBookmark() {
    const b = this.block(); if (!b.text) return
    this.view.dispatch(closeHistory(this.view.state.tr.setNodeMarkup(b.pos, null, { ...b.node.attrs, bookmark: !b.node.attrs.bookmark })).setMeta('quiet', true))
  }
  /** The next bookmarked block in a direction, going round at the ends. */
  bookmark(d) {
    const all = [], at = this.index; this.view.state.doc.forEach((n, _, i) => { if (n.attrs.bookmark) all.push(i) })
    return (d > 0 ? all.find(i => i > at) ?? all[0] : [...all].reverse().find(i => i < at) ?? all.at(-1)) ?? -1
  }
  undo() { return undo(this.view.state, this.view.dispatch) }
  redo() { return redo(this.view.state, this.view.dispatch) }

  // MARK: find

  get found() { return finds.getState(this.view.state) }
  search(doc, v) {
    const q = fold(v.query).s, list = []
    if (q) doc.forEach((n, pos) => { const f = fold(n.textContent); for (let i = f.s.indexOf(q); i >= 0; i = f.s.indexOf(q, i + q.length)) list.push([pos + 1 + f.at[i], pos + 1 + f.at[i + q.length - 1] + 1]) })
    const now = list.length ? Math.min(Math.max(v.now, 0), list.length - 1) : -1
    return { query: v.query, list, now, decorations: DecorationSet.create(doc, list.map(([a, b], i) => Decoration.inline(a, b, { class: i === now ? 'found now' : 'found' }))) }
  }
  find(query, step = 0) {
    const v = this.found, n = v.list.length
    let now = v.now
    if (query !== v.query) now = 0; else if (n) now = (now + step + n) % n
    this.view.dispatch(this.view.state.tr.setMeta(finds, { query, now }).setMeta('addToHistory', false))
    const f = this.found; return f
  }
  replaceFound(text, all) {
    const f = this.found, tr = this.view.state.tr, some = all ? [...f.list].reverse() : f.now >= 0 ? [f.list[f.now]] : []
    for (const [a, b] of some) { const marks = tr.doc.resolve(a + 1).marks(); if (text) tr.replaceWith(a, b, schema.text(text, marks)); else tr.delete(a, b) }
    if (some.length) this.view.dispatch(closeHistory(tr).setMeta('quiet', true)); return some.length
  }

  /** Pasted text joins the standard: outside formatting is dropped and each line is given its element. */
  paste(e, slice) {
    if (e.clipboardData.getData('text/html').includes('data-pm-slice')) return false
    const t = e.clipboardData.getData('text/plain').replace(/\r\n?|[\u000b\u000c\u0085\u2028\u2029]/g, '\n').replace(/[\u0000-\u0008\u000e-\u001f\u007f]/g, '').replace(/^\n+|\n+$/g, ''), v = this.view
    if (!t) return true
    if (!t.includes('\n')) { v.dispatch(v.state.tr.insertText(t).scrollIntoView()); return true }
    const nodes = this.engine('plain', { text: t }).map(b => this.node(b)), empty = this.block().text === '' && v.state.selection.empty
    if (!nodes.length) return true
    const tr = v.state.tr
    if (empty) { const b = this.block(); tr.replaceWith(b.pos, b.pos + b.node.nodeSize, nodes); tr.setSelection(TextSelection.near(tr.doc.resolve(b.pos + nodes.reduce((a, n) => a + n.nodeSize, 0)), -1)) } else tr.replaceSelection(new Slice(Fragment.from(nodes), 1, 1))
    v.dispatch(tr.scrollIntoView().setMeta('quiet', true)); return true
  }
}
