// C-130 flight station accuracy pass (T.O. 1C-130B-1 trace): the design-eye views, the main panel straight on (for the
// overlay against the traced table: tools/blueprint/c130h/deckoverlay.mjs), the matched view of the T.O.'s fig. 1-5
// photograph, every moving control driven by a scripted input (sign check), and the flight station's back half.
//   node snap.mjs scenes/c130deck.mjs
export default async function (h) {
  await h.goto('dev/c130.html?start=air&view=deck&res=0.7&ui=0');
  await h.waitFor('window.__C && __C.S.tas > 10', 20000);
  await h.wait(2500);
  const look = async (name, yaw, pitch) => { await h.eval(`(__C.camLocal = null, __C.head.yaw = ${yaw}, __C.head.pitch = ${pitch}, 1)`); await h.wait(700); await h.shot(name); };
  await look('eye_forward', 0, 0);
  await look('eye_panel', -0.25, -0.38);
  await look('eye_pedestal', -0.55, -0.75);
  await look('eye_overhead', -0.35, 0.85);
  await look('eye_left_shelf', 0.75, -0.7);
  await look('eye_left_window', 1.4, -0.05);
  await look('eye_copilot', -1.05, -0.15);
  await look('eye_back_right_navigator', -2.4, -0.3);
  await look('eye_back_left_galley', 2.4, -0.35);
  // the T.O.'s fig. 1-5 photograph: from behind the seats on the centre line, standing
  await h.eval(`(__C.camLocal = { p: [0.0, 1.45, -9.3], look: [0.0, 0.4, -10.6], fov: 58 }, 1)`); await h.wait(800); await h.shot('match_fig1_5');
  // straight-on panel (6 m back along the panel's normal, narrow lens) with everything but the panel hidden
  await h.eval(`(() => { const C = __C; C.paused = true; C._hidden = []; C.deck.mergeRec && C.deck.mergeRec.undo(); C.model.group.children.forEach(o => { if (o !== C.deck.group && o.visible) { o.visible = false; C._hidden.push(o); } });
    C.deck.group.children.forEach(o => { if (o.name !== 'mainPanel' && o.visible) { o.visible = false; C._hidden.push(o); } });
    const n = [0, Math.sin(0.17), Math.cos(0.17)], c = [0, 0.70 - 0.28 * Math.cos(0.17), -10.56 + 0.28 * Math.sin(0.17)];
    C.camLocal = { p: [c[0] + n[0] * 6, c[1] + n[1] * 6, c[2] + n[2] * 6], look: c, fov: 8 }; C.scene.background = new C.THREE.Color(0xffffff); return { c, w: innerWidth, h: innerHeight }; })()`);
  await h.wait(900); await h.shot('panel_straight_on');
  await h.eval(`(() => { const C = __C; C._hidden.forEach(o => o.visible = true); C.camLocal = null; C.scene.background = null; C.paused = false; return 1; })()`);
  // controls follow the input: column aft (pitch +1), wheel right (roll +1), right pedal (yaw +1), throttles to take-off,
  // condition lever 1 to feather, flaps 100 %, gear up
  const set = js => h.eval(`(() => { const C = __C, S = C.S; C.ap = false; C.paused = true; ${js}; return 1; })()`);
  await h.eval(`(__C.camLocal = { p: [-0.95, 1.0, -9.55], look: [-0.42, 0.5, -10.2], fov: 55 }, 1)`);
  await set('Object.assign(C.ctl, { pitch: 0, roll: 0, yaw: 0 })'); await h.wait(700); await h.shot('ctl_neutral');
  await set('Object.assign(C.ctl, { pitch: 1, roll: 1, yaw: 1 })'); await h.wait(700); await h.shot('ctl_pitch_aft_roll_right_yaw_right');
  await set('Object.assign(C.ctl, { pitch: -1, roll: -1, yaw: -1 })'); await h.wait(700); await h.shot('ctl_pitch_fwd_roll_left_yaw_left');
  await h.eval(`(__C.camLocal = { p: [0.0, 1.05, -9.45], look: [0.03, 0.35, -10.2], fov: 50 }, 1)`);
  await set("S.eng.forEach(e => { e.lever = 34; e.cond = 'run'; }); S.flapSel = 0; S.gearCmd = 1"); await h.wait(700); await h.shot('ctl_quadrant_flight_idle_run_flaps_up');
  await set("S.eng.forEach(e => e.lever = 90); S.eng[0].cond = 'feather'; S.eng[1].cond = 'stop'; S.eng[3].cond = 'airstart'; S.flapSel = 1; S.gearCmd = 0"); await h.wait(700); await h.shot('ctl_quadrant_takeoff_cond_feather_stop_run_airstart_flaps100');
  await h.eval(`(() => { const d = __C.deck.group; let q = {}; d.traverse(o => { if (o.name === 'pedestal') q.ped = o.children.length; }); return q; })()`);
  await h.eval(`(__C.camLocal = null, __C.paused = false, 1)`);
}
