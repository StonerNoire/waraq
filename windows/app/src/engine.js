// Loads the Swift engine (engine.wasm) with the few system calls it needs.
export async function loadEngine(url) {
  const module = await WebAssembly.compile(await (await fetch(url)).arrayBuffer()), engine = await start(module)
  // Files from outside are read by an engine of their own, thrown away afterwards. Whatever a broken file does, the open script never notices.
  engine.open = async args => (await start(module))('open', args)
  return engine
}
async function start(module) {
  let mem
  const view = () => new DataView(mem.buffer), ok = () => 0, bad = () => 8
  const wasi = {
    args_sizes_get: (a, b) => (view().setUint32(a, 0, true), view().setUint32(b, 0, true), 0), args_get: ok,
    environ_sizes_get: (a, b) => (view().setUint32(a, 0, true), view().setUint32(b, 0, true), 0), environ_get: ok,
    clock_time_get: (_, __, p) => (view().setBigUint64(p, BigInt(Date.now()) * 1000000n, true), 0), clock_res_get: (_, p) => (view().setBigUint64(p, 1000000n, true), 0),
    random_get: (p, n) => (crypto.getRandomValues(new Uint8Array(mem.buffer, p, n)), 0),
    fd_write: (fd, iov, n, out) => {
      let t = 0, s = ''
      for (let i = 0; i < n; i++) { const p = view().getUint32(iov + 8 * i, true), l = view().getUint32(iov + 8 * i + 4, true); s += new TextDecoder().decode(new Uint8Array(mem.buffer, p, l)); t += l }
      if (s.trim()) console.warn('engine:', s.trim())
      view().setUint32(out, t, true); return 0
    },
    proc_exit: c => { throw new Error('engine stopped ' + c) }, sched_yield: ok,
  }
  const imports = {}
  for (const i of WebAssembly.Module.imports(module)) (imports[i.module] ||= {})[i.name] = wasi[i.name] || bad
  const x = (await WebAssembly.instantiate(module, imports)).exports
  mem = x.memory; x._initialize()
  const enc = new TextEncoder(), dec = new TextDecoder()
  return (f, args = {}) => {
    const b = enc.encode(JSON.stringify({ f, ...args })), p = x.waraq_alloc(b.length)
    new Uint8Array(mem.buffer, p, b.length).set(b)
    const r = x.waraq_call(p, b.length), n = view().getUint32(r, true)
    const o = JSON.parse(dec.decode(new Uint8Array(mem.buffer, r + 4, n)))
    if (o.error) throw Object.assign(new Error(f + ': ' + o.error), { ar: o.ar, en: o.en })
    return o.ok
  }
}
