// The checker reads the whole script, so it runs beside the page rather than in the way of typing.
import { loadEngine } from './engine.js'
const engine = loadEngine('../engine.wasm')
let size = 0
onmessage = async e => {
  const call = await engine
  size = call('patch', { from: 0, removed: size, blocks: e.data.blocks })
  postMessage({ id: e.data.id, ...call('check') })
}
