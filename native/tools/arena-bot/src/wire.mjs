// The session's localhost socket (ngc_arena::wire): YAML documents ended by a line `...`, both ways. The server's
// first document is the brief, then frames (each may start with `# wall_us: N`); the client's documents are actions.
// Flow: the server keeps at most `window` frames in flight beyond the newest `seq` the client has named, so a client
// that names every frame it reads (a read receipt, or an action) always holds a fresh one.

import net from 'node:net';
import { spawn } from 'node:child_process';

export class Wire {
  /** @param {(doc: string) => void} onDoc @param {() => void} onClose */
  constructor(onDoc, onClose) {
    this.onDoc = onDoc;
    this.onClose = onClose;
    this.buf = '';
    this.sock = null;
    this.closed = false;
  }

  connect(port, host = '127.0.0.1') {
    return new Promise((resolve, reject) => {
      const s = net.connect({ port, host }, () => resolve());
      s.setNoDelay(true);
      s.setEncoding('utf8');
      s.on('data', (d) => this.#data(d));
      s.on('error', (e) => { if (!this.sock) reject(e); });
      s.on('close', () => { this.closed = true; this.onClose?.(); });
      this.sock = s;
    });
  }

  #data(d) {
    this.buf += d;
    for (;;) {
      const at = this.buf.indexOf('\n...\n');
      const start = this.buf.startsWith('...\n') ? 0 : -1;
      if (start === 0) { this.buf = this.buf.slice(4); this.onDoc(''); continue; }
      if (at < 0) break;
      const doc = this.buf.slice(0, at + 1);
      this.buf = this.buf.slice(at + 5);
      this.onDoc(doc);
    }
  }

  send(text) {
    if (this.closed || !this.sock) return false;
    this.sock.write(text.endsWith('\n') ? `${text}...\n` : `${text}\n...\n`);
    return true;
  }

  close() {
    if (this.sock && !this.closed) this.sock.end();
  }
}

/**
 * Start the session's server (the `serve` example's binary) on a free port; resolves with the port once it prints
 * `listening 127.0.0.1:P`. Its later output is collected for `done`.
 */
export function startServer(bin, args) {
  return new Promise((resolve, reject) => {
    const p = spawn(bin, ['--port', '0', ...args], { stdio: ['ignore', 'pipe', 'pipe'] });
    let out = '';
    let resolved = false;
    const done = new Promise((res) => p.on('close', (code) => res({ code, out })));
    p.stdout.setEncoding('utf8');
    p.stderr.setEncoding('utf8');
    p.stdout.on('data', (d) => {
      out += d;
      const m = /listening [\d.]+:(\d+)/.exec(out);
      if (m && !resolved) { resolved = true; resolve({ port: Number(m[1]), proc: p, done }); }
    });
    p.stderr.on('data', (d) => { out += d; });
    p.on('error', reject);
    p.on('close', (code) => { if (!resolved) reject(new Error(`server exited (${code}): ${out.slice(-400)}`)); });
  });
}
