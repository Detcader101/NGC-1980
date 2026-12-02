// The feed's text on the client's side: the YAML subset of `ngc_arena::yaml` (read), `feed::fold` (deltas onto the
// state held), the transport's stamp, and the token estimate `yaml::tokens` (no tokenizer). Ported from
// native/crates/ngc-arena/src/{yaml,feed,wire}.rs; the subset is what the server writes and what an action may be:
// a block map at indent 0, values that are scalars, flow maps `{a: 1}`, flow lists `[1, 2]`, or a block list of flow
// items (`  - {..}`); `#` comments outside quotes; `---` / `...` markers. Anything else is refused.

export class ParseError extends Error {}

function stripComment(l) {
  let q = false;
  for (let i = 0; i < l.length; i++) {
    const c = l[i];
    if (c === '"' && (i === 0 || l[i - 1] !== '\\')) q = !q;
    else if (c === '#' && !q && (i === 0 || l[i - 1] === ' ')) return l.slice(0, i).trimEnd();
  }
  return l.trimEnd();
}

/** One document (block map, or a single flow value) to plain JS values. */
export function parse(text) {
  const lines = [];
  for (const raw of text.split('\n')) {
    if (raw.includes('\t')) throw new ParseError('a tab in the indentation');
    const l = stripComment(raw.replace(/\r$/, ''));
    const t = l.trimStart();
    if (t === '' || t === '---' || t === '...') continue;
    lines.push([l.length - t.length, t]);
  }
  if (lines.length === 0) return {};
  if (lines.length === 1 && (lines[0][1].startsWith('{') || lines[0][1].startsWith('['))) return flowAll(lines[0][1]);
  const at = { i: 0 };
  const n = block(lines, at, 0);
  if (at.i !== lines.length) throw new ParseError(`unexpected indentation at \`${lines[at.i][1]}\``);
  return n;
}

function block(lines, at, ind) {
  const t0 = lines[at.i][1];
  if (t0.startsWith('- ') || t0 === '-') {
    const out = [];
    while (at.i < lines.length && lines[at.i][0] === ind && (lines[at.i][1].startsWith('- ') || lines[at.i][1] === '-')) {
      const rest = lines[at.i][1].slice(1).trimStart();
      if (rest === '' || (rest.includes(': ') && !rest.startsWith('{'))) throw new ParseError('a block list item must be a flow value');
      out.push(flowAll(rest));
      at.i++;
    }
    return out;
  }
  const kv = {};
  while (at.i < lines.length && lines[at.i][0] === ind) {
    const [k, rest] = splitKey(lines[at.i][1]);
    if (Object.hasOwn(kv, k)) throw new ParseError(`key \`${k}\` twice`);
    at.i++;
    let v;
    if (rest === '') {
      if (at.i < lines.length && lines[at.i][0] > ind) v = block(lines, at, lines[at.i][0]);
      else if (at.i < lines.length && lines[at.i][0] === ind && lines[at.i][1].startsWith('- ')) v = block(lines, at, ind);
      else v = null;
    } else v = flowAll(rest);
    kv[k] = v;
  }
  if (at.i < lines.length && lines[at.i][0] > ind) throw new ParseError(`unexpected indentation at \`${lines[at.i][1]}\``);
  return kv;
}

function splitKey(t) {
  let k, rest;
  if (t.startsWith('"')) {
    const e = t.indexOf('"', 1);
    if (e < 0) throw new ParseError('unterminated key');
    if (t[e + 1] !== ':') throw new ParseError(`no \`:\` after the key in \`${t}\``);
    k = t.slice(1, e);
    rest = t.slice(e + 2);
  } else {
    const p = t.indexOf(':');
    if (p < 0) throw new ParseError(`not \`key: value\`: \`${t}\``);
    k = t.slice(0, p).trim();
    rest = t.slice(p + 1);
  }
  if (rest !== '' && !rest.startsWith(' ')) throw new ParseError(`no space after \`:\` in \`${t}\``);
  if (k === '') throw new ParseError('an empty key');
  return [k, rest.trim()];
}

function flowAll(s) {
  const at = { i: 0 };
  const n = flow(s, at);
  while (s[at.i] === ' ') at.i++;
  if (at.i !== s.length) throw new ParseError(`trailing text \`${s.slice(at.i)}\``);
  return n;
}

function flow(s, at) {
  while (s[at.i] === ' ') at.i++;
  if (at.i >= s.length) throw new ParseError('a value is missing');
  const c = s[at.i];
  if (c === '{') {
    at.i++;
    const kv = {};
    for (;;) {
      while (s[at.i] === ' ') at.i++;
      if (s[at.i] === '}') { at.i++; break; }
      const k = flow(s, at);
      if (typeof k !== 'string' && typeof k !== 'number') throw new ParseError('a map key must be a word');
      while (s[at.i] === ' ') at.i++;
      if (s[at.i] !== ':') throw new ParseError(`no \`:\` after \`${k}\``);
      at.i++;
      const v = flow(s, at);
      if (Object.hasOwn(kv, String(k))) throw new ParseError(`key \`${k}\` twice`);
      kv[String(k)] = v;
      while (s[at.i] === ' ') at.i++;
      if (s[at.i] === ',') at.i++;
      else if (s[at.i] !== '}') throw new ParseError('a flow map is not closed');
    }
    return kv;
  }
  if (c === '[') {
    at.i++;
    const l = [];
    for (;;) {
      while (s[at.i] === ' ') at.i++;
      if (s[at.i] === ']') { at.i++; break; }
      l.push(flow(s, at));
      while (s[at.i] === ' ') at.i++;
      if (s[at.i] === ',') at.i++;
      else if (s[at.i] !== ']') throw new ParseError('a flow list is not closed');
    }
    return l;
  }
  if (c === '"') {
    at.i++;
    let out = '';
    while (at.i < s.length && s[at.i] !== '"') {
      if (s[at.i] === '\\' && at.i + 1 < s.length) {
        at.i++;
        out += s[at.i] === 'n' ? '\n' : s[at.i];
      } else out += s[at.i];
      at.i++;
    }
    if (at.i >= s.length) throw new ParseError('unterminated string');
    at.i++;
    return out;
  }
  if ('&*!|>'.includes(c)) throw new ParseError('anchors, tags and block scalars are not taken');
  const st = at.i;
  while (at.i < s.length && !',]}'.includes(s[at.i])) {
    if (s[at.i] === ':' && (at.i + 1 >= s.length || s[at.i + 1] === ' ')) break;
    at.i++;
  }
  return scalar(s.slice(st, at.i).trim());
}

function scalar(t) {
  if (t === 'true') return true;
  if (t === 'false') return false;
  if (t === 'null' || t === '~' || t === '') return null;
  if (/^[-+.0-9]+$/.test(t) && Number.isFinite(Number(t))) return Number(t);
  return t;
}

/** A value at a dotted path (`hud.agl_m`). */
export function path(n, p) {
  let x = n;
  for (const k of p.split('.')) {
    if (x === null || typeof x !== 'object' || Array.isArray(x)) return undefined;
    x = x[k];
  }
  return x;
}

const isMap = (x) => x !== null && typeof x === 'object' && !Array.isArray(x);
const keyed = (l) => l.every((x) => isMap(x) && Object.hasOwn(x, 'id'));
const clone = (x) => (x === null || typeof x !== 'object' ? x : structuredClone(x));

function merge(d, s) {
  for (const [k, v] of Object.entries(s)) {
    const dv = d[k];
    if (isMap(dv) && isMap(v)) merge(dv, v);
    else if (Array.isArray(dv) && Array.isArray(v) && v.length > 0 && keyed(v) && keyed(dv)) {
      for (const it of v) {
        const j = dv.findIndex((x) => x.id === it.id);
        if (j >= 0) dv[j] = clone(it);
        else dv.push(clone(it));
      }
    } else d[k] = clone(v);
  }
}

function removePath(n, p) {
  const dot = p.indexOf('.');
  if (dot < 0) { delete n[p]; return; }
  const head = p.slice(0, dot), rest = p.slice(dot + 1);
  const c = n[head];
  if (Array.isArray(c)) n[head] = c.filter((x) => !(isMap(x) && x.id === rest));
  else if (isMap(c)) removePath(c, rest);
}

/**
 * Fold a frame onto the state held (feed.rs `fold`). Returns the new state, or null when the frame cannot be folded
 * (a delta on a frame not held: ask for a resync).
 */
export function fold(state, frame) {
  const kind = frame.kind ?? 'full';
  if (kind === 'full' || state == null) return kind === 'full' ? clone(frame) : null;
  if (frame.base !== state.seq) return null;
  const st = clone(state);
  merge(st, frame);
  for (const p of Array.isArray(frame.gone) ? frame.gone : []) if (typeof p === 'string') removePath(st, p);
  delete st.gone;
  delete st.base;
  if (!Object.hasOwn(frame, 'ack')) delete st.ack;
  return st;
}

/** The transport's stamp (`# wall_us: N` as the first line), in unix microseconds. */
export function stampOf(doc) {
  const m = /^# wall_us: (\d+)/.exec(doc);
  return m ? Number(m[1]) : null;
}

/** The document without the transport's comment lines (what a model is shown: the feed's own text). */
export function feedText(doc) {
  return doc.split('\n').filter((l) => !l.startsWith('# wall_us:')).join('\n').trimEnd() + '\n';
}

/**
 * The tokens of `s` without a tokenizer (yaml.rs `tokens`: the pre-tokens of a cl100k-style split, applied by hand).
 * A lower bound; real tokenizers of 2024-26 exceed it by about 15 % on this kind of text.
 */
export function tokensLowerBound(s) {
  const b = Buffer.from(s, 'utf8');
  const alpha = (c) => (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c >= 0x80;
  const digit = (c) => c >= 48 && c <= 57;
  const ws = (c) => c === 32 || c === 10 || c === 9 || c === 13 || c === 12 || c === 11;
  const punct = (c) => !alpha(c) && !digit(c) && !ws(c);
  let i = 0, n = 0;
  while (i < b.length) {
    const c = b[i];
    n++;
    if (alpha(c) || (c !== 10 && !digit(c) && i + 1 < b.length && alpha(b[i + 1]))) {
      i++;
      while (i < b.length && alpha(b[i])) i++;
    } else if (digit(c)) {
      let k = 0;
      while (i < b.length && digit(b[i]) && k < 3) { i++; k++; }
    } else if (punct(c) || (c === 32 && i + 1 < b.length && punct(b[i + 1]))) {
      i++;
      while (i < b.length && punct(b[i])) i++;
      while (i < b.length && b[i] === 10) i++;
    } else if (c === 10 || c === 32) {
      while (i < b.length && b[i] === 32) i++;
      while (i < b.length && b[i] === 10) i++;
      while (i < b.length && b[i] === 32 && i + 1 < b.length && b[i + 1] === 32) i++;
    } else i++;
  }
  return n;
}

/** A number as an action prints it: at most `d` decimals, no trailing zeros, no `-0`. */
export function num(x, d = 3) {
  let s = Number(x).toFixed(d);
  if (s.includes('.')) s = s.replace(/0+$/, '').replace(/\.$/, '');
  return /^-0?$/.test(s) ? '0' : s;
}

/** One value in flow style (for actions and logs). */
export function flowText(v) {
  if (v === null || v === undefined) return 'null';
  if (typeof v === 'number') return num(v);
  if (typeof v === 'boolean') return String(v);
  if (typeof v === 'string') return /^[A-Za-z_][A-Za-z0-9_.\-/+%]*$/.test(v) && !['true', 'false', 'null'].includes(v) ? v : JSON.stringify(v);
  if (Array.isArray(v)) return `[${v.map(flowText).join(', ')}]`;
  return `{${Object.entries(v).map(([k, x]) => `${k}: ${flowText(x)}`).join(', ')}}`;
}

/** A map as a block document (one `key: flow` line each). */
export function docText(m) {
  return Object.entries(m).map(([k, v]) => `${k}: ${flowText(v)}\n`).join('');
}
