// A small range-only animation review desk. Uses the same rifleman, simulation and viewmodel as play.
export function mountAnimationLab(I) {
  const panel = document.createElement('aside'); panel.id = 'animation-lab';
  panel.setAttribute('aria-label', 'Infantry animation review');
  panel.innerHTML = `
    <div class="lab-eyebrow">NGC—1980 / ANIMATION RANGE</div>
    <h1>Weapon handling</h1>
    <p class="lab-intro">Watch the weight. Follow the hands.</p>
    <label>Weapon <select id="lab-weapon" aria-label="Weapon">
      <option value="0">M16A1 / M203</option><option value="1">M60</option>
      <option value="2">M72 LAW</option><option value="3">M1911A1</option>
    </select></label>
    <div class="lab-actions">
      <button data-action="reload">Tactical reload</button><button data-action="reloadSpeed">Speed reload</button>
      <button data-action="inspect">Inspect</button><button data-action="checkMag">Check magazine</button>
      <button data-action="charge">Charge</button><button id="lab-law">Extend / arm LAW</button>
      <button id="lab-gl" aria-pressed="false">M203 launcher</button><button id="lab-barrel" data-action="barrel">Change barrel</button>
    </div>
    <div class="lab-row"><button id="lab-aim" aria-pressed="false">Aim</button><button id="lab-third" aria-pressed="false">Third person</button></div>
    <label>Playback <select id="lab-rate" aria-label="Playback speed"><option value="1">Real time</option><option value="0.5">Half speed</option><option value="0.25">Quarter speed</option></select></label>
    <div class="lab-row"><button id="lab-pause">Pause</button><button id="lab-step">Step 1/60 s</button></div>
    <div class="lab-status"><span id="lab-state" role="status">Ready</span><span id="lab-time"></span></div>
    <progress id="lab-progress" max="1" value="0" aria-label="Action progress"></progress>
    <p class="lab-note">Click the range to move and fire. Esc releases the mouse. Actions use the live weapon and ammunition.</p>
    <div class="lab-row"><button id="lab-reset">Reset session</button><a href="infantry.html?help">Full range ↗</a></div>`;
  document.body.append(panel);
  const $ = id => panel.querySelector('#' + id);
  // Editing a native control must never also trigger the range's WASD/weapon shortcuts.
  for (const type of ['keydown', 'keyup']) panel.addEventListener(type, e => e.stopPropagation());
  let aiming = false;
  const tick = () => { if (I.playback.paused) I.advance(1 / 120); };
  panel.querySelectorAll('[data-action]').forEach(b => b.addEventListener('click', () => { I.audio.init(); I.press(b.dataset.action); tick(); }));
  $('lab-law').onclick = () => { I.press('law'); tick(); };
  $('lab-gl').onclick = () => { I.press('gl'); tick(); };
  const weaponKeys = ['M16A1', 'M60', 'M72A2', 'M1911A1'];
  $('lab-weapon').value = String(weaponKeys.indexOf(I.R.carrier.key));
  $('lab-weapon').onchange = e => {
    const slot = I.R.slots.findIndex(w => w.key === weaponKeys[+e.target.value]);
    if (slot < 0) { I.msg('Weapon expended. Reset the session to replenish it.'); e.target.value = String(weaponKeys.indexOf(I.R.carrier.key)); return; }
    I.clear(); I.slot(slot); I.input({ads: aiming}); I.advance(1 / 60);
  };
  $('lab-rate').onchange = e => { I.playback.rate = +e.target.value; };
  $('lab-pause').onclick = () => { I.playback.paused = !I.playback.paused; };
  $('lab-step').onclick = () => { I.playback.paused = true; I.advance(1 / 60); };
  $('lab-aim').onclick = () => { aiming = !aiming; I.input({ads: aiming}); $('lab-aim').setAttribute('aria-pressed', String(aiming)); tick(); };
  $('lab-third').onclick = () => { I.third = !I.third; $('lab-third').setAttribute('aria-pressed', String(I.third)); I.render(); };
  $('lab-reset').onclick = () => location.reload();
  const labels = {tactical:'Retain & reload', speed:'Drop & reload', inspect:'Weapon inspection', checkMag:'Magazine check', charge:'Charging', reload:'Reloading', extend:'Extending LAW', arm:'Arming LAW'};
  function refresh() {
    if (!panel.isConnected) return;
    const a = I.W?.act;
    $('lab-pause').textContent = I.playback.paused ? 'Resume' : 'Pause';
    const state = a ? labels[a.name] || a.name : 'Ready · active idle';
    if ($('lab-state').textContent !== state) $('lab-state').textContent = state;
    $('lab-time').textContent = a ? `${a.t.toFixed(2)} / ${a.dur.toFixed(2)} s` : I.playback.paused ? 'Paused' : `${I.playback.rate}×`;
    $('lab-progress').value = a ? a.t / a.dur : 0;
    $('lab-law').disabled = I.W?.key !== 'M72A2';
    $('lab-gl').disabled = !I.R.carrier?.gl;
    $('lab-gl').setAttribute('aria-pressed', String(I.R.glMode));
    $('lab-barrel').disabled = I.W?.key !== 'M60';
    $('lab-third').setAttribute('aria-pressed', String(I.third));
    setTimeout(refresh, 100);
  }
  refresh();
  return panel;
}
