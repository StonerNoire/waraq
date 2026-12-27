// Measures blocks and turns the engine's pages into decorations and static pages.
export class Layout {
  constructor(engine, setup) {
    this.engine = engine; this.s = setup; this.kind = Object.fromEntries(setup.kinds.map(k => [k.id, k]))
    this.cache = new WeakMap(); this.align = new Map()
    this.box = document.createElement('div'); this.box.className = 'measure script'; this.box.setAttribute('aria-hidden', 'true'); document.body.append(this.box)
  }
  static runs(node) {
    const o = []
    node.forEach(t => o.push([t.text, t.marks.some(m => m.type.name === 'bold'), t.marks.some(m => m.type.name === 'underline'), t.marks.some(m => m.type.name === 'strike')]))
    return o
  }
  alignment(kind, text) {
    if (kind !== 'transition') return this.kind[kind].align
    if (!this.align.has(text)) this.align.set(text, this.engine('alignment', { kind, text }))
    return this.align.get(text)
  }
  element(kind, runs) {
    const p = document.createElement('p'), text = runs.map(r => r[0]).join('')
    p.className = `b ${kind} al-${this.alignment(kind, text)}`
    for (const [t, b, u, s] of runs) {
      let n = document.createTextNode(t)
      if (s) { const e = document.createElement('s'); e.append(n); n = e }
      if (u) { const e = document.createElement('u'); e.append(n); n = e }
      if (b) { const e = document.createElement('strong'); e.append(n); n = e }
      p.append(n)
    }
    if (!text || text.endsWith('\n')) p.append(document.createElement('br'))
    return p
  }
  /** Line count of every block. Unchanged blocks are the same objects, so only edited ones are measured. */
  counts(doc) {
    const todo = []
    doc.forEach(n => { if (!this.cache.has(n)) todo.push(n) })
    if (todo.length) {
      this.open = null
      const els = todo.map(n => this.element(n.attrs.kind, Layout.runs(n)))
      this.box.replaceChildren(...els)
      els.forEach((e, i) => this.cache.set(todo[i], Math.max(1, Math.round(e.getBoundingClientRect().height / this.s.line))))
      this.box.replaceChildren()
    }
    const out = []; doc.forEach(n => out.push(this.cache.get(n))); return out
  }
  /** Character offset where a line of a block starts. Lines only go down as letters go on, so halving finds it without looking at every letter. */
  lineStart(node, line) {
    if (line <= 0) return 0
    if (this.open?.node !== node) {
      const e = this.element(node.attrs.kind, Layout.runs(node)), w = document.createTreeWalker(e, NodeFilter.SHOW_TEXT), parts = []; let at = 0
      for (let t = w.nextNode(); t; t = w.nextNode()) { parts.push([at, t]); at += t.length }
      this.box.replaceChildren(e); this.open = { node, parts, length: at, top: e.getBoundingClientRect().top, range: document.createRange(), known: new Map() }
    }
    const o = this.open; if (o.known.has(line)) return o.known.get(line)
    // The line a letter is on. Letters that take no space, such as a line break, answer for the next one that does.
    const on = i => {
      for (; i < o.length; i++) {
        const [at, t] = o.parts.findLast(p => p[0] <= i); if (t.data[i - at] === '\n') continue
        o.range.setStart(t, i - at); o.range.setEnd(t, i - at + 1); const q = o.range.getClientRects()
        // A character's box is taller than its line, so compare middles.
        if (q.length) return Math.floor(((q[0].top + q[0].bottom) / 2 - o.top) / this.s.line)
      }
      return Infinity
    }
    let lo = 0, hi = o.length
    while (lo < hi) { const m = (lo + hi) >> 1; if (on(m) >= line) hi = m; else lo = m + 1 }
    while (lo < o.length && this.at(o, lo) === '\n') lo++
    o.known.set(line, lo); return lo
  }
  at(o, i) { const [at, t] = o.parts.findLast(p => p[0] <= i); return t.data[i - at] }
  /** One line of a block with its line break fixed, for printing. */
  lines(node) {
    const s = Array.from({ length: this.counts({ forEach: f => f(node) })[0] }, (_, i) => this.lineStart(node, i)), runs = Layout.runs(node), kind = node.attrs.kind, al = this.alignment(kind, node.textContent)
    return s.map((a, i) => {
      const b = s[i + 1] ?? node.content.size, out = []; let at = 0
      for (const [t, ...marks] of runs) { const x = t.slice(Math.max(0, a - at), Math.max(0, b - at)).replace(/\n/g, ''); if (x) out.push([x, ...marks]); at += t.length }
      if (out.length) out[out.length - 1][0] = out[out.length - 1][0].replace(/ +$/, '')
      const e = this.element(kind, out); e.className = `b ${kind} al-${al} fixed`; return e
    })
  }
}
