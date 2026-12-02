// The seat's feed as the viewer reads it: the YAML subset ngc-arena writes (yaml.rs `to_yaml`), folded as an agent's
// client folds it (feed.rs `fold`), every scalar kept as the text the feed printed it as (so what is shown is what
// was sent, digit for digit).
//
// A value is a string (a scalar's raw text: `-4.0`, `flying`, `"A B"`), an array (a list) or a plain object (a map,
// keys in the order they came).

/** One document: a block map of `key: flow value` lines, a key with an indented block, `- {flow}` list items. */
export function parse(text) {
  const lines = [];
  for (const raw of text.split('\n')) {
    const l = stripComment(raw);
    const t = l.trimStart();
    if (!t || t === '---' || t === '...') continue;
    lines.push([l.length - t.length, t]);
  }
  if (!lines.length) return {};
  if (lines.length === 1 && (lines[0][1][0] === '{' || lines[0][1][0] === '[')) return flowAll(lines[0][1]);
  const i = { v: 0 };
  const n = block(lines, i, 0);
  if (i.v !== lines.length) throw new Error(`unexpected indentation at \`${lines[i.v][1]}\``);
  return n;
}

function stripComment(l) {
  let q = false;
  for (let i = 0; i < l.length; i++) {
    const c = l[i];
    if (c === '"' && (i === 0 || l[i - 1] !== '\\')) q = !q;
    else if (c === '#' && !q && (i === 0 || l[i - 1] === ' ')) return l.slice(0, i).trimEnd();
  }
  return l.trimEnd();
}

function block(lines, i, ind) {
  if (lines[i.v][1].startsWith('- ')) {
    const out = [];
    while (i.v < lines.length && lines[i.v][0] === ind && lines[i.v][1].startsWith('- ')) {
      out.push(flowAll(lines[i.v][1].slice(2).trim()));
      i.v++;
    }
    return out;
  }
  const m = {};
  while (i.v < lines.length && lines[i.v][0] === ind) {
    const t = lines[i.v][1];
    const p = t.indexOf(':');
    if (p < 0) throw new Error(`not \`key: value\`: \`${t}\``);
    const k = t.slice(0, p).trim().replace(/^"(.*)"$/, '$1');
    const rest = t.slice(p + 1).trim();
    i.v++;
    if (rest) m[k] = flowAll(rest);
    else if (i.v < lines.length && lines[i.v][0] > ind) m[k] = block(lines, i, lines[i.v][0]);
    else if (i.v < lines.length && lines[i.v][0] === ind && lines[i.v][1].startsWith('- ')) m[k] = block(lines, i, ind);
    else m[k] = 'null';
  }
  return m;
}

function flowAll(s) {
  const p = { s, i: 0 };
  const v = flow(p);
  ws(p);
  if (p.i !== s.length) throw new Error(`trailing text \`${s.slice(p.i)}\``);
  return v;
}

function ws(p) {
  while (p.i < p.s.length && p.s[p.i] === ' ') p.i++;
}

function flow(p) {
  ws(p);
  const c = p.s[p.i];
  if (c === '{') {
    p.i++;
    const m = {};
    ws(p);
    if (p.s[p.i] === '}') {
      p.i++;
      return m;
    }
    for (;;) {
      ws(p);
      const k = scalar(p, ':');
      if (p.s[p.i] !== ':') throw new Error(`no \`:\` after ${k}`);
      p.i++;
      m[k.replace(/^"(.*)"$/, '$1')] = flow(p);
      ws(p);
      if (p.s[p.i] === ',') {
        p.i++;
        continue;
      }
      if (p.s[p.i] === '}') {
        p.i++;
        return m;
      }
      throw new Error(`bad map at \`${p.s.slice(p.i)}\``);
    }
  }
  if (c === '[') {
    p.i++;
    const l = [];
    ws(p);
    if (p.s[p.i] === ']') {
      p.i++;
      return l;
    }
    for (;;) {
      l.push(flow(p));
      ws(p);
      if (p.s[p.i] === ',') {
        p.i++;
        continue;
      }
      if (p.s[p.i] === ']') {
        p.i++;
        return l;
      }
      throw new Error(`bad list at \`${p.s.slice(p.i)}\``);
    }
  }
  return scalar(p, '');
}

/** A scalar's raw text: a quoted string with its quotes, or a plain run up to `,` `}` `]` (or `:` for a key). */
function scalar(p, stop) {
  const s = p.s;
  const a = p.i;
  if (s[a] === '"') {
    let i = a + 1;
    while (i < s.length && s[i] !== '"') i += s[i] === '\\' ? 2 : 1;
    p.i = i + 1;
    return s.slice(a, p.i);
  }
  let i = a;
  while (i < s.length && !',}]'.includes(s[i]) && !(stop && s[i] === stop && (s[i + 1] === ' ' || i + 1 === s.length))) i++;
  p.i = i;
  return s.slice(a, i).trimEnd();
}

export const isMap = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
const keyed = (l) => Array.isArray(l) && l.every((x) => isMap(x) && typeof x.id === 'string');
const clone = (v) => (typeof v === 'string' ? v : JSON.parse(JSON.stringify(v)));

/** feed.rs `fold`: a full frame replaces what is held; a delta merges onto the frame it names as `base`. Answers the
 * new state, or null when the delta's base is not the frame held (the reader then asks for `resync`). */
export function fold(state, frame) {
  const kind = frame.kind || 'full';
  if (kind === 'full' || !state) return kind === 'full' ? clone(frame) : null;
  if (Number(frame.base) !== Number(state.seq)) return null;
  const st = clone(state);
  merge(st, frame);
  for (const p of frame.gone || []) removePath(st, p);
  delete st.gone;
  delete st.base;
  if (!('ack' in frame)) delete st.ack;
  return st;
}

function merge(d, s) {
  for (const [k, v] of Object.entries(s)) {
    if (isMap(d[k]) && isMap(v)) merge(d[k], v);
    else if (Array.isArray(d[k]) && keyed(v) && v.length && keyed(d[k])) {
      for (const it of v) {
        const j = d[k].findIndex((x) => x.id === it.id);
        if (j >= 0) d[k][j] = clone(it);
        else d[k].push(clone(it));
      }
    } else d[k] = clone(v);
  }
}

function removePath(n, p) {
  const dot = p.indexOf('.');
  if (dot < 0) {
    delete n[p];
    return;
  }
  const head = p.slice(0, dot);
  const rest = p.slice(dot + 1);
  if (Array.isArray(n[head])) n[head] = n[head].filter((x) => x.id !== rest);
  else if (isMap(n[head])) removePath(n[head], rest);
}

export const HEADER = ['v', 'seq', 'base', 't', 'kind', 'ack', 'gone'];

/** ngc_arena::watch::canonical: header and `sound.cues` left out, keys sorted, things with ids sorted by id. */
export function canon(frame) {
  const f = clone(frame);
  if (isMap(f.sound)) delete f.sound.cues;
  const go = (v, top) => {
    if (typeof v === 'string') return v;
    if (Array.isArray(v)) {
      const l = keyed(v) ? [...v].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0)) : v;
      return `[${l.map((x) => go(x, false)).join(',')}]`;
    }
    const ks = Object.keys(v)
      .filter((k) => !top || !HEADER.includes(k))
      .sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    return `{${ks.map((k) => `${k}:${go(v[k], false)}`).join(',')}}`;
  };
  return go(f, true);
}

/** The leaves of a frame's content: dotted path -> printed text (a list of scalars is one leaf; a thing with an id
 * is `view.<id>.<key>`). */
export function leaves(frame) {
  const out = {};
  const go = (v, path) => {
    if (typeof v === 'string') out[path] = v;
    else if (Array.isArray(v)) {
      if (keyed(v)) for (const it of v) go(it, `${path}.${it.id}`);
      else out[path] = `[${v.map((x) => (typeof x === 'string' ? x : JSON.stringify(x))).join(', ')}]`;
    } else for (const [k, x] of Object.entries(v)) if (!(path === '' && HEADER.includes(k))) go(x, path ? `${path}.${k}` : k);
  };
  go(frame, '');
  return out;
}

/** Back to flow text (the record's one-line form of an action, a view item). */
export function flowText(v) {
  if (typeof v === 'string') return v;
  if (Array.isArray(v)) return `[${v.map(flowText).join(', ')}]`;
  return `{${Object.entries(v)
    .map(([k, x]) => `${k}: ${flowText(x)}`)
    .join(', ')}}`;
}

/** A document of the watch stream: its kind (`frame`, `brief`, or a side document's `# doc:` name), its comments'
 * values, its body. */
export function classify(doc) {
  const meta = {};
  for (const l of doc.split('\n')) {
    const m = /^# ([a-z_]+): (.*)$/.exec(l);
    if (m) meta[m[1]] = m[2];
    else if (l.trim() && !l.startsWith('#')) break;
  }
  const body = parse(doc);
  const kind = meta.doc || (body.kind === 'brief' ? 'brief' : 'frame');
  return { kind, meta, body };
}
