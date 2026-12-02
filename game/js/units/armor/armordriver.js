// armordriver.js - an AI driver for the tracked vehicles (createM60A3 / createM113 / a bare createTrackSim). PURE: no
// THREE, no DOM: it only turns a goal into the same driver inputs a player gives (accelerator, brake, T-bar / laterals,
// range selector, parking brake), so an AI vehicle obeys exactly the physics the player's does. Used by the landing
// craft (drive off the ramp, up the beach) and offered to the RUNAWAY ground war (seized MBTs on trackfm).
//
//   const D = createTrackDriver(V, { pivot: true });   // pivot: the vehicle can turn on the spot (cross-drive, M60A3)
//   D.goTo(x, z, { speed: 6, arrive: 3 });              // m/s; stops (park brake on) within `arrive` metres
//   D.follow([[x, z], ...], { speed, loop, arrive });   // a route (pure pursuit with a speed-dependent look-ahead)
//   D.reverse(m, { speed })                             // back up m metres
//   D.stop(); D.hold()                                  // brake to a stop and park / stay parked
//   const inp = D.update(dt);                           // every frame before V.step(dt, env, { ...inp, ...gunner })
//   D.state: 'idle' | 'driving' | 'arrived' | 'stuck'   D.dist (m to go), D.err (rad heading error)
//
// Steering: the desired yaw rate is proportional to the heading error to a look-ahead point; the T-bar closes the loop
// on the measured yaw rate (a tank steers by speed difference: the response is a rate, not an angle) and is narrowed
// with speed (a hard steer at speed skids the tracks and can throw one). Speed: slows for the heading error and for the
// stop (v = sqrt(2 a d)), throttle from a PI loop, brakes when too fast. Big heading errors at a crawl pivot (in neutral,
// cross-drive) or creep round.
// Stuck (ngc/armor-mission): detected from real progress along the route (the distance to go has not shortened for
// 5 s while a speed is commanded) as well as from the hull not moving for 4 s. The driver looks for what it is against
// (opt.env.obstacles: the nearest solid thing at the hull's nose), backs off a growing distance (4, 5.5, 7 ... m, up
// to 10) swinging the nose away from it (the transmission's reverse steering sense), and goes round it with a side
// offset that grows with every try (D.off: +1.4 m a time, up to 6 m) added to the normal avoidance margin, aiming past
// the obstacle even when it is already abeam, and slows to ~11 km/h while passing it. The tries reset once the route is 12 m past the jam. It gives up
// (state 'stuck') only after 12 tries without any progress; D.jam names the last obstacle it fought.
// 'arrived' now means stopped: within `arrive` of the last point the driver brakes and reports 'driving' until the hull
// is below 0.4 m/s (a player can get out, canExit refuses a rolling tank).
const clamp = (v, a, b) => v < a ? a : v > b ? b : v;
const wrap = a => Math.atan2(Math.sin(a), Math.cos(a));

export function createTrackDriver(V, opt = {}) {
  const fm = V.fm || V;
  const ranges = fm.P.TRANS.ranges || {};
  const FWD = opt.fwd || (ranges.H ? 'H' : ranges['1-3'] ? '1-3' : Object.keys(ranges).find(k => k !== 'R' && k !== 'N'));
  const LOW = opt.low || (ranges.L ? 'L' : ranges['1-2'] ? '1-2' : FWD);
  const pivot = opt.pivot ?? !!ranges.L;   // the CD-850 pivots in neutral; the M113's controlled differential cannot
  const inp = { throttle: 0, brake: 0, steer: 0, range: 'N', park: true };
  const D = { state: 'idle', inp, route: null, i: 0, speed: 6, arrive: 3, loop: false, dist: 0, err: 0, ve: 0, stuckT: 0, backT: 0, tries: 0, rev: 0, off: 0, jam: null, jams: 0, halt: false, progT: 0, best: Infinity };
  const HL = opt.halfL || 3.5, HW = opt.halfW || 1.8;   // half length / width of the hull (the host passes TY.L / 2, TY.W / 2)
  const revSame = !!(fm.P.TRANS.STEER && fm.P.TRANS.STEER.REF === 'input');   // a cross-drive yaws the same way in reverse; a controlled differential reverses like a car (trackfm)
  const MAX_TRIES = 12;
  const pos = () => { const o = fm.origin(); return o; };
  const heading = () => fm.out.heading ?? fm.attitude().heading;   // 0 = facing -z; + = left
  D.goTo = (x, z, o = {}) => D.follow([[x, z]], o);
  D.follow = (pts, o = {}) => {
    D.route = pts.map(p => [p[0], p[1]]); D.i = 0; D.speed = o.speed ?? 6; D.arrive = o.arrive ?? 3; D.loop = !!o.loop;
    D.state = 'driving'; D.stuckT = 0; D.backT = 0; D.tries = 0; D.ve = 0; D.rev = 0; D.off = 0; D.jam = null; D.jams = 0; D.halt = false; D.progT = 0; D.best = Infinity; return D;
  };
  // the solid thing the nose is against (an obstacle whose edge is within 1.5 m of the hull's front), or null
  function jamObstacle(p, fx, fz) {
    if (!opt.env || !opt.env.obstacles) return null;
    let best = null;
    for (const o of opt.env.obstacles(p[0], p[2], HL + 4) || []) {
      if (String(o.id).startsWith('craft:' + (opt.selfId || '-'))) continue;
      if (o.breakN && opt.push && o.breakN < opt.push) continue;
      const r = o.kind === 'cyl' ? o.r : Math.max(o.hx, o.hz) * 0.85, ox = o.x - p[0], oz = o.z - p[2], t = ox * fx + oz * fz, side = ox * fz - oz * fx;
      if (t < -HL * 0.5 || t > HL + r + 1.5 || Math.abs(side) > HW + r + 1.0) continue;
      const d = Math.hypot(ox, oz) - r;
      if (!best || d < best.d) best = { id: o.id, x: o.x, z: o.z, r, side, t, d };
    }
    return best;
  }
  // a jam: back off (a growing distance, nose swinging away from the obstacle) and widen the berth for the next go
  function unstick(p, fx, fz, steer, climbing) {
    const J = jamObstacle(p, fx, fz);
    D.tries++; D.jams++; D.stuckT = 0; D.progT = 0; D.jam = J;
    if (D.tries > MAX_TRIES) { D.state = 'stuck'; return; }
    D.off = Math.min(6, D.tries * 1.4);
    D.jamTogo = D.dist;
    const back = Math.min(10, 4 + (D.tries - 1) * 1.5);
    // on a climb with nothing in the way: no backing down it, just low range and push
    if (climbing && !J) { D.backT = 0; return; }
    D.backT = climbing ? 2.5 : 3 + back / 1.8; D.backD = climbing ? 2 : back; D.backFrom = [p[0], p[2]];
    // swing the nose away from the obstacle (side + = on the left): steer + = right = heading decreases going forward;
    // in reverse the same for a cross-drive, the opposite for a controlled differential. No obstacle known: the other way from the last steer
    const s = J ? Math.sign(J.side || 1) : (steer > 0 ? -1 : 1);
    D.backSteer = clamp(s * 0.6 * (revSame ? 1 : -1), -1, 1);
  }
  D.reverse = (m, o = {}) => { D.rev = m; D.revFrom = pos(); D.speed = o.speed ?? 2; D.state = 'driving'; D.route = null; return D; };
  D.stop = () => { D.route = null; D.rev = 0; D.state = 'arrived'; return D; };
  D.hold = () => { D.route = null; D.rev = 0; D.state = 'idle'; return D; };
  // speed controller: throttle / brake for a wanted forward speed (m/s, + forward)
  function speedTo(want, dt) {
    const v = fm.out.fwd, e = Math.abs(want) - Math.abs(v);
    D.ve = clamp(D.ve + e * dt * 0.25, -0.3, 0.6);
    if (Math.abs(want) < 0.05) { inp.throttle = 0; inp.brake = Math.abs(v) > 0.3 ? 1 : 0.6; return; }
    if (Math.sign(v) && Math.sign(v) !== Math.sign(want) && Math.abs(v) > 0.4) { inp.throttle = 0; inp.brake = 1; return; }   // wrong way: stop first
    // low range on a grade at low speed (a converter stalls in high on 1 in 5 from a standstill), and after a jam
    if (want >= 0) D.low = D.low ? !(fm.out.pitch < 0.04 && Math.abs(fm.out.fwd) > 5) : (fm.out.pitch > 0.08 && Math.abs(fm.out.fwd) < 4) || D.tries > 0;
    inp.range = want < 0 ? 'R' : D.low ? LOW : FWD;
    inp.throttle = clamp(0.35 + 0.18 * e + D.ve, 0, 1); inp.brake = e < -1.2 ? clamp(-e * 0.25, 0, 0.8) : 0;
  }
  D.update = (dt) => {
    inp.steer = 0;
    if (D.state === 'idle' || D.state === 'arrived' || D.state === 'stuck') {
      speedTo(0, dt); if (Math.abs(fm.out.fwd) < 0.4) { inp.park = true; inp.range = 'N'; inp.brake = 0; } return inp;
    }
    if (!fm.eng.running) { inp.throttle = 0; inp.brake = 1; inp.park = true; inp.range = 'N'; return inp; }   // brakes on until the engine runs (a parked tank on a slope stays put)
    inp.park = false;
    const p = pos(), hd = heading(), fx = -Math.sin(hd), fz = -Math.cos(hd), v = fm.out.fwd;
    // ---- backing off a jam: the distance set by unstick (or its time, whichever first)
    if (D.backT > 0) {
      D.backT -= dt; speedTo(-1.8, dt); inp.steer = D.backSteer;
      const gone = D.backFrom ? Math.hypot(p[0] - D.backFrom[0], p[2] - D.backFrom[1]) : 0;
      if (D.backT <= 0 || gone >= (D.backD || 4)) { D.backT = 0; D.stuckT = 0; D.progT = 0; D.ve = 0; D.best = Infinity; }
      return inp;
    }
    // ---- the halt at the end of the route: brakes on, 'arrived' once the hull has stopped
    if (D.halt) { speedTo(0, dt); if (Math.abs(v) < 0.4) { D.stop(); return D.update(dt); } return inp; }
    // ---- a straight reverse
    if (D.rev > 0) {
      const gone = Math.hypot(p[0] - D.revFrom[0], p[2] - D.revFrom[2]);
      if (gone >= D.rev) { D.rev = 0; D.stop(); speedTo(0, dt); return inp; }
      speedTo(-D.speed, dt); return inp;
    }
    if (!D.route || !D.route.length) { D.stop(); return D.update(dt); }
    // ---- pure pursuit: the look-ahead point along the route
    let [tx, tz] = D.route[D.i];
    let dist = Math.hypot(tx - p[0], tz - p[2]);
    const last = D.i === D.route.length - 1;
    if (!last && dist < Math.max(6, Math.abs(v) * 1.6)) { D.i++; [tx, tz] = D.route[D.i]; dist = Math.hypot(tx - p[0], tz - p[2]); }
    if (last && dist < D.arrive) { if (D.loop) { D.i = 0; } else { D.halt = true; return D.update(dt); } }
    let togo = dist; for (let k = D.i; k < D.route.length - 1; k++) togo += Math.hypot(D.route[k + 1][0] - D.route[k][0], D.route[k + 1][1] - D.route[k][1]);
    D.dist = togo;
    // real progress: the distance to go shortening; 12 m past the jam the tries are forgiven
    if (togo < D.best - 0.6) { D.best = togo; D.progT = 0; }
    if (D.jam && D.jamTogo !== undefined && togo < D.jamTogo - 12) { D.tries = 0; D.off = 0; D.jam = null; }
    // obstacles (opt.env: an armorworld env): something solid on the line to the look-ahead point -> aim past its side
    if (opt.env && opt.env.obstacles) {
      const lx = tx - p[0], lz = tz - p[2], L = Math.hypot(lx, lz) || 1, ux = lx / L, uz = lz / L, hw = HW;
      let worst = null;
      for (const o of opt.env.obstacles(p[0], p[2], Math.min(L, 30) + HL) || []) {
        if (o.breakN && opt.push && o.breakN < opt.push) continue;   // small trees: push through them
        if (String(o.id).startsWith('craft:' + (opt.selfId || '-'))) continue;
        const r = o.kind === 'cyl' ? o.r : Math.max(o.hx, o.hz) * 0.85, ox = o.x - p[0], oz = o.z - p[2], t = ox * ux + oz * uz;
        if (t < -HL || t > Math.min(L + r, 25)) continue;   // ahead, or abeam (the hull still beside it)
        const jammed = D.jam && D.jam.id === o.id, side = ox * uz - oz * ux, need = r + hw + 0.7 + (jammed ? D.off : Math.min(D.off, 1.4));   // side along n = (uz, -ux), the line's left normal: + = the obstacle is to the left
        if (Math.abs(side) < need && (!worst || Math.abs(t) < Math.abs(worst.t))) worst = { t, side, need, o };
      }
      if (worst) {   // a point beside it, on the side the line already passes; an obstacle abeam: a point ahead beside it
        const s = worst.side > 0 ? -1 : 1, ta = Math.max(worst.t, HL + 3), ax = p[0] + ux * ta, az = p[2] + uz * ta;
        const lat = worst.side + worst.need * s;   // lateral position of the aim point along n (+ = left): need metres from the obstacle, on the side the line already passes
        tx = ax + uz * lat; tz = az - ux * lat;
        D.avoiding = worst.o.id; D.avoidT = worst.t;
      } else D.avoiding = null;
    }
    const want = Math.atan2(-(tx - p[0]), -(tz - p[2]));   // heading to the target (same convention as fm heading)
    const err = wrap(want - hd); D.err = err;
    // ---- speed: slow for the turn and for the stop
    let vs = D.speed * Math.max(0.15, Math.cos(Math.min(Math.abs(err), 1.4)) ** 2);
    if (!D.loop) vs = Math.min(vs, Math.sqrt(2 * 0.9 * Math.max(0, togo - D.arrive * 0.5)) + 0.4);
    if (D.avoiding && D.avoidT < 14) vs = Math.min(vs, D.off > 0 ? 2.2 : 3);   // passing something close: a crawl (the steer narrows with speed; at 20 km/h the hull cut the corner into a parked car)
    // ---- steering: a yaw-rate loop (+ steer = right = heading decreases)
    const wantRate = clamp(err * 0.9, -0.55, 0.55), rate = fm.out.yawRate;
    const narrow = clamp(1 - Math.abs(v) * 3.6 / (pivot ? 45 : 34), pivot ? 0.3 : 0.22, 1);
    let steer = clamp(-(wantRate * 1.5 + (wantRate - rate) * 2.2), -1, 1) * narrow;
    if (Math.abs(err) > 1.0 && Math.abs(v) < 2.5) {   // facing away: turn on the spot (pivot) or creep round
      if (pivot) { inp.range = "N"; inp.throttle = 0.45; inp.brake = 0; inp.steer = clamp(-Math.sign(err), -1, 1); if (Math.abs(fm.out.yawRate) < 0.03) D.stuckT += dt; if (D.stuckT > 4) unstick(p, fx, fz, inp.steer, false); return inp; }
      vs = 1.6; steer = -Math.sign(err);
    }
    inp.steer = steer;
    speedTo(vs, dt);
    // ---- stuck? not moving for 4 s, or no progress along the route for 5 s, with a speed commanded
    if (vs > 0.8 && Math.abs(v) < 0.25) D.stuckT += dt; else D.stuckT = Math.max(0, D.stuckT - dt * 0.5);
    if (vs > 0.8 && D.best < Infinity) D.progT += dt;
    if (D.stuckT > 4 || D.progT > 5) {
      unstick(p, fx, fz, steer, fm.out.pitch > 0.12);
      if (D.state === 'stuck') return D.update(dt);
    }
    return inp;
  };
  return D;
}
