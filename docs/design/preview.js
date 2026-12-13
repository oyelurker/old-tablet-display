const el = id => document.getElementById(id)
const stage = document.querySelector('main')
const views = document.querySelectorAll('[data-view]')
const steps = [
  ['Choose a display mode', 'Extend adds workspace. Mirror shows your current desktop on the tablet.', 'Extend or mirror', 'Extend needs a virtual display driver. Mirror works with your existing screen. You can switch modes in Controls.'],
  ['Connect your tablet', 'Use a USB cable that supports data transfer.', 'Enable USB debugging', 'In Android Settings, tap Build number seven times under About tablet or Software information. Open Developer options and turn on USB debugging.'],
  ['Allow this computer', 'Unlock your tablet and look for the USB debugging prompt.', 'Confirm the connection', 'Tap Allow only if you recognize this computer. If no prompt appears, reconnect the cable and check USB debugging.'],
  ['Install the viewer', 'The Android viewer receives video and sends touch input over USB.', 'Samsung SM-T515', 'In the finished app, you’ll approve the installation here and open the viewer on your tablet. This preview skips installation.']
]
let step = 0
function renderStep() {
  el('step').textContent = 'SETUP   /   ' + (step+1) + ' OF ' + steps.length
  ;['headline','intro','action','help'].forEach((key,i) => el(key).textContent = steps[step][i])
  el('back').disabled = step === 0
  el('next').textContent = step === steps.length-1 ? 'Finish preview' : 'Next'
}
function show(view) {
  el('full').hidden = view !== 'tablet'
  for (const id of ['control','wizard','tablet']) el(id).hidden = id !== view
  el('window').hidden = view === 'tablet'
  views.forEach(button => button.setAttribute('aria-pressed',button.dataset.view === view))
  step = 0
  renderStep()
}
views.forEach(button => button.onclick = () => show(button.dataset.view))
el('next').onclick = () => {
  if (step === steps.length-1) {
    show('control')
    el('start').focus()
  } else {
    step++
    renderStep()
  }
}
el('back').onclick = () => {step--; renderStep(); if (!step) el('next').focus()}
for (const id of ['theme','design','material']) {
  el(id).onchange = () => {
    stage.dataset[id] = el(id).value
    el('finish').hidden = el('design').value !== 'graphite'
    el('material').disabled = el('theme').value === 'High contrast'
    stage.dataset.material = el('material').disabled ? 'solid' : el('material').value
    el('full').href = '?' + new URLSearchParams({tablet:'1',...stage.dataset})
  }
  el(id).onchange()
}
let streaming = false
let extend = true
function render() {
  el('extend').setAttribute('aria-pressed',extend)
  el('mirror').setAttribute('aria-pressed',!extend)
  for (const id of ['extend','mirror','quality']) el(id).disabled = streaming
  el('auto').disabled = streaming || !extend
  el('status').textContent = streaming ? 'Streaming' : 'Ready'
  el('start').textContent = streaming ? 'Stop Display' : 'Start Display'
  el('detail').textContent = streaming ? (extend ? 'Extended' : 'Mirrored') + (el('touch').checked ? ' · Touch on' : ' · Touch off') : 'Viewer connected'
  const sample = ['28 fps · 8.7 Mbps','26 fps · 6.5 Mbps','22 fps · 4.1 Mbps'][el('quality').selectedIndex]
  el('note').textContent = streaming ? 'Hardware · ' + sample :
    el('auto').checked ? 'Stopping returns Windows to PC screen only' :
    extend ? 'Using the current Windows layout' : 'Mirroring your main screen'
}
el('extend').onclick = () => {extend=true; render()}
el('mirror').onclick = () => {extend=false; el('auto').checked=false; render()}
el('start').onclick = () => {streaming=!streaming; render()}
el('auto').onchange = el('touch').onchange = render
const params = new URLSearchParams(location.search)
if (params.has('tablet')) {
  document.body.classList.add('full')
  for (const id of ['design','theme','material']) {
    if ([...el(id).options].some(option => option.value === params.get(id))) el(id).value = params.get(id)
    el(id).onchange()
  }
}
show(params.has('tablet') ? 'tablet' : 'control')
render()
