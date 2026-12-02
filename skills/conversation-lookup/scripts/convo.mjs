#!/usr/bin/env node
// Look things up in earlier Claude Code conversations of a project (the JSONL transcripts under
// ~/.claude/projects/<project>/). No dependencies. Streams the files, so a 200 MB transcript is fine.
//
//   convo.mjs sessions                      every conversation: when, how long, how it began
//   convo.mjs said <regex>                  what the PERSON typed that matches (his own words, nothing else)
//   convo.mjs search <regex>                matches in what the person or Claude wrote
//   convo.mjs prompts                       every message the person typed, in order
//   convo.mjs show <session> --at <time>    read a stretch of one conversation
//
// Options (all commands): --project <dir>  the project's folder (default: the one this shell is in)
//                         --all            every project on this machine
//                         --since <date> --until <date>   2026-11-14 or a full ISO time (UTC)
//                         --session <id>   one conversation (the first characters of its id are enough)
//   search / said:        --role user|assistant|any   (search: any; said: the person only)
//                         --tools          also look inside tool calls and their results (slow, noisy)
//                         --agents         also look inside sub-agents' transcripts
//                         --summaries      also look inside the summaries written when a conversation was compacted
//                         --context <n>    show n messages before and after each match
//                         --max <n>        stop after n matches (default 40)   --width <n>  snippet width (default 320)
//                         --full           print whole messages instead of snippets
//                         -i               ignore case (on by default; -I for exact case)
//   show:                 --at <time> | --line <n>, --count <n> messages (default 12), --tools
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';
import { execFileSync } from 'node:child_process';

const argv = process.argv.slice(2);
const cmd = argv.shift();
const opt = { role: null, max: 40, width: 320, context: 0, count: 12, icase: true };
const pos = [];
for (let i = 0; i < argv.length; i++) {
  const a = argv[i];
  const val = () => argv[++i];
  if (a === '--project') opt.project = val();
  else if (a === '--all') opt.all = true;
  else if (a === '--since') opt.since = val();
  else if (a === '--until') opt.until = val();
  else if (a === '--session') opt.session = val();
  else if (a === '--role') opt.role = val();
  else if (a === '--tools') opt.tools = true;
  else if (a === '--agents') opt.agents = true;
  else if (a === '--summaries') opt.summaries = true;
  else if (a === '--context') opt.context = +val();
  else if (a === '--max') opt.max = +val();
  else if (a === '--width') opt.width = +val();
  else if (a === '--count') opt.count = +val();
  else if (a === '--at') opt.at = val();
  else if (a === '--line') opt.line = +val();
  else if (a === '--full') opt.full = true;
  else if (a === '-i') opt.icase = true;
  else if (a === '-I') opt.icase = false;
  else pos.push(a);
}
if (!cmd || cmd === '--help' || cmd === '-h') {
  console.log(fs.readFileSync(new URL(import.meta.url), 'utf8').split('\n').slice(1, 25).map((l) => l.replace(/^\/\/ ?/, '')).join('\n'));
  process.exit(0);
}

const ROOT = path.join(os.homedir(), '.claude', 'projects');
const slug = (p) => p.replace(/[^A-Za-z0-9-]/g, '-');

/** The transcript folders to read: the project this shell is in (a git worktree counts as its main checkout). */
function projectDirs() {
  if (opt.all) return fs.readdirSync(ROOT).map((d) => path.join(ROOT, d)).filter((d) => fs.statSync(d).isDirectory());
  let p = opt.project ? path.resolve(opt.project) : process.cwd();
  if (fs.existsSync(p) && fs.readdirSync(p).some((f) => f.endsWith('.jsonl')) && p.startsWith(ROOT)) return [p];
  const tries = [p];
  try {
    // a worktree's conversations are filed under the main checkout's folder
    const common = execFileSync('git', ['-C', p, 'rev-parse', '--path-format=absolute', '--git-common-dir'], { stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim();
    if (common) tries.unshift(path.dirname(common));
  } catch { /* not a git folder */ }
  const cut = p.indexOf('/.claude/worktrees/');
  if (cut > 0) tries.unshift(p.slice(0, cut));
  for (let q = p; q !== path.dirname(q); q = path.dirname(q)) tries.push(q);
  for (const t of tries) {
    const d = path.join(ROOT, slug(t));
    if (fs.existsSync(d)) return [d];
  }
  console.error(`no conversations found for ${p} under ${ROOT} (try --project <dir> or --all)`);
  process.exit(2);
}

function files(dir) {
  let fsx = fs.readdirSync(dir).filter((f) => f.endsWith('.jsonl')).map((f) => ({ file: path.join(dir, f), id: f.slice(0, -6), agent: null }));
  if (opt.agents) {
    for (const f of [...fsx]) {
      const sub = path.join(dir, f.id, 'subagents');
      if (!fs.existsSync(sub)) continue;
      for (const a of fs.readdirSync(sub).filter((x) => x.endsWith('.jsonl'))) fsx.push({ file: path.join(sub, a), id: f.id, agent: a.slice(0, -6) });
    }
  }
  if (opt.session) fsx = fsx.filter((f) => f.id.startsWith(opt.session));
  return fsx.map((f) => ({ ...f, mtime: fs.statSync(f.file).mtimeMs, size: fs.statSync(f.file).size })).sort((a, b) => a.mtime - b.mtime);
}

const tsOf = (s) => (s ? Date.parse(/^\d{4}-\d{2}-\d{2}$/.test(s) ? s + 'T00:00:00Z' : s) : null);
const since = tsOf(opt.since);
const until = opt.until ? tsOf(opt.until) + (/^\d{4}-\d{2}-\d{2}$/.test(opt.until) ? 86400000 : 0) : null;

/** What kind of "user" entry this is: only `human` is something the person typed. */
function userKind(text, o) {
  if (o.isCompactSummary || /^This session is being continued from a previous conversation/.test(text)) return 'summary';
  if (o.isMeta) return 'meta';
  const t = text.trimStart();
  if (/^<(system-reminder|task-notification|local-command|command-name|command-message)/.test(t)) return 'system';
  if (/^\[SYSTEM NOTIFICATION|^Another Claude session sent a message|^\[Request interrupted|^<agent-message/.test(t)) return 'system';
  if (/^Base directory for this skill:/.test(t)) return 'system';
  return 'human';
}

/** One readable message from a transcript line, or null. */
function message(o, wantTools) {
  // a message typed while Claude was working is filed as a queue entry, not as a user entry
  if (o.type === 'queue-operation') {
    if (o.operation !== 'enqueue' || typeof o.content !== 'string' || !o.content.trim()) return null;
    // (sub-agents' reports and the harness's notices are queued the same way: they are not his words)
    if (/\[Subagent hand-back\]|<agent-message|<task-notification|<system-reminder|\[SYSTEM NOTIFICATION|Another Claude session sent/.test(o.content.slice(0, 800))) return null;
    return { kind: 'human', text: o.content.trim(), ts: o.timestamp ? Date.parse(o.timestamp) : null, side: false, queued: true };
  }
  if (o.type !== 'user' && o.type !== 'assistant') return null;
  const c = o.message && o.message.content;
  if (c == null) return null;
  const parts = [];
  let tooly = false;
  if (typeof c === 'string') parts.push(c);
  else {
    for (const b of c) {
      if (b.type === 'text') parts.push(b.text);
      else if (b.type === 'tool_use') { tooly = true; if (wantTools) parts.push(`[tool ${b.name}] ${JSON.stringify(b.input).slice(0, 4000)}`); }
      else if (b.type === 'tool_result') {
        tooly = true;
        if (wantTools) {
          const r = typeof b.content === 'string' ? b.content : (b.content || []).filter((x) => x.type === 'text').map((x) => x.text).join('\n');
          parts.push(`[tool result] ${r.slice(0, 6000)}`);
        }
      }
    }
  }
  let text = parts.join('\n').trim();
  if (!text) return null;
  let kind = o.type === 'assistant' ? 'claude' : userKind(text, o);
  // newer transcripts say outright who wrote an entry
  if (o.type === 'user' && o.origin && o.origin.kind && o.origin.kind !== 'human' && kind === 'human') kind = 'system';
  if (kind === 'human') {
    // what the harness appended to a typed message is not his words
    text = text.replace(/<system-reminder[\s\S]*?<\/system-reminder>/g, '').replace(/\n*The user hasn't heard from you in a while[^\n]*$/g, '').trim();
    if (!text) return null;
  }
  if (o.type === 'user' && tooly && kind === 'human' && typeof c !== 'string' && !c.some((b) => b.type === 'text')) kind = 'tool';
  return { kind, text, ts: o.timestamp ? Date.parse(o.timestamp) : null, side: !!o.isSidechain, branch: o.gitBranch, uuid: o.uuid };
}

async function* read(f, wantTools) {
  const rl = readline.createInterface({ input: fs.createReadStream(f.file, { encoding: 'utf8', highWaterMark: 1 << 20 }), crlfDelay: Infinity });
  let n = 0;
  const seen = new Map();
  for await (const line of rl) {
    n++;
    if (line.length < 20) continue;
    // cheap gate before parsing: only conversation entries, and skip giant tool payloads unless asked
    if (!line.includes('"type":"user"') && !line.includes('"type":"assistant"') && !line.includes('"type":"queue-operation"')) continue;
    if (!wantTools && line.length > 4_000_000) continue;
    let o;
    try { o = JSON.parse(line); } catch { continue; }
    const m = message(o, wantTools);
    if (!m) continue;
    if (m.kind === 'human') {
      // the same typed text can be filed twice (queued, then delivered): keep the first
      const k = m.text.slice(0, 400), prev = seen.get(k);
      if (prev != null && m.ts != null && Math.abs(m.ts - prev) < 3600_000) continue;
      seen.set(k, m.ts ?? 0);
    }
    if (since && m.ts && m.ts < since) continue;
    if (until && m.ts && m.ts > until) continue;
    yield { ...m, line: n };
  }
}

const when = (ts) => (ts ? new Date(ts).toISOString().replace('T', ' ').slice(0, 16) : '????-??-?? ??:??');
const who = { human: 'HE SAID', claude: 'claude', summary: 'summary', system: 'system', meta: 'meta', tool: 'tool' };
const one = (s) => s.replace(/\s+/g, ' ');
function snippet(text, re) {
  if (opt.full) return text;
  const m = re ? re.exec(text) : null;
  if (!m) return one(text).slice(0, opt.width);
  const a = Math.max(0, m.index - opt.width / 2), b = Math.min(text.length, m.index + m[0].length + opt.width / 2);
  return (a > 0 ? '…' : '') + one(text.slice(a, b)) + (b < text.length ? '…' : '');
}
const head = (f, m) => `${when(m.ts)} [${f.id.slice(0, 8)}${f.agent ? '/' + f.agent.slice(6, 12) : ''}:${m.line}] ${who[m.kind]}:`;

const dirs = projectDirs();
const all = dirs.flatMap(files);

if (cmd === 'sessions') {
  for (const f of all) {
    let first = null, last = null, human = 0, begin = '';
    for await (const m of read(f, false)) {
      if (m.ts) { first ??= m.ts; last = m.ts; }
      if (m.kind === 'human') { human++; if (!begin) begin = one(m.text).slice(0, 110); }
    }
    console.log(`${f.id.slice(0, 8)}  ${when(first)} to ${when(last)}  ${(f.size / 1e6).toFixed(1).padStart(6)} MB  ${String(human).padStart(4)} typed  ${begin}`);
  }
} else if (cmd === 'prompts') {
  for (const f of all) for await (const m of read(f, false)) if (m.kind === 'human') console.log(`${head(f, m)} ${opt.full ? m.text : one(m.text).slice(0, opt.width)}`);
} else if (cmd === 'search' || cmd === 'said') {
  if (!pos[0]) { console.error('give a pattern (a regular expression; plain words work)'); process.exit(2); }
  const re = new RegExp(pos[0], opt.icase ? 'i' : '');
  const role = cmd === 'said' ? 'user' : opt.role || 'any';
  const want = (m) => {
    if (m.kind === 'summary') return !!opt.summaries;
    if (m.kind === 'system' || m.kind === 'meta') return false;
    if (m.kind === 'tool') return !!opt.tools;
    if (role === 'user') return m.kind === 'human';
    if (role === 'assistant') return m.kind === 'claude';
    return true;
  };
  let found = 0;
  outer: for (const f of [...all].reverse()) { // newest conversation first
    const ring = [];
    let after = 0;
    const hits = [];
    for await (const m of read(f, opt.tools)) {
      const shown = m.kind === 'human' || m.kind === 'claude';
      if (want(m) && re.test(m.text)) {
        const block = [];
        if (opt.context) for (const r of ring) block.push(`    ${head(f, r)} ${one(r.text).slice(0, 200)}`);
        block.push(`${head(f, m)} ${snippet(m.text, re)}`);
        hits.push(block);
        after = opt.context;
        ring.length = 0;
        found++;
        if (found >= opt.max && !opt.context) break;
        continue;
      }
      if (shown && after > 0 && hits.length) { hits[hits.length - 1].push(`    ${head(f, m)} ${one(m.text).slice(0, 200)}`); after--; if (after === 0 && found >= opt.max) break; }
      if (shown && opt.context) { ring.push(m); if (ring.length > opt.context) ring.shift(); }
    }
    for (const h of hits) console.log(h.join('\n') + (opt.context ? '\n' : ''));
    if (found >= opt.max) { console.log(`(stopped at ${opt.max} matches: narrow the pattern, or --max)`); break outer; }
  }
  if (!found) console.log('no match' + (cmd === 'said' ? ' in what he typed (try `search` for Claude\'s words too, or --summaries for compacted stretches)' : ''));
} else if (cmd === 'show') {
  const f = all.find((x) => x.id.startsWith(pos[0] || opt.session || '\0') && !x.agent);
  if (!f) { console.error('give a session id (see `sessions`)'); process.exit(2); }
  const at = tsOf(opt.at);
  const buf = [];
  let left = -1;
  for await (const m of read(f, opt.tools)) {
    if (!(m.kind === 'human' || m.kind === 'claude' || (opt.tools && m.kind === 'tool') || (opt.summaries && m.kind === 'summary'))) continue;
    if (left < 0) {
      buf.push(m);
      if (buf.length > Math.floor(opt.count / 3)) buf.shift();
      if ((at && m.ts && m.ts >= at) || (opt.line && m.line >= opt.line) || (!at && !opt.line)) { for (const b of buf) console.log(`${head(f, b)}\n${opt.full ? b.text : b.text.slice(0, 1500)}\n`); left = opt.count - buf.length; }
    } else if (left-- > 0) console.log(`${head(f, m)}\n${opt.full ? m.text : m.text.slice(0, 1500)}\n`);
    else break;
  }
} else {
  console.error(`unknown command ${cmd}: sessions | said | search | prompts | show (--help)`);
  process.exit(2);
}
