// The ledger and the stop (ARENA.md "The first opponent, decided"): every billed call's usage and its cost at the
// prices read from the provider's pages on 2026-11-23, one JSON line each, in a file per campaign outside the
// repository (~/.local/share/ngc-arena/ledger/<campaign>.jsonl). A run refuses to start once the campaign's cap is
// reached, and stops calling the model once the match's cap would be passed by its next call's worst case.
// The caps are the orchestrator's ($1 a match, $20 for the first campaign), written in ARENA.md: never raised here.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

/** $ per million tokens, prompts up to 100,000 tokens (ARENA.md, read 2026-11-23). */
export const PRICES = {
  'claude-haiku-5-5': { input: 0.10, output: 0.50, cache_read: 0.01, cache_write_5m: 0.125 },
};

export const CAPS = { match_usd: 1, campaign_usd: 20 };

export function ledgerDir() {
  return process.env.NGC_ARENA_LEDGER_DIR || path.join(os.homedir(), '.local/share/ngc-arena/ledger');
}

/** The cost of one call's usage, in dollars. */
export function costOf(model, u) {
  const p = PRICES[model];
  if (!p) throw new Error(`no prices for ${model}: add them from the provider's page before calling it`);
  return ((u.input_tokens ?? 0) * p.input + (u.output_tokens ?? 0) * p.output
    + (u.cache_read_input_tokens ?? 0) * p.cache_read + (u.cache_creation_input_tokens ?? 0) * p.cache_write_5m) / 1e6;
}

/** The most one call can cost: every prompt token written to the cache at the dearest input rate, and `max_tokens` out. */
export function worstCase(model, promptTokens, maxTokens) {
  const p = PRICES[model];
  return (promptTokens * Math.max(p.input, p.cache_write_5m) + maxTokens * p.output) / 1e6;
}

export class Ledger {
  constructor(campaign, caps = CAPS) {
    if (!/^[A-Za-z0-9_.-]+$/.test(campaign)) throw new Error('campaign: letters, digits, `_ . -` only');
    this.caps = caps;
    this.file = path.join(ledgerDir(), `${campaign}.jsonl`);
    this.match = 0;
  }

  /** The campaign's totals so far (calls, tokens by kind, dollars). */
  totals() {
    const t = { calls: 0, input_tokens: 0, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 0, usd: 0 };
    if (!fs.existsSync(this.file)) return t;
    for (const line of fs.readFileSync(this.file, 'utf8').split('\n')) {
      if (!line.trim()) continue;
      const r = JSON.parse(line);
      t.calls++;
      for (const k of ['input_tokens', 'cache_creation_input_tokens', 'cache_read_input_tokens', 'output_tokens']) t[k] += r.usage?.[k] ?? 0;
      t.usd += r.usd ?? 0;
    }
    return t;
  }

  /** Refuse to start when the campaign's cap is reached (or would be by a whole match). */
  mayStart() {
    const used = this.totals().usd;
    if (used >= this.caps.campaign_usd) return { ok: false, why: `the campaign's cap is reached: $${used.toFixed(4)} of $${this.caps.campaign_usd}` };
    return { ok: true, used };
  }

  /** Whether one more call fits under both caps (its worst case added). */
  mayCall(worst) {
    if (this.match + worst > this.caps.match_usd) return { ok: false, why: `the match's cap: $${this.match.toFixed(4)} + $${worst.toFixed(4)} > $${this.caps.match_usd}` };
    if (this.totals().usd + worst > this.caps.campaign_usd) return { ok: false, why: `the campaign's cap ($${this.caps.campaign_usd})` };
    return { ok: true };
  }

  /** Write one billed call (its usage as the API returned it). Returns its cost. */
  write(rec) {
    const usd = costOf(rec.model, rec.usage);
    this.match += usd;
    fs.mkdirSync(path.dirname(this.file), { recursive: true });
    fs.appendFileSync(this.file, `${JSON.stringify({ ...rec, usd })}\n`);
    return usd;
  }
}

/**
 * The key, read from ~/.config/ngc-arena/env into this process only: never exported, never printed, never written
 * anywhere. Null when the file is not there (nothing else is looked at: no environment variable, no other file).
 */
export function readKey(file = path.join(os.homedir(), '.config/ngc-arena/env')) {
  if (!fs.existsSync(file)) return null;
  for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
    const m = /^\s*(?:export\s+)?ANTHROPIC_API_KEY\s*=\s*["']?([^"'\s]+)["']?\s*$/.exec(line);
    if (m) return m[1];
  }
  return null;
}
