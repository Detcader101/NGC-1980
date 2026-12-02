// The table of flights (goal 6): the runs' summaries (`<record>.bot.json`) grouped by entrant, each set beside
// arena1's responsiveness curve (findings/native-arena.md: the scripted pilot through the YAML, five seeds a cell).

import fs from 'node:fs';
import path from 'node:path';

const RATES = [360, 120, 60, 30, 10, 5, 4, 3, 2, 1];
const DELAYS = [0, 100, 200, 400, 800, 1500];
// [delivered of 5, mean score] per rate (rows) and delay (columns), as measured by arena1 (e0 --grid)
const CURVE = {
  360: [[5, 884], [5, 908], [5, 803], [5, 736], [0, -1180], [0, -1814]],
  120: [[5, 887], [5, 899], [5, 804], [5, 667], [1, -868], [0, -1893]],
  60: [[5, 903], [5, 902], [5, 805], [5, 760], [0, -837], [0, -1785]],
  30: [[5, 906], [5, 904], [5, 804], [4, 409], [0, -848], [0, -1199]],
  10: [[5, 905], [5, 899], [5, 751], [5, 669], [0, -1026], [0, -1094]],
  5: [[5, 904], [5, 878], [4, 441], [5, 648], [0, -1328], [0, -1295]],
  4: [[3, 240], [5, 778], [5, 749], [5, 628], [0, -970], [0, -1240]],
  3: [[4, 579], [5, 777], [3, 119], [3, 75], [0, -963], [0, -1489]],
  2: [[4, 561], [3, 149], [3, 189], [3, -173], [0, -1368], [0, -1258]],
  1: [[3, -126], [2, -442], [1, -710], [2, -526], [0, -1464], [0, -1551]],
};

// The mock (the scripted pilot's law behind the model's interface) at a fixed delay, real clock, seeds 0..4: [delay ms,
// delivered, flown, mean score] (findings native-arena-bot.md, "Results (with the mock)")
const MOCK = {
  inner: [[300, 5, 5, 844], [800, 5, 5, 871], [1500, 5, 5, 908], [3000, 0, 2, -750]],
  bare: [[300, 5, 5, 682], [800, 0, 5, -1040], [1500, 0, 2, -1425]],
};

/** The mock's row nearest a delay. */
export function mockCell(inner, delayMs) {
  const rows = MOCK[inner ? 'inner' : 'bare'];
  let b = rows[0];
  for (const r of rows) if (Math.abs(r[0] - delayMs) < Math.abs(b[0] - delayMs)) b = r;
  return { delay: b[0], delivered: b[1], flown: b[2], score: b[3] };
}

/** The curve's cell nearest a rate (the next rate at or below it) and a delay (the nearest measured). */
export function curveCell(rate, delayMs) {
  const r = RATES.find((x) => x <= rate) ?? 1;
  let j = 0;
  for (let k = 1; k < DELAYS.length; k++) if (Math.abs(DELAYS[k] - delayMs) < Math.abs(DELAYS[j] - delayMs)) j = k;
  const [d, s] = CURVE[r][j];
  return { rate: r, delay: DELAYS[j], delivered: d, score: s };
}

const mean = (v) => (v.length ? v.reduce((a, b) => a + b, 0) / v.length : null);
const med = (v) => { if (!v.length) return null; const s = [...v].sort((a, b) => a - b); return s[Math.round((s.length - 1) / 2)]; };
const f = (x, d = 0) => (x == null || Number.isNaN(x) ? '-' : x.toFixed(d));

/** Limit breaks from the result record's parts: each excursion is -100, each hard landing -300. */
function breaks(parts) {
  if (!parts) return null;
  let n = 0;
  for (const k of ['overtorque', 'rotor-high', 'rotor-low', 'egt']) n += Math.round(-(parts[k] ?? 0) / 100);
  n += Math.round(-(parts['hard-landing'] ?? 0) / 300);
  return n;
}

export function table(dir) {
  const runs = [];
  for (const name of fs.readdirSync(dir)) {
    if (!name.endsWith('.bot.json')) continue;
    runs.push(JSON.parse(fs.readFileSync(path.join(dir, name), 'utf8')).summary);
  }
  const by = new Map();
  for (const r of runs) { if (!by.has(r.entrant)) by.set(r.entrant, []); by.get(r.entrant).push(r); }
  let out = '| entrant | seeds | delivered | score (mean) | time s (mean of delivered) | limit breaks (sum) | decisions /s | answers valid | frame -> effect ms (median / p95) | first token ms (median / p95) | call to `...` ms (median) | tokens in / out a call (median) | cache share of input | $ / flight | curve cell (rate, delay): delivered, score | mock at that delay: delivered, score | outcomes |\n|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n';
  for (const [e, rs] of [...by.entries()].sort()) {
    rs.sort((a, b) => a.seed - b.seed);
    const ok = rs.filter((r) => (r.parts?.delivered ?? 0) > 0); // the score's own part: a landing outside the limits is not a delivery
    const rate = mean(rs.map((r) => r.decisions_per_s ?? 0));
    const dm = med(rs.map((r) => r.frame_to_effect_session_ms?.median).filter((x) => x != null));
    const dp = med(rs.map((r) => r.frame_to_effect_session_ms?.p95).filter((x) => x != null));
    const cm = med(rs.map((r) => r.close_ms?.median).filter((x) => x != null));
    const c = curveCell(rate ?? 1, dm ?? 0);
    const mk = mockCell(rs[0].inner_loop !== 'bare', dm ?? 0);
    const sum = (k) => rs.reduce((a, r) => a + (r[k] ?? 0), 0);
    const valid = sum('calls') ? `${f(100 * sum('applied') / Math.max(1, sum('applied') + sum('invalid')))} %` : '-';
    const tm = med(rs.map((r) => r.ttft_ms?.median).filter((x) => x != null));
    const tp = med(rs.map((r) => r.ttft_ms?.p95).filter((x) => x != null));
    const ti = med(rs.map((r) => r.tokens_in?.median).filter((x) => x != null));
    const to = med(rs.map((r) => r.tokens_out?.median).filter((x) => x != null));
    const u = { i: 0, w: 0, r: 0 };
    for (const r of rs) { u.i += r.usage?.input_tokens ?? 0; u.w += r.usage?.cache_creation_input_tokens ?? 0; u.r += r.usage?.cache_read_input_tokens ?? 0; }
    const share = u.i + u.w + u.r ? `${f(100 * u.r / (u.i + u.w + u.r))} %` : '-';
    out += `| ${e} | ${rs.map((r) => r.seed).join(',')} | ${ok.length}/${rs.length} | ${f(mean(rs.map((r) => r.score ?? 0)))} | ${f(mean(ok.map((r) => r.match_s)))} | ${rs.map((r) => breaks(r.parts) ?? 0).reduce((a, b) => a + b, 0)} | ${f(rate, 2)} | ${valid} | ${f(dm)} / ${f(dp)} | ${f(tm)} / ${f(tp)} | ${f(cm)} | ${f(ti)} / ${f(to)} | ${share} | ${f(mean(rs.map((r) => r.usd ?? 0)), 4)} | (${c.rate}/s, ${c.delay} ms): ${c.delivered}/5, ${c.score} | (${mk.delay} ms): ${mk.delivered}/${mk.flown}, ${mk.score} | ${rs.map((r) => r.outcome).join(', ')} |\n`;
  }
  return out;
}
