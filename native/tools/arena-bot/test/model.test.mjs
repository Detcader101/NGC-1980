// The model's adapter against a stand-in server on localhost (no network, no key): the request it sends, the stream
// read as it grows, the usage kept, the typed errors classified. The stand-in speaks the Messages API's streaming
// events; it proves the harness's side only, not that the provider accepts the request (that is the first real call).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import http from 'node:http';
import { ClaudeModel, CONFIGS } from '../src/model.mjs';
import { systemBlocks } from '../src/prompt.mjs';
import { closed } from '../src/action.mjs';

function standIn(handler) {
  return new Promise((res) => {
    const seen = [];
    const srv = http.createServer((req, resp) => {
      let body = '';
      req.on('data', (d) => { body += d; });
      req.on('end', () => { seen.push({ url: req.url, headers: req.headers, body: JSON.parse(body) }); handler(req, resp); });
    });
    srv.listen(0, '127.0.0.1', () => res({ srv, seen, url: `http://127.0.0.1:${srv.address().port}` }));
  });
}

const sse = (resp, events) => {
  resp.writeHead(200, { 'content-type': 'text/event-stream' });
  for (const e of events) resp.write(`event: ${e.type}\ndata: ${JSON.stringify(e)}\n\n`);
  resp.end();
};

const streamOf = (text, usage, stop = 'end_turn') => [
  { type: 'message_start', message: { id: 'msg_1', type: 'message', role: 'assistant', model: 'claude-haiku-5-5', content: [], stop_reason: null, stop_sequence: null, usage: { input_tokens: usage.input_tokens, cache_creation_input_tokens: usage.cache_creation_input_tokens, cache_read_input_tokens: usage.cache_read_input_tokens, output_tokens: 1 } } },
  { type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } },
  ...text.match(/[\s\S]{1,7}/g).map((t) => ({ type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: t } })),
  { type: 'content_block_stop', index: 0 },
  { type: 'message_delta', delta: { stop_reason: stop, stop_sequence: null }, usage: { output_tokens: usage.output_tokens } },
  { type: 'message_stop' },
];

test('configuration A: the request, the stream, the close, the usage', async () => {
  const answer = 'hold: {gs_kt: 0, vs_fpm: 300}\nhead: {yaw_deg: 5}\n...\n';
  const u = { input_tokens: 420, cache_creation_input_tokens: 0, cache_read_input_tokens: 2300, output_tokens: 24 };
  const { srv, seen, url } = await standIn((req, resp) => sse(resp, streamOf(answer, u)));
  try {
    const m = new ClaudeModel({ apiKey: 'test-key', model: 'claude-haiku-5-5', config: 'A', baseURL: url });
    let closedAt = null;
    const r = await m.call({ system: systemBlocks('fixed', 'brief'), user: 'frame', onText: (t) => { if (closed(t)) { closedAt = t; return true; } return false; } });
    assert.equal(r.stop, 'end_turn');
    assert.equal(r.text, answer);
    assert.equal(closedAt, answer);
    assert.deepEqual(r.usage, u);
    assert.ok(r.ttftMs != null && r.closeMs != null && r.endMs >= r.closeMs);
    const b = seen[0].body;
    assert.equal(seen[0].url, '/v1/messages');
    // SDK 1.12 sends the key as a bearer token; exactly the key given, and no other credential
    assert.equal(seen[0].headers.authorization, 'Bearer test-key');
    assert.equal(seen[0].headers['x-api-key'], undefined);
    assert.equal(b.model, 'claude-haiku-5-5');
    assert.equal(b.stream, true);
    assert.deepEqual(b.thinking, { type: 'disabled' });
    assert.deepEqual(b.output_config, { effort: 'low' });
    assert.equal(b.max_tokens, CONFIGS.A.max_tokens);
    for (const k of ['temperature', 'top_p', 'top_k', 'stop_sequences']) assert.equal(b[k], undefined, k);
    assert.equal(b.messages.length, 1);
    assert.equal(b.messages[0].role, 'user'); // no prefill
    assert.deepEqual(b.system.map((s) => s.cache_control), [{ type: 'ephemeral' }, { type: 'ephemeral' }]);
  } finally { srv.close(); }
});

test('configuration B asks for adaptive thinking with room for it', async () => {
  const { srv, seen, url } = await standIn((req, resp) => sse(resp, streamOf('set: {}\n...\n', { input_tokens: 1, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 3 })));
  try {
    const m = new ClaudeModel({ apiKey: 'k', model: 'claude-haiku-5-5', config: 'B', baseURL: url });
    await m.call({ system: systemBlocks('a', 'b'), user: 'f' });
    assert.deepEqual(seen[0].body.thinking, { type: 'adaptive' });
    assert.deepEqual(seen[0].body.output_config, { effort: 'low' });
    assert.ok(seen[0].body.max_tokens >= 2048);
  } finally { srv.close(); }
});

test('a rate refusal is classified and not retried; a bad request is fatal; max_tokens and refusal are reported', async () => {
  let n = 0;
  const { srv, seen, url } = await standIn((req, resp) => {
    n++;
    if (n === 1) { resp.writeHead(429, { 'content-type': 'application/json' }); resp.end(JSON.stringify({ type: 'error', error: { type: 'rate_limit_error', message: 'slow down' } })); return; }
    if (n === 2) { resp.writeHead(400, { 'content-type': 'application/json' }); resp.end(JSON.stringify({ type: 'error', error: { type: 'invalid_request_error', message: 'bad' } })); return; }
    if (n === 3) { sse(resp, streamOf('set: {coll', { input_tokens: 1, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 256 }, 'max_tokens')); return; }
    sse(resp, streamOf('x', { input_tokens: 1, cache_creation_input_tokens: 0, cache_read_input_tokens: 0, output_tokens: 1 }, 'refusal'));
  });
  try {
    const m = new ClaudeModel({ apiKey: 'k', model: 'claude-haiku-5-5', config: 'A', baseURL: url });
    const r1 = await m.call({ system: systemBlocks('a', 'b'), user: 'f' });
    assert.equal(r1.stop, 'error');
    assert.equal(r1.error.kind, 'rate');
    assert.equal(r1.billed, false);
    assert.equal(seen.length, 1, 'no retry');
    const r2 = await m.call({ system: systemBlocks('a', 'b'), user: 'f' });
    assert.equal(r2.error.kind, 'fatal');
    const r3 = await m.call({ system: systemBlocks('a', 'b'), user: 'f' });
    assert.equal(r3.stop, 'max_tokens');
    assert.equal(r3.usage.output_tokens, 256);
    const r4 = await m.call({ system: systemBlocks('a', 'b'), user: 'f' });
    assert.equal(r4.stop, 'refusal');
  } finally { srv.close(); }
});
