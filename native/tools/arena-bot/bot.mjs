#!/usr/bin/env node
// arena-bot: a language model in the loop on the arena's YAML feed (the verified track's harness, version 1).
//
//   node bot.mjs [--model claude-haiku-5-5 | mock] [--config A|B] [--bare] [--last N] [--overlap-ms MS]
//                [--seed N | --seeds 0,1,2,3,4] [--delay-ms MS (mock)] [--inner-hz 60]
//                [--serve PATH | --port P [--record R]] [--out DIR] [--campaign NAME] [--entrant NAME]
//   (--port joins a server a tournament runner started; --record names the record it told that server to write)
//   node bot.mjs --declare [same settings]     the entrant's declaration (JSON), nothing run
//   node bot.mjs --prompt [--bare]             the fixed prompt and its size (no call)
//   node bot.mjs --count-tokens [--bare]       the prompt's size by the provider's token counting (free; needs the key)
//
// The key is read from ~/.config/ngc-arena/env into this process only; the ledger is
// ~/.local/share/ngc-arena/ledger/<campaign>.jsonl; runs (record, result, the bot's own summary) go to --out
// (default ~/.local/share/ngc-arena/runs). Caps: $1 a match, $20 a campaign (ledger.mjs; never raised here).

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { MockModel } from './src/mock.mjs';
import { Ledger, readKey, CAPS, PRICES } from './src/ledger.mjs';
import { runMatch, HARNESS_VERSION } from './src/run.mjs';
import { INNER_VERSION } from './src/inner.mjs';
import { fixedPrefix, briefBlock, systemBlocks, userMessage } from './src/prompt.mjs';
import { tokensLowerBound } from './src/feedtext.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const flag = (f) => argv.includes(f);
const val = (f, d) => { const i = argv.indexOf(f); return i >= 0 && i + 1 < argv.length ? argv[i + 1] : d; };

const MODEL = val('--model', 'claude-haiku-5-5');
const config = val('--config', 'A');
const inner = !flag('--bare');
const lastN = Number(val('--last', '0'));
const overlapMs = Number(val('--overlap-ms', '0'));
const innerHz = Number(val('--inner-hz', '60'));
const delayMs = Number(val('--delay-ms', '300'));
const seeds = (val('--seeds', null) ?? val('--seed', '0')).split(',').map(Number);
const serveBin = path.resolve(val('--serve', path.join(here, '../../target/release/examples/serve')));
const port = val('--port', null);
const outDir = path.resolve(val('--out', path.join(os.homedir(), '.local/share/ngc-arena/runs')));
const campaign = val('--campaign', 'arenabot1');
const tag = `${MODEL === 'mock' ? `mock${delayMs}` : `${MODEL}-${config}`}-${inner ? 'inner' : 'bare'}${lastN ? `-last${lastN}` : ''}${overlapMs ? `-ov${overlapMs}` : ''}`;
const entrant = val('--entrant', tag);

if (!['A', 'B'].includes(config)) throw new Error('--config A or B');
if (MODEL !== 'mock' && !PRICES[MODEL]) throw new Error(`no prices for ${MODEL} (ledger.mjs PRICES)`);

const SAMPLE_BRIEF = 'v: 0\nkind: brief\nevent: e0-pad-to-pad\n';

function declaration() {
  const prefix = fixedPrefix({ inner });
  const cfg = MODEL === 'mock' ? { delay_ms: delayMs } : CONFIGS_FOR_DECLARATION[config];
  return {
    entrant, track: 'verified', harness: HARNESS_VERSION, inner_loop: inner ? INNER_VERSION : 'bare',
    model: MODEL, model_version: MODEL, settings: { ...cfg, last_n: lastN, overlap_ms: overlapMs, inner_hz: innerHz },
    prompt_sha256: crypto.createHash('sha256').update(prefix).digest('hex').slice(0, 16),
    command: `node native/tools/arena-bot/bot.mjs --model ${MODEL}${MODEL === 'mock' ? ` --delay-ms ${delayMs}` : ` --config ${config}`}${inner ? '' : ' --bare'}${lastN ? ` --last ${lastN}` : ''}${overlapMs ? ` --overlap-ms ${overlapMs}` : ''} --port <P> --record <R> --entrant ${entrant}`,
  };
}
const CONFIGS_FOR_DECLARATION = {
  A: { thinking: 'disabled', effort: 'low', max_tokens: 256 },
  B: { thinking: 'adaptive', effort: 'low', max_tokens: 4096 },
};

async function main() {
  if (flag('--declare')) { process.stdout.write(`${JSON.stringify(declaration(), null, 1)}\n`); return; }
  if (flag('--table')) { const { table } = await import('./src/table.mjs'); process.stdout.write(table(path.resolve(val('--table')))); return; }
  if (flag('--prompt')) {
    const p = fixedPrefix({ inner });
    process.stdout.write(`${p}\n---\nfixed part: ${p.length} bytes, ${tokensLowerBound(p)} tokens (lower bound; no tokenizer)\n`);
    return;
  }
  let model;
  if (MODEL === 'mock') model = new MockModel({ inner, delayMs });
  else {
    const apiKey = readKey();
    if (!apiKey) { process.stderr.write('no key: ~/.config/ngc-arena/env is not there (nothing else is looked at)\n'); process.exit(2); }
    const { ClaudeModel } = await import('./src/model.mjs');
    model = new ClaudeModel({ apiKey, model: MODEL, config });
  }
  if (flag('--count-tokens')) {
    const prefix = fixedPrefix({ inner });
    const sample = fs.existsSync(path.join(here, 'test/brief-s0.yaml')) ? fs.readFileSync(path.join(here, 'test/brief-s0.yaml'), 'utf8') : SAMPLE_BRIEF;
    const frame = fs.existsSync(path.join(here, 'test/frame-full.yaml')) ? fs.readFileSync(path.join(here, 'test/frame-full.yaml'), 'utf8') : 'v: 0\n';
    const a = await model.countTokens([{ type: 'text', text: prefix }], 'x');
    const b = await model.countTokens(systemBlocks(prefix, briefBlock(sample)), userMessage(frame));
    process.stdout.write(`fixed part + "x": ${a} tokens; with the brief and a full frame: ${b} tokens (lower bound by hand: ${tokensLowerBound(prefix)})\n`);
    return;
  }
  const ledger = MODEL === 'mock' ? null : new Ledger(campaign);
  const results = [];
  for (const seed of seeds) {
    if (ledger) {
      const ok = ledger.mayStart();
      if (!ok.ok) { process.stderr.write(`refused: ${ok.why}\n`); process.exit(3); }
      ledger.match = 0;
    }
    const s = await runMatch({
      model, inner, lastN, overlapMs, innerHz, seed, serveBin, port: port ? Number(port) : null, record: val('--record', null), outDir, entrant, ledger,
    });
    results.push(s);
    if (MODEL === 'mock') model = new MockModel({ inner, delayMs });
  }
  if (ledger) {
    const t = ledger.totals();
    process.stdout.write(`campaign ${campaign}: ${t.calls} calls, $${t.usd.toFixed(4)} of $${CAPS.campaign_usd}\n`);
  }
  if (flag('--json')) process.stdout.write(`${JSON.stringify(results)}\n`);
}

main().catch((e) => { process.stderr.write(`${e.stack ?? e}\n`); process.exit(1); });
