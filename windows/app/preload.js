const { contextBridge, ipcRenderer, webUtils } = require('electron')
contextBridge.exposeInMainWorld('host', {
  ready: () => ipcRenderer.invoke('ready'),
  save: a => ipcRenderer.invoke('save', a),
  export: a => ipcRenderer.invoke('export', a),
  print: a => ipcRenderer.invoke('print', a),
  alert: a => ipcRenderer.invoke('alert', a),
  view: v => ipcRenderer.send('view', v),
  state: s => ipcRenderer.send('state', s),
  attach: () => ipcRenderer.send('attach'),
  do: (what, arg) => ipcRenderer.send('do', what, arg),
  drop: file => ipcRenderer.send('do', 'drop', webUtils.getPathForFile(file)),
  on: (what, f) => { if (['cmd', 'load'].includes(what)) ipcRenderer.on(what, (_, a) => f(a)) },
})
