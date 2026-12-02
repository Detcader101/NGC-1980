//! The localhost protocol of the `serve` / `client` examples (a WebSocket is a later job: it needs a dependency).
//!
//! **Framing**: a stream of YAML documents in both directions, each ended by a line `...` (YAML's own document end
//! marker), UTF-8, `\n` line ends. A frame may begin with comment lines the transport adds (`# wall_us: <unix
//! microseconds when the tick's snapshot was taken>`); a YAML reader ignores them. The server's first document is the
//! brief ([`crate::perception::brief`]), then frames; the client's documents are actions ([`crate::action`]).
//!
//! **Flow**: the server keeps at most `window` frames in flight beyond the newest `seq` the client has named in an
//! action (an action may be only `seq: N`, a read receipt). So nothing queues in the socket's buffers: a reader that
//! is slow gets, when it next answers, the newest frame (composed against the last frame it was given), and the
//! sequence numbers say what it skipped.

use std::io::{self, BufRead, Write};
use std::time::{SystemTime, UNIX_EPOCH};

/// Microseconds since the Unix epoch (both ends of a localhost link read the same clock).
pub fn wall_us() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_micros() as u64)
}

/// Read one document (without its `...` line). `None` at the end of the stream.
pub fn read_doc<R: BufRead>(r: &mut R) -> io::Result<Option<String>> {
    let mut doc = String::new();
    let mut line = String::new();
    loop {
        line.clear();
        if r.read_line(&mut line)? == 0 {
            return Ok(if doc.trim().is_empty() { None } else { Some(doc) });
        }
        if line.trim_end() == "..." {
            return Ok(Some(doc));
        }
        doc.push_str(&line);
    }
}

/// Whether a whole document is already buffered (a reader with frames waiting folds them all and answers the newest).
pub fn doc_buffered<R: io::Read>(r: &io::BufReader<R>) -> bool {
    let b = r.buffer();
    b.windows(4).any(|w| w == b"...\n")
}

/// Write one document with an optional transport stamp.
pub fn write_doc<W: Write>(w: &mut W, text: &str, stamp_us: Option<u64>) -> io::Result<()> {
    let mut s = String::with_capacity(text.len() + 32);
    if let Some(u) = stamp_us {
        s.push_str(&format!("# wall_us: {u}\n"));
    }
    s.push_str(text);
    if !text.ends_with('\n') {
        s.push('\n');
    }
    s.push_str("...\n");
    w.write_all(s.as_bytes())?;
    w.flush()
}

/// The stamp of a frame, if the transport put one.
pub fn stamp_of(doc: &str) -> Option<u64> {
    doc.lines().next().and_then(|l| l.strip_prefix("# wall_us: ")).and_then(|v| v.trim().parse().ok())
}

/// Median and 99th percentile of a sample (sorted in place).
pub fn med_p99(v: &mut [f64]) -> (f64, f64) {
    if v.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let at = |q: f64| v[((v.len() as f64 - 1.0) * q).round() as usize];
    (at(0.5), at(0.99))
}

/// The `q` quantile (0..1) of a sample (sorted in place).
pub fn quantile(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() as f64 - 1.0) * q).round() as usize]
}
