// The verified track's inner loop, version 1 (ARENA.md "Two layers, declared"): code that holds what the model decided
// on every frame it is given, between decisions. Published here; the same for every model.
//
// What the model may hold (`hold:` in its action), each until it sets it again, and why each is no more than a pilot's
// own hands do (every input is a number the frame already gives him; every output is a control he moves; nothing
// navigates, nothing knows where the pad is, nothing lands or lifts off by itself):
// - `vs_fpm` (-1500..1500): the left hand on the collective holding a rate of climb read off the VSI;
// - `agl_m` (0..300): the same hand holding a height over the ground read off the HUD's AGL (a vertical-speed hold
//   toward it: 40 fpm a metre, at most 600 fpm); the later of `vs_fpm` / `agl_m` set is the one held;
// - `gs_kt` (0..120) with `trk_deg` (compass, 0..360) or `trk_rel_deg` (from the nose of the frame answered,
//   -180..180, turned into a compass track with that frame's heading): the right hand on the cyclic holding a speed
//   and a direction over the ground (the HUD's ground speed and heading; the ground's drift when low), through the
//   attitude the stability assist commands; `gs_kt: 0` is a hover over the spot;
// - `hdg_deg` (compass): the feet holding a heading when slow (below 18 m/s); at speed the feet keep the slip ball in
//   the middle, as a pilot's do. Without it the nose follows the held track when moving (above 2 m/s), else the
//   pedals rest.
// Its own discipline, a careful pilot's: the collective eases off above 46 psi of torque (limit 50) and is not raised
// with the rotor below 95 %; on the skids with no climb asked it is lowered to the bottom. With a climb asked on the
// skids it raises the collective as the program's --autofly does (easing off above 44 psi) until she flies.
// A control set directly (`set:`) is passed through and releases its hold (`set.collective` releases vs/agl,
// `set.cyclic` releases gs/trk, `set.pedal` releases hdg) until a hold is given again. `press` and `head` pass through.
// It turns the stability assist on in its first action (its gains assume the attitude command; a pilot turns it on
// before lifting).
// The gains are the scripted pilot's (ngc-arena src/pilot.rs) at its full loop rate (g = 1).

export const INNER_VERSION = 'inner-v1';

const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));
const wrap180 = (a) => { let x = a % 360; if (x > 180) x -= 360; if (x <= -180) x += 360; return x; };
const KT = 1.944;

/** The hold keys and their ranges (an action outside them is refused whole, as the server refuses one). */
export const HOLD_KEYS = {
  vs_fpm: [-1500, 1500], agl_m: [0, 300], gs_kt: [0, 120], trk_deg: [0, 360], trk_rel_deg: [-180, 180], hdg_deg: [0, 360],
};

export class InnerLoop {
  constructor() {
    this.hold = { vert: null, vel: null, hdg: null }; // vert: {vs} | {agl}; vel: {gs, trk}; hdg: number
    this.direct = { cyclic: null, collective: null, pedal: null };
    this.coll = null;
    this.vi = [0, 0];
    this.ball = 0;
    this.lastT = null;
    this.started = false;
    this.pending = { press: [], head: null };
  }

  /** Apply a decision (already validated) read against `frame` (the folded state the model was shown). */
  decide(dec, frame) {
    const h = dec.hold ?? {};
    if ('vs_fpm' in h) { this.hold.vert = { vs: h.vs_fpm }; this.direct.collective = null; }
    if ('agl_m' in h) { this.hold.vert = { agl: h.agl_m }; this.direct.collective = null; }
    if ('gs_kt' in h || 'trk_deg' in h || 'trk_rel_deg' in h) {
      const hdg = frame?.hud?.hdg_deg ?? 0;
      const prev = this.hold.vel ?? { gs: 0, trk: hdg };
      let trk = prev.trk;
      if ('trk_deg' in h) trk = h.trk_deg;
      else if ('trk_rel_deg' in h) trk = (hdg + h.trk_rel_deg + 360) % 360;
      this.hold.vel = { gs: 'gs_kt' in h ? h.gs_kt : prev.gs, trk };
      this.direct.cyclic = null;
    }
    if ('hdg_deg' in h) { this.hold.hdg = h.hdg_deg; this.direct.pedal = null; }
    const s = dec.set ?? {};
    if (s.cyclic) { this.direct.cyclic = s.cyclic; this.hold.vel = null; }
    if (s.collective !== undefined) { this.direct.collective = s.collective; this.hold.vert = null; this.coll = s.collective; }
    if (s.pedal !== undefined) { this.direct.pedal = s.pedal; this.hold.hdg = null; }
    if (dec.press?.length) this.pending.press.push(...dec.press);
    if (dec.head) this.pending.head = { ...(this.pending.head ?? {}), ...dec.head };
  }

  /** One frame (the folded state): the action's body (no `seq`), as a map. */
  step(st) {
    const t = st.t ?? 0;
    const dt = this.lastT == null ? 0 : clamp(t - this.lastT, 0, 0.5);
    this.lastT = t;
    const hud = st.hud ?? {};
    const nr = hud.nr_pct ?? 0, tq = hud.tq_psi ?? 0, agl = hud.agl_m ?? 0, hdg = hud.hdg_deg ?? 0;
    const spd = (hud.spd_kt ?? 0) / KT;
    const vs = st.panel?.vsi_fpm ?? hud.vs_fpm ?? 0;
    const onSkids = hud.state === 'on-skids';
    const df = st.ground?.drift_fwd_kt, dr = st.ground?.drift_right_kt;
    const [vf, vr] = df !== undefined && dr !== undefined ? [df / KT, dr / KT] : [spd, 0];
    if (this.coll == null) this.coll = st.controls?.collective ?? 0;
    const out = {};

    // collective
    let coll;
    if (this.direct.collective != null) coll = this.direct.collective;
    else if (this.hold.vert) {
      const v = this.hold.vert;
      const vsT = 'vs' in v ? v.vs : clamp((v.agl - agl) * 40, -600, 600);
      if (onSkids && vsT <= 0) {
        this.coll = Math.max(0, this.coll - 0.3 * dt);
        coll = this.coll;
      } else if (onSkids && agl < 1.5) {
        if (nr >= 95) this.coll += tq > 44 ? -0.10 * dt : 0.16 * dt;
        this.coll = clamp(this.coll, 0, 0.72);
        coll = this.coll;
      } else {
        const e = vsT - vs;
        this.coll = clamp(this.coll + e * 0.00012 * dt, 0.05, 0.85);
        if (tq > 46) this.coll -= 0.05 * dt;
        if (nr < 95 && e > 0) this.coll -= 0.05 * dt;
        coll = clamp(this.coll + e * 0.00015, 0, 0.9);
      }
    }
    // cyclic
    let cyc;
    if (this.direct.cyclic) cyc = this.direct.cyclic;
    else if (this.hold.vel) {
      if (onSkids && agl < 0.5) { this.vi = [0, 0]; cyc = [0, 0]; }
      else {
        const v = this.hold.vel.gs / KT;
        const rel = wrap180(this.hold.vel.trk - hdg) * Math.PI / 180;
        const ef = v * Math.cos(rel) - vf, er = v * Math.sin(rel) - vr;
        this.vi[1] = clamp(this.vi[1] - ef * 0.02 * dt, -0.5, 0.5);
        this.vi[0] = clamp(this.vi[0] + er * 0.02 * dt, -0.5, 0.5);
        const pitch = clamp(-ef * 0.03, -0.2, 0.15), bank = clamp(er * 0.04, -0.35, 0.35);
        cyc = [clamp(bank / 0.55 + this.vi[0], -0.7, 0.7), clamp(pitch / 0.33 + this.vi[1], -0.7, 0.7)];
      }
    }
    // pedals
    let pedal;
    if (this.direct.pedal != null) pedal = this.direct.pedal;
    else if (this.hold.vel || this.hold.hdg != null) {
      const b = st.panel?.slip;
      if (b !== undefined && spd > 18) {
        this.ball = clamp(this.ball + b * 0.6 * dt, -0.6, 0.6);
        pedal = clamp(b * 0.8 + this.ball, -0.8, 0.8);
      } else {
        this.ball *= 0.5 ** dt;
        const want = this.hold.hdg ?? (this.hold.vel && this.hold.vel.gs / KT > 2 ? this.hold.vel.trk : null);
        pedal = want == null || onSkids ? 0 : clamp(wrap180(want - hdg) * 0.015, -0.5, 0.5);
      }
    }
    const set = {};
    if (cyc) set.cyclic = cyc;
    if (coll !== undefined) set.collective = clamp(coll, 0, 1);
    if (pedal !== undefined) set.pedal = pedal;
    if (Object.keys(set).length) out.set = set;
    const press = [...this.pending.press];
    if (!this.started) { this.started = true; if (!press.includes('sas_on') && !press.includes('sas_off')) press.unshift('sas_on'); }
    if (press.length) out.press = press;
    if (this.pending.head) out.head = this.pending.head;
    this.pending = { press: [], head: null };
    return out;
  }
}
