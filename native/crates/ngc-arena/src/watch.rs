//! (arenaview1) The seat's feed served live to watchers: the frames an agent holding the seat would be given, while
//! someone else (a person in the rendered program, or a record being replayed) holds the controls.
//!
//! **What a watcher gets** is exactly what `examples/serve.rs` gives an agent (the framing of [`crate::wire`]): the
//! brief first, then frames composed by its own [`Feed`] (full, then deltas against the last frame *it* was given,
//! newest wins, at most `window` frames ahead of its receipts), each with the `# wall_us:` stamp of the tick's
//! snapshot, and each carrying in `ack` the answer to the seat's last action, as the seat's holder would see it.
//! Beside the frames it gets **side documents**, each headed by a transport comment `# doc: <kind>` (a YAML reader
//! ignores comments, so an agent's client reads the stream unchanged):
//! - `# doc: action` with `# tick: N`: the seat's action that took effect at tick N, as the one line of flow YAML the
//!   record keeps for it (`Action::to_yaml_line`): the person's stick and keys as the action an agent would write.
//! - `# doc: <kind>` for anything else the publisher says (the program: `status`, `result`, `replay`), a YAML map.
//!
//! **A watcher does not hold the seat.** Its documents are read for `seq` (receipts), `rate_hz` and `resync` only; an
//! action that sets an axis, presses a button or turns the head is refused (its next frame's `ack` says why), so
//! nothing but the seat's holder touches the session (ARENA.md F1).
//!
//! **Connections.** `listen`: a watcher connects to 127.0.0.1:port (as to `serve`). `dial`: the publisher connects to a
//! watcher listening on 127.0.0.1:port, and tries again every second while none is connected. The second exists for
//! this PC: the program runs on Windows and the viewer in WSL; Windows reaches WSL's localhost, WSL does not reach
//! Windows' (measured 2026-11-23, findings native-arena-view.md).

use crate::action::Action;
use crate::feed::{Feed, Snapshot};
use crate::wire::{read_doc, wall_us, write_doc};
use crate::yaml::{Node, to_yaml, write_flow};
use std::collections::VecDeque;
use std::io::{self, BufReader};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// How a watch is served.
#[derive(Clone, Debug)]
pub struct WatchConfig {
    /// listen on 127.0.0.1 at this port (0: any free port; [`Watch::port`] says which)
    pub listen: Option<u16>,
    /// connect to a watcher listening on 127.0.0.1 at this port, again every second while none is connected
    pub dial: Option<u16>,
    /// frames a second for a watcher that has not asked for a rate (1..360)
    pub rate_hz: f64,
    /// frames in flight beyond a watcher's receipts (`serve`'s window)
    pub window: usize,
    /// a full frame at least this often (s of match clock)
    pub full_every_s: f64,
    /// who holds the seat (for a refused action's reason)
    pub holder: String,
    /// (the seat held through the socket) listen on 127.0.0.1 at this port for the seat's holder: an agent's client,
    /// as on `serve`; its actions are taken ([`Watch::take_seat`]), not refused
    pub seat_listen: Option<u16>,
    /// connect to the seat's holder at 127.0.0.1:port, again every second while none is connected (a bridge on WSL's
    /// side: tools/arena-view/view.mjs `--seat-bridge`)
    pub seat_dial: Option<u16>,
}

impl Default for WatchConfig {
    fn default() -> Self {
        WatchConfig {
            listen: None,
            dial: None,
            rate_hz: 360.0,
            window: 2,
            full_every_s: 3.0,
            holder: "the person in the program".into(),
            seat_listen: None,
            seat_dial: None,
        }
    }
}

/// One watcher, as the publisher sees it.
#[derive(Clone, Debug, Default)]
pub struct WatcherInfo {
    pub id: u64,
    pub peer: String,
    /// frames a second it asked for (or the default)
    pub rate_hz: f64,
    pub frames: u64,
    pub bytes: u64,
    pub alive: bool,
    /// it holds the seat (its actions are taken)
    pub holder: bool,
}

/// An action from the seat's holder, as it arrived: the action, its comment lines (an agent's note to itself, the
/// harness's `# ` line), and the time from the snapshot it names to its arrival (ms, wall clock).
#[derive(Clone, Debug)]
pub struct SeatIn {
    pub action: Action,
    pub notes: Vec<String>,
    pub delay_ms: Option<f64>,
}

/// The seat's holder on the socket: connected (or dialled), started (its first document came), gone (it left after
/// starting).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeatState {
    pub connected: bool,
    pub started: bool,
    pub gone: bool,
}

#[derive(Default)]
struct Client {
    info: WatcherInfo,
    /// a frame every `every` ticks
    every: u64,
    chosen: bool,
    receipt: Option<u64>,
    resync: bool,
    refusal: Option<String>,
}

#[derive(Default)]
struct Shared {
    snap: Option<(Arc<Snapshot>, u64)>,
    /// side documents (framed text without the `...`), with their running number
    docs: VecDeque<(u64, Arc<String>)>,
    next_doc: u64,
    /// the newest side document of each kind but `action` (a watcher that connects late is given these first)
    notes: Vec<(String, Arc<String>)>,
    /// the seat's last action: its running number and the frame it named
    ack: Option<(u64, Option<u64>)>,
    generation: u64,
    default_every: u64,
    clients: Vec<Client>,
    next_id: u64,
    done: bool,
    brief: String,
    /// the seat holder's actions not yet taken, and when each recent snapshot was published (tick, unix us)
    inbox: Vec<SeatIn>,
    stamps: VecDeque<(u64, u64)>,
    seat: SeatState,
    /// the match's last tick (its snapshot goes to every client whatever its rate, as `serve` sends the last frame)
    end_tick: Option<u64>,
}

/// The live watch of one seat.
pub struct Watch {
    shared: Arc<(Mutex<Shared>, Condvar)>,
    cfg: WatchConfig,
    port: Option<u16>,
    seat_port: Option<u16>,
}

fn listen(p: u16, shared: &Arc<(Mutex<Shared>, Condvar)>, cfg: &WatchConfig, holder: bool) -> io::Result<u16> {
    let l = TcpListener::bind(("127.0.0.1", p))?;
    let port = l.local_addr()?.port();
    let (sh, c) = (shared.clone(), cfg.clone());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            if sh.0.lock().unwrap().done {
                return;
            }
            serve_client(s, sh.clone(), c.clone(), false, holder);
        }
    });
    Ok(port)
}

fn dial(p: u16, shared: &Arc<(Mutex<Shared>, Condvar)>, cfg: &WatchConfig, holder: bool) {
    let (sh, c) = (shared.clone(), cfg.clone());
    std::thread::spawn(move || {
        let addr = SocketAddr::from(([127, 0, 0, 1], p));
        loop {
            {
                let g = sh.0.lock().unwrap();
                if g.done || holder && g.seat.gone {
                    return;
                }
                let dialed = g
                    .clients
                    .iter()
                    .any(|c| c.info.alive && c.info.holder == holder && c.info.peer.starts_with("dialed"));
                drop(g);
                if !dialed && let Ok(s) = TcpStream::connect_timeout(&addr, Duration::from_millis(300)) {
                    serve_client(s, sh.clone(), c.clone(), true, holder);
                }
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

fn every_of(hz: f64) -> u64 {
    (crate::TICK_HZ as f64 / hz.clamp(1.0, crate::TICK_HZ as f64)).round().max(1.0) as u64
}

impl Watch {
    /// Start serving (threads of its own; the publisher's calls never wait on a watcher).
    pub fn start(cfg: WatchConfig, brief: String) -> io::Result<Watch> {
        let shared = Arc::new((
            Mutex::new(Shared { brief, default_every: every_of(cfg.rate_hz), ..Shared::default() }),
            Condvar::new(),
        ));
        let mut port = None;
        if let Some(p) = cfg.listen {
            port = Some(listen(p, &shared, &cfg, false)?);
        }
        let seat_port = match cfg.seat_listen {
            Some(p) => Some(listen(p, &shared, &cfg, true)?),
            None => None,
        };
        if let Some(p) = cfg.dial {
            dial(p, &shared, &cfg, false);
        }
        if let Some(p) = cfg.seat_dial {
            dial(p, &shared, &cfg, true);
        }
        Ok(Watch { shared, cfg, port, seat_port })
    }

    /// The port it listens on, if it does.
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// The port the seat's holder may connect to, if it listens for one.
    pub fn seat_port(&self) -> Option<u16> {
        self.seat_port
    }

    /// The seat holder's actions since the last call, in the order they arrived.
    pub fn take_seat(&self) -> Vec<SeatIn> {
        std::mem::take(&mut self.shared.0.lock().unwrap().inbox)
    }

    /// Where the seat's holder is.
    pub fn seat(&self) -> SeatState {
        let g = self.shared.0.lock().unwrap();
        SeatState { connected: g.clients.iter().any(|c| c.info.alive && c.info.holder), ..g.seat }
    }

    pub fn config(&self) -> &WatchConfig {
        &self.cfg
    }

    /// Whether any watcher is due a frame at this tick (so the publisher takes a snapshot only when one is).
    pub fn wants(&self, tick: u64) -> bool {
        let g = self.shared.0.lock().unwrap();
        g.clients.iter().any(|c| c.info.alive && tick.is_multiple_of(c.every.max(1)))
    }

    /// Whether any watcher is connected.
    pub fn watched(&self) -> bool {
        self.shared.0.lock().unwrap().clients.iter().any(|c| c.info.alive)
    }

    /// The seat's state at a tick: the newest snapshot (it replaces any a writer has not taken yet).
    /// The match's last snapshot: every client is given it, whatever its rate.
    pub fn publish_end(&self, snap: Snapshot) {
        self.shared.0.lock().unwrap().end_tick = Some(snap.tick);
        self.publish(snap);
    }

    pub fn publish(&self, snap: Snapshot) {
        let (m, cv) = &*self.shared;
        let mut g = m.lock().unwrap();
        let now = wall_us();
        g.stamps.push_back((snap.tick, now));
        if g.stamps.len() > 4096 {
            g.stamps.pop_front();
        }
        g.snap = Some((Arc::new(snap), now));
        cv.notify_all();
    }

    /// The seat's action that took effect at `tick` (as the record keeps it): a side document for every watcher, and
    /// the answer in each one's next frame.
    pub fn action(&self, tick: u64, a: &Action) {
        self.action_noted(tick, a, None, &[]);
    }

    /// [`Watch::action`] with what an agent's action came with: the delay from its frame to its arrival (`# delay_ms:`)
    /// and its own comment lines (`# note:`, one line each).
    pub fn action_noted(&self, tick: u64, a: &Action, delay_ms: Option<f64>, notes: &[String]) {
        let mut text = format!("# doc: action\n# tick: {tick}\n");
        if let Some(d) = delay_ms {
            text.push_str(&format!("# delay_ms: {d:.1}\n"));
        }
        for n in notes {
            text.push_str(&format!("# note: {}\n", n.replace('\n', " ")));
        }
        text.push_str(&a.to_yaml_line());
        text.push('\n');
        let (m, cv) = &*self.shared;
        let mut g = m.lock().unwrap();
        let n = g.next_doc;
        g.ack = Some((n, a.seq));
        push_doc(&mut g, text);
        cv.notify_all();
    }

    /// Any other side document: `kind` names it, `body` is a YAML map.
    pub fn note(&self, kind: &str, body: &Node) {
        let text = format!("# doc: {kind}\n{}", to_yaml(body));
        let (m, cv) = &*self.shared;
        let mut g = m.lock().unwrap();
        let a = Arc::new(text.clone());
        match g.notes.iter_mut().find(|(k, _)| k == kind) {
            Some(x) => x.1 = a,
            None => g.notes.push((kind.to_string(), a)),
        }
        push_doc(&mut g, text);
        cv.notify_all();
    }

    /// The seat starts over (a replay jumped): every watcher's next frame is full, and older snapshots are dropped.
    pub fn reset(&self, brief: String) {
        let (m, cv) = &*self.shared;
        let mut g = m.lock().unwrap();
        g.generation += 1;
        g.snap = None;
        g.ack = None;
        g.brief = brief;
        cv.notify_all();
    }

    /// The rate for watchers that have not chosen one (a replay follows the entrant's own `rate_hz`).
    pub fn set_default_rate(&self, hz: f64) {
        let mut g = self.shared.0.lock().unwrap();
        g.default_every = every_of(hz);
        let e = g.default_every;
        for c in g.clients.iter_mut().filter(|c| !c.chosen) {
            c.every = e;
            c.info.rate_hz = crate::TICK_HZ as f64 / e as f64;
        }
    }

    /// The watchers, connected or not.
    pub fn watchers(&self) -> Vec<WatcherInfo> {
        self.shared.0.lock().unwrap().clients.iter().map(|c| c.info.clone()).collect()
    }

    /// Stop: writers give the newest snapshot and what side documents remain, then close.
    pub fn finish(&self) {
        let (m, cv) = &*self.shared;
        m.lock().unwrap().done = true;
        cv.notify_all();
    }
}

fn push_doc(g: &mut Shared, text: String) {
    let n = g.next_doc;
    g.docs.push_back((n, Arc::new(text)));
    g.next_doc += 1;
    while g.docs.len() > 8192 {
        g.docs.pop_front();
    }
}

/// A watcher's two threads: its documents in, its frames and side documents out.
fn serve_client(
    stream: TcpStream,
    shared: Arc<(Mutex<Shared>, Condvar)>,
    cfg: WatchConfig,
    dialed: bool,
    holder: bool,
) {
    stream.set_nodelay(true).ok();
    let peer = stream.peer_addr().map_or("?".into(), |a| a.to_string());
    let id = {
        let mut g = shared.0.lock().unwrap();
        // one holder at a time
        if holder && (g.seat.gone || g.clients.iter().any(|c| c.info.alive && c.info.holder)) {
            let mut s = stream;
            let _ = write_doc(&mut s, "# doc: refused\nwhy: the seat is taken\n", None);
            s.shutdown(Shutdown::Both).ok();
            return;
        }
        let id = g.next_id;
        g.next_id += 1;
        let every = g.default_every;
        g.clients.push(Client {
            info: WatcherInfo {
                id,
                peer: if dialed { format!("dialed {peer}") } else { peer },
                rate_hz: crate::TICK_HZ as f64 / every as f64,
                alive: true,
                holder,
                ..WatcherInfo::default()
            },
            every,
            ..Client::default()
        });
        id
    };
    let Ok(rd) = stream.try_clone() else { return };
    {
        let shared = shared.clone();
        let held_by = cfg.holder.clone();
        std::thread::spawn(move || {
            let mut r = BufReader::new(rd);
            while let Ok(Some(doc)) = read_doc(&mut r) {
                let (m, cv) = &*shared;
                let mut g = m.lock().unwrap();
                let arrived = wall_us();
                let parsed = Action::parse(&doc);
                if holder {
                    g.seat.started = true;
                    if let Ok(a) = &parsed {
                        let delay_ms = a.seq.and_then(|q| {
                            g.stamps.iter().find(|x| x.0 == q).map(|x| arrived.saturating_sub(x.1) as f64 / 1000.0)
                        });
                        let notes = doc
                            .lines()
                            .filter_map(|l| l.strip_prefix('#'))
                            .map(|l| l.trim().to_string())
                            .filter(|l| !l.is_empty())
                            .collect();
                        g.inbox.push(SeatIn { action: a.clone(), notes, delay_ms });
                    }
                }
                let Some(c) = g.clients.iter_mut().find(|c| c.info.id == id) else { break };
                match parsed {
                    Err(e) => c.refusal = Some(e),
                    Ok(a) => {
                        if !holder
                            && (a.cyclic.is_some()
                                || a.collective.is_some()
                                || a.pedal.is_some()
                                || !a.press.is_empty()
                                || a.head_yaw.is_some()
                                || a.head_pitch.is_some())
                        {
                            c.refusal =
                                Some(format!("a watcher's controls are not taken: the seat is held by {held_by}"));
                        }
                        if let Some(r) = a.rate_hz {
                            c.every = every_of(r);
                            c.chosen = true;
                            c.info.rate_hz = crate::TICK_HZ as f64 / c.every as f64;
                        }
                        c.resync |= a.resync;
                        if let Some(q) = a.seq {
                            c.receipt = Some(c.receipt.map_or(q, |r| r.max(q)));
                        }
                    }
                }
                cv.notify_all();
            }
            let (m, cv) = &*shared;
            let mut g = m.lock().unwrap();
            if holder && g.seat.started {
                g.seat.gone = true;
            }
            if let Some(c) = g.clients.iter_mut().find(|c| c.info.id == id) {
                c.info.alive = false;
            }
            cv.notify_all();
        });
    }
    std::thread::spawn(move || {
        let mut out = stream;
        let _ = writer(&mut out, &shared, &cfg, id);
        let (m, cv) = &*shared;
        if let Some(c) = m.lock().unwrap().clients.iter_mut().find(|c| c.info.id == id) {
            c.info.alive = false;
        }
        cv.notify_all();
        out.shutdown(Shutdown::Both).ok();
    });
}

fn writer(out: &mut TcpStream, shared: &Arc<(Mutex<Shared>, Condvar)>, cfg: &WatchConfig, id: u64) -> io::Result<()> {
    let mut feed = Feed::new(cfg.full_every_s);
    let mut last: Option<u64> = None;
    let mut sent: VecDeque<u64> = VecDeque::new();
    let (brief, notes, mut next_doc, mut generation, mut ack_seen, holder) = {
        let g = shared.0.lock().unwrap();
        let holder = g.clients.iter().any(|c| c.info.id == id && c.info.holder);
        (g.brief.clone(), g.notes.clone(), g.next_doc, g.generation, g.ack.map(|a| a.0), holder)
    };
    // (the seat's holder is given exactly what `serve` gives an agent: the brief and frames, no side documents)
    write_doc(out, &brief, None)?;
    for (_, n) in notes.iter().filter(|_| !holder) {
        write_doc(out, n, None)?;
    }
    loop {
        let (docs, frame) = {
            let (m, cv) = &**shared;
            let mut g = m.lock().unwrap();
            loop {
                let Some(c) = g.clients.iter().find(|c| c.info.id == id) else { return Ok(()) };
                if !c.info.alive {
                    return Ok(());
                }
                let fresh = g.generation != generation;
                let newer = g.snap.as_ref().is_some_and(|(s, _)| fresh || last.is_none_or(|l| s.tick > l));
                let due = g.snap.as_ref().is_some_and(|(s, _)| {
                    s.tick.is_multiple_of(c.every.max(1)) || g.done || g.end_tick == Some(s.tick)
                });
                let in_flight = sent.iter().filter(|&&q| c.receipt.is_none_or(|r| q > r)).count();
                let docs_waiting = !holder && g.next_doc > next_doc;
                if docs_waiting || (newer && due && (in_flight < cfg.window || fresh)) {
                    break;
                }
                if g.done {
                    return Ok(());
                }
                g = cv.wait(g).unwrap();
            }
            let oldest = g.docs.front().map_or(g.next_doc, |d| d.0);
            next_doc = next_doc.max(oldest);
            let docs: Vec<Arc<String>> = g.docs.iter().filter(|d| d.0 >= next_doc).map(|d| d.1.clone()).collect();
            next_doc = g.next_doc;
            let c = g.clients.iter().find(|c| c.info.id == id).unwrap();
            let fresh = g.generation != generation;
            let newer = g.snap.as_ref().is_some_and(|(s, _)| fresh || last.is_none_or(|l| s.tick > l));
            let due = g
                .snap
                .as_ref()
                .is_some_and(|(s, _)| s.tick.is_multiple_of(c.every.max(1)) || g.done || g.end_tick == Some(s.tick));
            let in_flight = sent.iter().filter(|&&q| c.receipt.is_none_or(|r| q > r)).count();
            let frame = if newer && due && (in_flight < cfg.window || fresh) {
                let (s, st) = g.snap.clone().unwrap();
                let ack = g.ack;
                let gnow = g.generation;
                let c = g.clients.iter_mut().find(|c| c.info.id == id).unwrap();
                let resync = std::mem::take(&mut c.resync);
                let refusal = c.refusal.take();
                Some((s, st, ack, gnow, resync, refusal))
            } else {
                None
            };
            (docs, frame)
        };
        for d in docs.iter().filter(|_| !holder) {
            write_doc(out, d, None)?;
        }
        if let Some((snap, stamp, ack, gnow, resync, refusal)) = frame {
            if gnow != generation {
                generation = gnow;
                feed = Feed::new(cfg.full_every_s);
                sent.clear();
                ack_seen = None;
                let brief = shared.0.lock().unwrap().brief.clone();
                write_doc(out, &brief, None)?;
            }
            if let Some((n, seq)) = ack
                && ack_seen != Some(n)
            {
                ack_seen = Some(n);
                feed.acknowledge(seq, None);
            }
            if let Some(e) = refusal {
                feed.acknowledge(None, Some(e));
            }
            feed.force_full |= resync;
            let (text, _) = feed.compose(&snap);
            last = Some(snap.tick);
            write_doc(out, &text, Some(stamp))?;
            sent.push_back(snap.tick);
            if sent.len() > 64 {
                sent.pop_front();
            }
            let mut g = shared.0.lock().unwrap();
            if let Some(c) = g.clients.iter_mut().find(|c| c.info.id == id) {
                c.info.frames += 1;
                c.info.bytes += text.len() as u64;
            }
        }
    }
}

/// A frame's content in one canonical line, for comparing what two readers hold: the frame's header (`v`, `seq`,
/// `base`, `t`, `kind`, `ack`, `gone`) and `sound.cues` (they depend on the reader's own last frame) left out, map keys
/// sorted, a list of things with ids sorted by id, every scalar as the feed prints it. The viewer's `canon` in
/// `native/tools/arena-view/feed.mjs` is the same function.
pub fn canonical(frame: &Node) -> String {
    fn go(out: &mut String, n: &Node, top: bool) {
        match n {
            Node::Map(kv) => {
                let mut v: Vec<&(String, Node)> = kv
                    .iter()
                    .filter(|(k, _)| {
                        !top || !matches!(k.as_str(), "v" | "seq" | "base" | "t" | "kind" | "ack" | "gone")
                    })
                    .collect();
                v.sort_by(|a, b| a.0.cmp(&b.0));
                out.push('{');
                for (i, (k, x)) in v.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(k);
                    out.push(':');
                    go(out, x, false);
                }
                out.push('}');
            }
            Node::List(l) => {
                let mut v: Vec<&Node> = l.iter().collect();
                if v.iter().all(|x| x.get("id").and_then(Node::as_str).is_some()) {
                    v.sort_by(|a, b| a.get("id").and_then(Node::as_str).cmp(&b.get("id").and_then(Node::as_str)));
                }
                out.push('[');
                for (i, x) in v.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    go(out, x, false);
                }
                out.push(']');
            }
            x => write_flow(out, x),
        }
    }
    let mut s = String::new();
    let mut f = frame.clone();
    if let Some(snd) = f.get_mut("sound") {
        snd.remove("cues");
    }
    go(&mut s, &f, true);
    s
}
