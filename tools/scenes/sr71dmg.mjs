// SR-71A component damage in the game (ngc/look-damage): sr71damage.js on the flyable SR-71 - a fire in the left J58
// (FIRE light, MASTER WARNING, flame and smoke from the nacelle), the EMERGENCY FUEL SHUTOFF (F) putting it out, holed
// tanks trailing JP-7 vapour, the annunciator panel, a jammed gear hanging half down, a SAM burst's fragments into
// the components, and the base's maintenance (a sortie from the shelter) repairing her.
//   CHROME_PATH=... node snap.mjs scenes/sr71dmg.mjs
export default async function (h) {
  await h.goto('?debug&auto&kb&peace&res=0.45&fly=sr71air');
  await h.waitFor("window.__G && __G.G.state==='play' && __G.G.craft==='sr71'", 40000); await h.wait(1500);
  await h.eval('(window.S = __G.sr71C, window.P = S.P, window.A = P.A, window.D = P.dmg, window.ff = (sec, fn) => { for (let t = 0; t < sec; t += 0.05) { if (fn) fn(); P.update(0.05); if (!P.alive) break; } return { kias: A.kias, alt: A.altFt, mach: A.mach, dmg: A.damage, lit: [...D.lit] }; }, 1)');
  // 30,000 ft, 350 KEAS, west of the zone heading east, autopilot on
  await h.eval('(S.placeInAir(-6000, 0, 300, -Math.PI / 2, { ft: 30000, keas: 350, fuelLb: 40000, thr: 0.6 }), A.ap.on = true, A.ap.pitch = "att", A.ap.att = A.attitude().pitch, A.ap.roll = "hdg", A.ap.hdg = A.heading, P.view = "chase", P.chase.yaw = 0.5, P.chase.dist = 48, ff(2))');
  await h.expect('P.alive && D.lit.size === 0 && !D.caution');
  // ---- a fire in the left engine, holed tanks
  await h.eval('(D.hp.engL = 0.3, D.ignite(0), D.hp.fuel = 0.35, D.hp.hydA = 0.4, ff(1.5))');
  await h.expect('D.fire[0] === 1 && D.warning && D.leak > 0');
  await h.wait(2500); await h.shot('fire-left-j58-fuel-vapour-chase');
  await h.eval('(P.chase.yaw = 2.6, P.chase.pitch = 0.05, 1)'); await h.wait(2000); await h.shot('fire-from-behind');
  // the cockpit: FIRE light under the left tach, MASTER WARNING / CAUTION, the annunciator under the right side panel
  await h.eval('(P.view = "cockpit", S.holdLook = true, __G.head.yaw = 0, __G.head.pitch = -0.1, 1)'); await h.wait(2000); await h.shot('cockpit-fire-warning-lights');
  await h.eval('(__G.head.yaw = -0.5, __G.head.pitch = -0.32, 1)'); await h.wait(1500); await h.shot('cockpit-annunciator');
  // ---- F: emergency fuel shutoff; the fire goes out
  await h.key('tap', 'KeyF'); await h.wait(300);
  await h.eval('ff(12)');
  await h.expect('!D.fire[0] && !A.eng[0].run && D.lit.has("L FUEL SHUTOFF")');
  await h.eval('(__G.head.yaw = 0, __G.head.pitch = -0.1, 1)'); await h.wait(1500); await h.shot('cockpit-after-shutoff');
  await h.eval('(P.view = "chase", P.chase.yaw = 0.6, P.chase.pitch = 0.12, 1)'); await h.wait(2500); await h.shot('after-shutoff-smoke-and-vapour');
  // ---- a jammed gear: L hydraulics gone and the gear shot up halfway down: it hangs
  await h.eval('(D.repair(1), A.damage = 0, A.gearCmd = 1, ff(5), D.hp.gear = 0.1, ff(4), { gear: A.gear })');
  await h.expect('A.gear > 0.2 && A.gear < 0.8 && D.lit.has("GEAR")');
  await h.eval('(P.chase.yaw = 1.4, P.chase.pitch = -0.15, P.chase.dist = 34, 1)'); await h.wait(2500); await h.shot('gear-jammed-half-down');
  // ---- a SAM burst: fragments into the components (not one number)
  await h.eval('(D.repair(1), A.damage = 0, window.__ids = D.burst([0.3, 0.2, 0.93], 1.1, A), ff(1), { ids: __ids, dmg: A.damage, lit: [...D.lit] })');
  await h.expect('__ids.length >= 3 && A.damage > 0 && A.damage < 1 && P.alive');
  // ---- Mach 3.1 with holed tanks: the vapour streak at speed
  await h.eval('(S.placeInAir(-6000, 0, 300, -Math.PI / 2, { ft: 70000, mach: 3.1, fuelLb: 40000, thr: 0.85 }), A.ap.on = true, A.ap.pitch = "mach", A.ap.mach = 3.1, A.ap.roll = "hdg", A.ap.hdg = A.heading, D.hp.fuel = 0.3, D.hp.engR = 0.45, P.chase.yaw = 0.35, P.chase.pitch = 0.1, P.chase.dist = 60, ff(2))');
  await h.wait(2500); await h.shot('mach3-fuel-vapour-and-smoke');
  // ---- the maintenance crew: placed on the ground (a sortie from the shelter) she is whole again; a tow keeps damage
  await h.eval('(S.placeOnGround(-6000, 0, 300, 0, { hot: false, keepDamage: true }), { fuel: D.hp.fuel })');
  await h.expect('D.hp.fuel < 0.5');
  await h.eval('(S.placeOnGround(-6000, 0, 300, 0, { hot: false }), { fuel: D.hp.fuel })');
  await h.expect('D.hp.fuel === 1 && !D.damaged()');
}
