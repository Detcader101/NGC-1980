// One match: the session's server, the socket, the inner loop (or the bare controls), the model's calls, the ledger.
//
// The loop. The harness subscribes at `innerHz` (60) and names every frame it reads in an action, so it always holds
// a fresh frame (the server keeps at most two in flight beyond the newest named). With the inner loop each of those
// actions carries the inner loop's controls; on the bare controls it is a read receipt (`seq: N`) only.
// A decision: the harness asks for a full frame (`resync: true`), hands its text (as the server wrote it, less the
// transport stamp) to the model, reads the answer as it streams and applies it when its document closes: with the inner
// loop the held targets change at once (and an action goes out at once); on the bare controls the answer goes out at
// once as an action naming the frame it answered. Calls: one at a time (the next asked as soon as one ends), or
// overlapping (a new call every `overlapMs`; an answer applied only if its frame is newer than the last applied).
// A failed or rate-refused call is dropped (no retry); a rate refusal slows the starts for a minute (one at a time, at
// least a second apart).

import fs from 'node:fs';
import path from 'node:path';
import { Wire, startServer } from './wire.mjs';
import { parse, fold, feedText, stampOf, flowText, docText, tokensLowerBound } from './feedtext.mjs';
import { InnerLoop, INNER_VERSION } from './inner.mjs';
import { readDecision, closed, hasPreamble } from './action.mjs';
import { fixedPrefix, briefBlock, systemBlocks, userMessage, SCHEMA_V } from './prompt.mjs';
import { worstCase } from './ledger.mjs';

export const HARNESS_VERSION = 'arena-bot/2'; // 2: the answer may open with a comment line; a prose preamble is dropped (the first billed flight)

const nowUs = () => Math.round((performance.timeOrigin + performance.now()) * 1000);
const quant = (v, q) => { if (!v.length) return null; const s = [...v].sort((a, b) => a - b); return s[Math.round((s.length - 1) * q)]; };
export const stats = (v) => ({ n: v.length, median: quant(v, 0.5), p95: quant(v, 0.95), max: v.length ? Math.max(...v) : null });

/**
 * @param {object} o
 * @param {object} o.model  MockModel or ClaudeModel
 * @param {boolean} o.inner  the inner loop (else the bare controls)
 * @param {number} o.lastN  the model's last decisions sent along (0: none)
 * @param {number} o.overlapMs  0: one call at a time; else a new call every overlapMs
 * @param {number} o.innerHz  the frames a second the harness reads
 * @param {number} o.seed
 * @param {'real'|'stepped'} [o.clock]  real (every flight); stepped only for the package's own tests
 * @param {string} o.serveBin  the `serve` example's binary (or o.port for a server already listening)
 * @param {string} o.outDir  where the record and the run's own summary go
 * @param {string} [o.record]  with o.port: the record path the runner gave its server (to read the delays and the result)
 * @param {string} o.entrant
 * @param {import('./ledger.mjs').Ledger|null} o.ledger  null for the mock
 * @param {(s: string) => void} o.log
 */
export async function runMatch(o) {
  const log = o.log ?? ((s) => process.stdout.write(`${s}\n`));
  fs.mkdirSync(o.outDir, { recursive: true });
  const runId = `${o.entrant}-s${o.seed}-${new Date().toISOString().replace(/[:.]/g, '').slice(0, 15)}`;
  // the record: where this harness tells its own server to write it, or (joining a runner's server) where the runner did
  const recordPath = o.record ? path.resolve(o.record) : o.port ? null : path.join(o.outDir, `${runId}.record`);
  let server = null;
  let port = o.port;
  if (!port) {
    server = await startServer(o.serveBin, ['--clock', o.clock ?? 'real', '--seed', String(o.seed), '--record', recordPath, '--entrant', o.entrant]);
    port = server.port;
  }

  const inner = o.inner ? new InnerLoop() : null;
  const st = {
    brief: null, briefText: null, prefix: fixedPrefix({ inner: o.inner }), system: null, promptEst: 0,
    state: null, fullWaiters: [], ended: null, stopReason: null,
    inFlight: 0, lastAppliedSeq: -1, slowUntil: 0, lastStart: 0, decisions: [], calls: [], resyncs: 0, frames: 0,
    refusedActions: 0, lastDecisions: [],
  };
  let finish;
  const finished = new Promise((r) => { finish = r; });
  const wire = new Wire((doc) => onDoc(doc), () => { st.stopReason ??= 'socket closed'; finish(); });
  await wire.connect(port);
  const t0Us = nowUs();

  function send(m) { wire.send(docText(m)); }

  function onDoc(doc) {
    if (st.brief == null) {
      st.briefText = feedText(doc);
      st.brief = parse(st.briefText);
      if (st.brief.v !== SCHEMA_V) { st.stopReason = `the feed's schema is v${st.brief.v}; this prompt is written for v${SCHEMA_V}`; wire.close(); return; }
      st.system = systemBlocks(st.prefix, briefBlock(st.briefText));
      st.promptEst = tokensLowerBound(st.prefix + briefBlock(st.briefText));
      wire.send(`rate_hz: ${o.innerHz}\n`);
      return;
    }
    let fr;
    try { fr = parse(doc); } catch { st.resyncs++; send({ resync: true }); return; }
    const next = fold(st.state, fr);
    if (!next) { st.resyncs++; send({ resync: true }); return; }
    st.state = next;
    st.frames++;
    if (fr.ack && fr.ack.ok === false) st.refusedActions++;
    const stamp = stampOf(doc);
    if (fr.kind === 'full' && st.fullWaiters.length) {
      const waiters = st.fullWaiters.splice(0);
      const text = feedText(doc);
      for (const w of waiters) w({ text, seq: fr.seq, t: fr.t, stamp, state: next });
    }
    if (next.task?.state && next.task.state !== 'running') {
      st.ended = { state: next.task.state, score: next.task.score, t: next.t };
      wire.close();
      finish();
      return;
    }
    // the action for this frame
    const m = { seq: fr.seq };
    if (inner) Object.assign(m, inner.step(next));
    send(m);
    schedule();
  }

  /** A full frame for a decision: asked at once in an action of its own (no `seq`: it names no frame). */
  function fullFrame() {
    return new Promise((res) => { st.fullWaiters.push(res); send({ resync: true }); });
  }

  function schedule() {
    if (st.ended || st.stopReason || !st.state) return;
    const now = performance.now();
    const slow = now < st.slowUntil;
    if (o.overlapMs > 0 && !slow) {
      if (now - st.lastStart >= o.overlapMs && st.inFlight < 8) startCall();
    } else if (st.inFlight === 0 && (!slow || now - st.lastStart >= 1000)) startCall();
  }

  async function startCall() {
    if (o.ledger) {
      const worst = worstCase(o.model.id, Math.ceil(st.promptEst * 1.5) + 1200, o.model.maxTokens);
      const ok = o.ledger.mayCall(worst);
      if (!ok.ok) { st.stopReason = `stopped: ${ok.why}`; log(st.stopReason); wire.close(); finish(); return; }
    }
    st.inFlight++;
    st.lastStart = performance.now();
    const i = st.calls.length;
    const rec = { i };
    st.calls.push(rec);
    const fr = await fullFrame();
    if (st.ended || st.stopReason) { st.inFlight--; rec.skipped = true; return; }
    rec.frameSeq = fr.seq;
    rec.frameT = fr.t;
    rec.frameStampUs = fr.stamp;
    rec.startUs = nowUs();
    const last = o.lastN > 0 ? st.lastDecisions.slice(-o.lastN) : null;
    const user = userMessage(fr.text, last);
    let appliedText = null;
    const onText = (text) => {
      if (appliedText != null || !closed(text)) return false;
      appliedText = text;
      apply(rec, text, fr);
      return true;
    };
    const r = await o.model.call({ system: st.system, user, onText, frameText: fr.text });
    st.inFlight--;
    if (appliedText == null && r.text && r.stop !== 'error' && r.stop !== 'refusal' && r.stop !== 'max_tokens') {
      // the document ended with the message (no `...` line): it is closed now
      apply(rec, r.text, fr);
    }
    Object.assign(rec, {
      endUs: nowUs(), ttftMs: r.ttftMs, firstEventMs: r.firstEventMs, closeMs: r.closeMs ?? rec.closeMs ?? null, endMs: r.endMs,
      stop: r.stop, stopDetails: r.stopDetails ?? undefined, error: r.error, usage: r.usage, thinkingOut: r.thinkingOut, text: r.text,
    });
    if (r.billed && o.ledger) {
      rec.usd = o.ledger.write({
        ts: new Date().toISOString(), run: runId, model: o.model.id, config: o.model.config, inner: !!inner, lastN: o.lastN,
        overlapMs: o.overlapMs, seed: o.seed, call: i, usage: r.usage, stop: r.stop, error: r.error?.kind,
      });
    }
    if (r.stop === 'refusal') log(`call ${i}: refused (${JSON.stringify(r.stopDetails)}); the inner loop keeps the last decision`);
    if (r.error) {
      log(`call ${i}: ${r.error.kind} ${r.error.name}: ${r.error.message}`);
      if (r.error.kind === 'rate') st.slowUntil = performance.now() + 60000;
      if (r.error.kind === 'fatal') { st.stopReason = `stopped: ${r.error.name} ${r.error.message}`; wire.close(); finish(); return; }
    }
    schedule();
  }

  function apply(rec, text, fr) {
    rec.closeUs = nowUs();
    rec.closeMs = (rec.closeUs - rec.startUs) / 1000;
    if (fr.seq <= st.lastAppliedSeq) { rec.stale = true; return; }
    if (hasPreamble(text)) rec.preamble = true;
    let d;
    try { d = readDecision(text, !!inner); } catch (e) { rec.invalid = String(e.message); return; }
    st.lastAppliedSeq = fr.seq;
    rec.applied = true;
    rec.decision = d;
    // the model's own comment line goes along with its decision (its short-term memory: what it saw and meant)
    const note = /^#\s?(.*)$/m.exec(text)?.[1]?.trim().slice(0, 200) || null;
    st.lastDecisions.push({ t: fr.t, text: flowText(d), note });
    if (st.lastDecisions.length > 16) st.lastDecisions.shift();
    if (st.ended || !st.state) return;
    if (inner) {
      inner.decide(d, fr.state);
      const m = { seq: st.state.seq, ...inner.step(st.state) };
      rec.carrierSeq = st.state.seq;
      send(m);
    } else {
      const m = { seq: fr.seq };
      if (d.set) m.set = d.set;
      if (d.press) m.press = d.press;
      if (d.head) m.head = d.head;
      rec.carrierSeq = fr.seq;
      send(m);
    }
  }

  await finished;
  wire.close();
  // let calls in flight end (their usage is billed and goes to the ledger)
  for (let k = 0; k < 100 && st.inFlight > 0; k++) await new Promise((r) => setTimeout(r, 100));
  const srv = server ? await server.done : null;
  if (!server && recordPath) {
    // the runner's server writes the record and its result when the match ends: wait for them (at most 15 s)
    for (let k = 0; k < 150 && !fs.existsSync(`${recordPath}.result.json`); k++) await new Promise((r) => setTimeout(r, 100));
  }
  const wallS = (nowUs() - t0Us) / 1e6;
  return summarize({ o, st, srv, recordPath, runId, wallS, log });
}

/** The decision delays as the session recorded them: the tick each carrying action took effect minus the frame answered. */
export function recordDelays(recordText, calls) {
  const bySeq = new Map();
  for (const line of recordText.split('\n').slice(1)) {
    const tab = line.indexOf('\t');
    if (tab < 0) continue;
    const m = /seq: (\d+)/.exec(line);
    if (m) bySeq.set(Number(m[1]), Number(line.slice(0, tab))); // the last action naming a seq wins
  }
  const out = [];
  for (const c of calls) {
    if (!c.applied || c.carrierSeq == null) continue;
    const tick = bySeq.get(c.carrierSeq);
    if (tick != null) { c.sessionDelayMs = (tick - c.frameSeq) / 360 * 1000; out.push(c.sessionDelayMs); }
  }
  return out;
}

function summarize({ o, st, srv, recordPath, runId, wallS, log }) {
  const calls = st.calls.filter((c) => !c.skipped && c.frameSeq != null);
  const applied = calls.filter((c) => c.applied);
  let sessionDelays = [];
  let result = null, serverLines = null;
  if (recordPath && fs.existsSync(recordPath)) {
    sessionDelays = recordDelays(fs.readFileSync(recordPath, 'utf8'), calls);
    const rp = `${recordPath}.result.json`;
    if (fs.existsSync(rp)) result = JSON.parse(fs.readFileSync(rp, 'utf8'));
  }
  if (srv) serverLines = srv.out.split('\n').filter((l) => /^(clock|snapshot|frames|record|digest)/.test(l));
  const usage = { input_tokens: 0, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 0 };
  let usd = 0;
  for (const c of calls) {
    for (const k of Object.keys(usage)) usage[k] += c.usage?.[k] ?? 0;
    usd += c.usd ?? 0;
  }
  const matchT = st.ended?.t ?? st.state?.t ?? null;
  const s = {
    harness: HARNESS_VERSION, inner_loop: o.inner ? INNER_VERSION : 'bare', model: o.model.id, config: o.model.config ?? null,
    last_n: o.lastN, overlap_ms: o.overlapMs, inner_hz: o.innerHz, seed: result?.seed ?? o.seed, entrant: o.entrant, run: runId,
    outcome: result?.outcome?.reason ?? result?.status ?? st.ended?.state ?? st.stopReason,
    status: result?.status ?? null,
    score: result?.entrants?.[0]?.score ?? st.ended?.score ?? null,
    parts: result?.entrants?.[0]?.parts ?? null,
    match_s: result?.length_s ?? matchT, wall_s: wallS,
    stop: st.stopReason, frames: st.frames, resyncs: st.resyncs, refused_actions: st.refusedActions,
    calls: calls.length, applied: applied.length, stale: calls.filter((c) => c.stale).length,
    invalid: calls.filter((c) => c.invalid).length, preamble: calls.filter((c) => c.preamble).length, refusals: calls.filter((c) => c.stop === 'refusal').length,
    errors: calls.filter((c) => c.error).map((c) => c.error.kind),
    decisions_per_s: matchT ? applied.length / matchT : null,
    ttft_ms: stats(calls.map((c) => c.ttftMs).filter((x) => x != null)),
    close_ms: stats(calls.map((c) => c.closeMs).filter((x) => x != null)),
    end_ms: stats(calls.map((c) => c.endMs).filter((x) => x != null)),
    frame_to_applied_wall_ms: stats(applied.filter((c) => c.frameStampUs).map((c) => (c.closeUs - c.frameStampUs) / 1000)),
    frame_to_effect_session_ms: stats(sessionDelays),
    tokens_in: stats(calls.map((c) => (c.usage?.input_tokens ?? 0) + (c.usage?.cache_read_input_tokens ?? 0) + (c.usage?.cache_creation_input_tokens ?? 0))),
    tokens_out: stats(calls.map((c) => c.usage?.output_tokens ?? 0)),
    usage, usd,
    prompt_tokens_lower_bound: st.promptEst,
    record: recordPath, digest: result?.digest ?? null, server: serverLines,
  };
  fs.writeFileSync(recordPath ? `${recordPath}.bot.json` : path.join(o.outDir, `${runId}.bot.json`), `${JSON.stringify({ summary: s, calls }, null, 1)}\n`);
  log(`${runId}: ${s.outcome}, score ${s.score}, ${s.match_s?.toFixed?.(1)} s; ${s.applied}/${s.calls} decisions applied (${s.decisions_per_s?.toFixed(2)} a second); frame -> effect median ${s.frame_to_effect_session_ms.median?.toFixed(0)} ms p95 ${s.frame_to_effect_session_ms.p95?.toFixed(0)} ms; $${usd.toFixed(5)}`);
  return s;
}
