// The model behind the harness, on the official SDK (@anthropic-ai/sdk). One interface for every model (and the mock,
// mock.mjs): `call({system, user, onText}) -> {text, stop, ttftMs, closeMs, endMs, usage, billed}`.
// Configurations (arena-bot1 brief; ARENA.md "The first opponent, decided"): A thinking off + effort low, a small
// max_tokens; B thinking adaptive + effort low, max_tokens room for its thinking. No sampling parameters, no prefill.
// Streaming always; `onText` sees the text as it grows (the caller applies the action when its document closes).
// Retries: none (`maxRetries: 0`): a failed or rate-refused call is not retried late; the next frame's call replaces it.

import Anthropic from '@anthropic-ai/sdk';

export const CONFIGS = {
  A: { thinking: { type: 'disabled' }, output_config: { effort: 'low' }, max_tokens: 256 },
  B: { thinking: { type: 'adaptive' }, output_config: { effort: 'low' }, max_tokens: 4096 },
};

/** What a failed call means for the loop. */
export function classify(err) {
  if (err instanceof Anthropic.RateLimitError) {
    const body = JSON.stringify(err.error ?? {});
    return { kind: body.includes('enforced_spend_limit_reached') ? 'fatal' : 'rate', status: 429 };
  }
  if (err instanceof Anthropic.APIUserAbortError) return { kind: 'aborted' };
  if (err instanceof Anthropic.APIConnectionTimeoutError) return { kind: 'timeout' };
  if (err instanceof Anthropic.APIConnectionError) return { kind: 'network' };
  if (err instanceof Anthropic.BadRequestError || err instanceof Anthropic.AuthenticationError
    || err instanceof Anthropic.PermissionDeniedError || err instanceof Anthropic.NotFoundError
    || err instanceof Anthropic.PaymentRequiredError) return { kind: 'fatal', status: err.status };
  if (err instanceof Anthropic.APIError) return { kind: 'server', status: err.status };
  return { kind: 'fatal' };
}

export class ClaudeModel {
  /** @param {{apiKey: string, model: string, config: 'A'|'B', timeoutMs?: number}} o */
  constructor({ apiKey, model, config, timeoutMs = 20000, baseURL = 'https://api.anthropic.com' }) {
    this.id = model;
    this.config = config;
    this.cfg = CONFIGS[config];
    // the key passed explicitly (never from the environment); the address fixed, so no variable can redirect it
    // (`baseURL` is given only by the package's own test, a stand-in server on localhost)
    // `authToken: null` too: left undefined, the SDK would read ANTHROPIC_AUTH_TOKEN from the environment and could
    // send a second credential beside the key
    this.client = new Anthropic({ apiKey, authToken: null, baseURL, maxRetries: 0, timeout: timeoutMs });
  }

  get maxTokens() { return this.cfg.max_tokens; }

  /** Count the prompt's tokens (free; no generation). */
  async countTokens(system, user) {
    const r = await this.client.messages.countTokens({
      model: this.id, system, messages: [{ role: 'user', content: user }],
      thinking: this.cfg.thinking,
    });
    return r.input_tokens;
  }

  async call({ system, user, onText }) {
    const t0 = performance.now();
    let ttftMs = null, firstEventMs = null, closeMs = null, text = '';
    const usage = { input_tokens: 0, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 0 };
    const stream = this.client.messages.stream({
      model: this.id,
      max_tokens: this.cfg.max_tokens,
      thinking: this.cfg.thinking,
      output_config: this.cfg.output_config,
      system,
      messages: [{ role: 'user', content: user }],
    });
    try {
      for await (const ev of stream) {
        if (firstEventMs == null) firstEventMs = performance.now() - t0;
        if (ev.type === 'message_start') {
          const u = ev.message.usage;
          usage.input_tokens = u.input_tokens ?? 0;
          usage.cache_creation_input_tokens = u.cache_creation_input_tokens ?? 0;
          usage.cache_read_input_tokens = u.cache_read_input_tokens ?? 0;
          usage.output_tokens = u.output_tokens ?? 0;
        } else if (ev.type === 'message_delta') {
          if (ev.usage?.output_tokens != null) usage.output_tokens = ev.usage.output_tokens;
        } else if (ev.type === 'content_block_delta' && ev.delta.type === 'text_delta') {
          if (ttftMs == null) ttftMs = performance.now() - t0;
          text += ev.delta.text;
          if (closeMs == null && onText?.(text)) closeMs = performance.now() - t0;
        }
      }
      const msg = await stream.finalMessage();
      const u = msg.usage;
      usage.input_tokens = u.input_tokens ?? usage.input_tokens;
      usage.cache_creation_input_tokens = u.cache_creation_input_tokens ?? usage.cache_creation_input_tokens;
      usage.cache_read_input_tokens = u.cache_read_input_tokens ?? usage.cache_read_input_tokens;
      usage.output_tokens = u.output_tokens ?? usage.output_tokens;
      const thinkingOut = u.output_tokens_details?.thinking_tokens ?? null;
      return {
        text, stop: msg.stop_reason, stopDetails: msg.stop_reason === 'refusal' ? msg.stop_details ?? null : null,
        firstEventMs, ttftMs, closeMs, endMs: performance.now() - t0, usage, thinkingOut, billed: true,
      };
    } catch (err) {
      const c = classify(err);
      // what was billed before the failure (input from message_start, output so far) still goes to the ledger
      return {
        text, stop: 'error', error: { ...c, name: err?.constructor?.name, message: String(err?.message ?? err).slice(0, 300) },
        firstEventMs, ttftMs, closeMs, endMs: performance.now() - t0, usage, billed: firstEventMs != null,
      };
    }
  }
}
