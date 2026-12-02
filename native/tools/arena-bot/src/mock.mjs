// The mock model: a local function behind the model's own interface (`call(prefix, user) -> stream of text`), with
// a set delay and a canned policy: the scripted pilot's law (ngc-arena src/pilot.rs), ported. It reads only the frame
// text it is given (and keeps its own memory, as pilot.rs does). With the inner loop it answers with holds (where to
// go, how fast, how high: the law's own targets); on the bare controls it answers with the law's controls, its gains
// softened to its loop (the frame interval plus its delay), as pilot.rs softens them. It costs nothing and is never
// written to the ledger.

import { parse, fold, num } from './feedtext.mjs';

const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));
const wrap180 = (a) => { let x = a % 360; if (x > 180) x -= 360; if (x <= -180) x += 360; return x; };
const rad = (d) => d * Math.PI / 180, deg = (r) => r * 180 / Math.PI;
const KT = 1.944;

export class MockPilot {
  constructor({ inner, delayMs }) {
    this.inner = inner;
    this.lat = delayMs / 1000;
    this.phase = 'wait';
    this.lastT = null;
    this.coll = 0;
    this.pos = [0, 0];
    this.pad = null;
    this.started = false;
    this.ball = 0;
    this.vi = [0, 0];
  }

  /** The newest frame's text (a full frame) to the answer's text. */
  decide(frameText) {
    const st = fold(null, parse(frameText));
    if (!st) return 'set: {}\n...\n';
    const t = st.t ?? 0;
    const dt = this.lastT == null ? 0 : clamp(t - this.lastT, 0, 2);
    this.lastT = t;
    const g = clamp(0.25 / Math.max(this.lat + dt, 1e-3), 0.15, 1);
    const hud = st.hud ?? {};
    const nr = hud.nr_pct ?? 0, tq = hud.tq_psi ?? 0, agl = hud.agl_m ?? 0, hdg = hud.hdg_deg ?? 0;
    const spd = (hud.spd_kt ?? 0) / KT;
    const vs = st.panel?.vsi_fpm ?? hud.vs_fpm ?? 0;
    const onSkids = hud.state === 'on-skids';
    const hint = hud.hint ?? '';
    const df = st.ground?.drift_fwd_kt, dr = st.ground?.drift_right_kt;
    const [vf, vr] = df !== undefined && dr !== undefined ? [df / KT, dr / KT] : [spd, 0];
    const s = Math.sin(rad(hdg)), c = Math.cos(rad(hdg));
    this.pos[0] += (s * vf + c * vr) * dt;
    this.pos[1] += (c * vf - s * vr) * dt;
    if (!this.pad) {
      const b = rad(st.task?.brg_deg ?? 0), d = st.task?.dist_m ?? 0;
      this.pad = [Math.sin(b) * d, Math.cos(b) * d];
    }
    const dest = st.task?.dest ?? '';
    const seen = (st.view ?? []).find((x) => x.id === dest);
    if (seen) {
      const rel = seen.brg_deg ?? 0, el = seen.el_deg ?? 0, r = seen.rng_m?.[0] ?? 1e4;
      const dh = el < -12 && agl < 80 ? Math.max(agl, 0.5) / Math.tan(rad(-el)) : r * Math.cos(rad(el));
      const b = rad(hdg + rel);
      const p = [this.pos[0] + Math.sin(b) * dh, this.pos[1] + Math.cos(b) * dh];
      const w = dh < 150 ? 0.6 : 0.25;
      this.pad = [this.pad[0] + (p[0] - this.pad[0]) * w, this.pad[1] + (p[1] - this.pad[1]) * w];
    }
    const dx = this.pad[0] - this.pos[0], dn = this.pad[1] - this.pos[1];
    const dist = Math.hypot(dx, dn);
    const brg = (deg(Math.atan2(dx, dn)) + 360) % 360;
    const rel = wrap180(brg - hdg);
    const elPad = -deg(Math.atan2(Math.max(agl, 1), Math.max(dist, 1)));
    const head = `head: {yaw_deg: ${num(clamp(rel, -150, 150), 0)}, pitch_deg: ${num(clamp(elPad + 3, -80, -9), 0)}}\n`;
    let out = '';
    if (!this.started) { this.started = true; out += 'press: [sas_on]\n'; }
    if (this.phase === 'wait' && nr >= 97 && !hint.includes('ROLLING') && !hint.includes('COMING UP')) this.phase = 'lift';
    if (this.phase === 'lift' && agl >= 3) this.phase = 'fly';
    if (this.phase === 'fly' && onSkids && dist < 15) this.phase = 'down';

    let vT = Math.min(Math.sqrt(2 * 0.35 * Math.max(dist - 1, 0)), 30);
    if (agl < 15 && dist > 60) vT = Math.min(vT, 8);
    const over = dist < 3 && Math.hypot(vf, vr) < 1;
    const hT = Math.min(5 + 0.08 * dist, 60);

    if (this.inner) {
      const hold = { wait: '{vs_fpm: 0}', lift: '{vs_fpm: 300, gs_kt: 0}', down: '{vs_fpm: -500, gs_kt: 0}' }[this.phase]
        ?? (over ? `{vs_fpm: ${agl > 3 ? -200 : -100}, gs_kt: 0}` : `{agl_m: ${num(hT, 1)}, gs_kt: ${num(vT * KT, 1)}, trk_deg: ${num(brg, 0)}}`);
      return `${out}hold: ${hold}\n${head}...\n`;
    }
    // the bare controls: pilot.rs `act`, gains softened to the loop
    let cyc = [0, 0], pedal = 0, vsT = NaN;
    if (this.phase === 'lift') {
      this.coll += tq > 44 ? -0.10 * dt : 0.16 * dt;
      this.coll = clamp(this.coll, 0, 0.72);
    }
    if (this.phase === 'fly') {
      const sr = Math.sin(rad(rel)), cr = Math.cos(rad(rel));
      const ef = vT * cr - vf, er = vT * sr - vr;
      this.vi[1] = clamp(this.vi[1] - ef * 0.02 * g * dt, -0.5, 0.5);
      this.vi[0] = clamp(this.vi[0] + er * 0.02 * g * dt, -0.5, 0.5);
      const pitch = clamp(-ef * 0.03 * g, -0.2, 0.15), bank = clamp(er * 0.04 * g, -0.35, 0.35);
      cyc = [clamp(bank / 0.55 + this.vi[0], -0.7, 0.7), clamp(pitch / 0.33 + this.vi[1], -0.7, 0.7)];
      const b = st.panel?.slip;
      if (b !== undefined && spd > 18) {
        this.ball = clamp(this.ball + b * 0.6 * g * dt, -0.6, 0.6);
        pedal = clamp(b * 0.8 * g + this.ball, -0.8, 0.8);
      } else {
        this.ball *= 0.5 ** dt;
        if (dist > 20 && spd < 12) pedal = clamp(rel * 0.015 * g, -0.5, 0.5);
      }
      vsT = over ? (agl > 3 ? -200 : -100) : clamp((hT - agl) * 40, -600, 600);
      this.coll = clamp(this.coll + (vsT - vs) * 0.00012 * Math.sqrt(g) * dt, 0.05, 0.85);
      if (tq > 46) this.coll -= 0.05 * dt;
    }
    if (this.phase === 'down') this.coll = Math.max(0, this.coll - 0.3 * dt);
    const cmd = Number.isNaN(vsT) ? this.coll : clamp(this.coll + (vsT - vs) * 0.00015 * Math.sqrt(g), 0, 0.9);
    out += `set: {cyclic: [${num(cyc[0])}, ${num(cyc[1])}], collective: ${num(clamp(cmd, 0, 1))}, pedal: ${num(pedal)}}\n`;
    return `${out}${head}...\n`;
  }
}

/** The mock as a model: the same interface as the real one (see model.mjs), no cost, a fixed delay. */
export class MockModel {
  constructor({ inner, delayMs }) {
    this.id = 'mock';
    this.delayMs = delayMs;
    this.pilot = new MockPilot({ inner, delayMs });
  }

  /** `user` is the user message; the frame is the text after its `frame:` marker line. */
  async call({ frameText, onText }) {
    const t0 = performance.now();
    const text = this.pilot.decide(frameText);
    await new Promise((r) => setTimeout(r, this.delayMs));
    const tFirst = performance.now() - t0;
    onText?.(text);
    return {
      text, stop: 'end_turn', ttftMs: tFirst, endMs: performance.now() - t0,
      usage: { input_tokens: 0, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 0 },
      billed: false,
    };
  }
}
