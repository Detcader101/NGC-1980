// The whole loop through the session's server (localhost, the stepped clock: a test tool, not a rated class), with the
// mock model: no key, no cost. Skipped when the `serve` example has not been built
// (cargo build --release -j 2 -p ngc-arena --examples).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { runMatch } from '../src/run.mjs';
import { MockModel } from '../src/mock.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const serveBin = path.join(here, '../../../target/release/examples/serve');

test('the mock lands through the socket with the inner loop (stepped clock)', { skip: !fs.existsSync(serveBin) && 'serve not built', timeout: 120000 }, async () => {
  const outDir = fs.mkdtempSync(path.join(os.tmpdir(), 'arena-bot-flight-'));
  try {
    const s = await runMatch({
      model: new MockModel({ inner: true, delayMs: 0 }), inner: true, lastN: 0, overlapMs: 0, innerHz: 60, seed: 2,
      serveBin, outDir, entrant: 'mock0-inner-test', ledger: null, clock: 'stepped', log: () => {},
    });
    assert.equal(s.status, 'complete', JSON.stringify(s.outcome));
    assert.equal(s.outcome, 'landed on the pad');
    assert.ok(s.applied > 50);
    assert.equal(s.invalid, 0);
    assert.equal(s.refused_actions, 0);
    assert.ok(s.server.some((l) => l.includes('the same')), 'the record replays to the same digest');
  } finally { fs.rmSync(outDir, { recursive: true, force: true }); }
});
