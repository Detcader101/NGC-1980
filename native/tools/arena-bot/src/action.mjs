// The model's answer: one YAML document, read strictly (as ngc-arena src/action.rs reads an action: an unknown key, a
// value of the wrong kind or out of range refuses it whole). The harness adds `seq`; `hold` exists only with the inner
// loop. `resync` and `rate_hz` are the harness's, not the model's.

import { parse } from './feedtext.mjs';
import { HOLD_KEYS } from './inner.mjs';

export const PRESS = ['sas', 'sas_on', 'sas_off', 'force_trim', 'engine', 'hyd_boost', 'fire_ext', 'landing_light'];

const isMap = (x) => x !== null && typeof x === 'object' && !Array.isArray(x);

function num(x, what, lo, hi) {
  if (typeof x !== 'number' || !Number.isFinite(x)) throw new Error(`${what}: not a number`);
  if (!(x >= lo && x <= hi)) throw new Error(`${what}: ${x} is outside ${lo}..${hi}`);
  return x;
}

function keys(m, what, allowed) {
  if (!isMap(m)) throw new Error(`${what}: not a map`);
  for (const k of Object.keys(m)) if (!allowed.includes(k)) throw new Error(`${what}: unknown key \`${k}\``);
}

/** A line that can open the document: a comment or one of the action's keys at the margin. */
const OPENER = /^(#|(hold|set|press|head):)/;

/**
 * The document out of a model's text: code fences dropped, prose lines before the first line that opens the
 * document dropped (a preamble: the first flights showed thinking-off answers often start with a sentence), ended by
 * its `...` line (or the text's end). Nothing inside the document is forgiven: it is then read strictly.
 */
export function documentOf(text) {
  let t = text.replace(/^\s*```[a-z]*\s*\n/i, '');
  const end = /(^|\n)\.\.\.[ \t]*(\n|$)/.exec(t);
  if (end) t = t.slice(0, end.index + end[1].length);
  const lines = t.replace(/\n```\s*$/, '').split('\n');
  const first = lines.findIndex((l) => OPENER.test(l));
  return (first > 0 ? lines.slice(first) : lines).join('\n').trim() + '\n';
}

/** Whether the text had prose before its document (counted per run; the decision is still read). */
export function hasPreamble(text) {
  const lines = text.replace(/^\s*```[a-z]*\s*\n/i, '').split('\n').filter((l) => l.trim());
  return lines.length > 0 && !OPENER.test(lines[0]) && lines.some((l) => OPENER.test(l));
}

/** Whether a streamed text already holds a closed document (`...` on a line of its own). */
export const closed = (text) => /(^|\n)\.\.\.[ \t]*(\n|$)/.test(text);

/** Read a decision. `inner`: whether `hold` is offered. Throws with the reason. */
export function readDecision(text, inner) {
  const n = parse(documentOf(text));
  if (!isMap(n)) throw new Error('action: not a map');
  keys(n, 'action', inner ? ['set', 'press', 'head', 'hold'] : ['set', 'press', 'head']);
  const d = {};
  if (n.set != null) {
    keys(n.set, 'set', ['cyclic', 'collective', 'pedal']);
    d.set = {};
    if (n.set.cyclic != null) {
      const c = n.set.cyclic;
      if (!Array.isArray(c) || c.length !== 2) throw new Error('set.cyclic: not [x, y]');
      d.set.cyclic = [num(c[0], 'set.cyclic x', -1, 1), num(c[1], 'set.cyclic y', -1, 1)];
    }
    if (n.set.collective != null) d.set.collective = num(n.set.collective, 'set.collective', 0, 1);
    if (n.set.pedal != null) d.set.pedal = num(n.set.pedal, 'set.pedal', -1, 1);
  }
  if (n.press != null) {
    if (!Array.isArray(n.press)) throw new Error('press: not a list');
    for (const b of n.press) if (!PRESS.includes(b)) throw new Error(`press: unknown button \`${b}\``);
    d.press = n.press;
  }
  if (n.head != null) {
    keys(n.head, 'head', ['yaw_deg', 'pitch_deg']);
    d.head = {};
    if (n.head.yaw_deg != null) d.head.yaw_deg = num(n.head.yaw_deg, 'head.yaw_deg', -180, 180);
    if (n.head.pitch_deg != null) d.head.pitch_deg = num(n.head.pitch_deg, 'head.pitch_deg', -90, 90);
  }
  if (n.hold != null) {
    keys(n.hold, 'hold', Object.keys(HOLD_KEYS));
    d.hold = {};
    for (const [k, [lo, hi]] of Object.entries(HOLD_KEYS)) if (n.hold[k] != null) d.hold[k] = num(n.hold[k], `hold.${k}`, lo, hi);
    if ('trk_deg' in d.hold && 'trk_rel_deg' in d.hold) throw new Error('hold: trk_deg and trk_rel_deg both');
    if ('vs_fpm' in d.hold && 'agl_m' in d.hold) throw new Error('hold: vs_fpm and agl_m both');
  }
  return d;
}
