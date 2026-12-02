//! The feed: frames for one client, full or delta, YAML or JSON.
//!
//! A frame's header: `v` (the schema), `seq` (the tick it shows: a reader that skipped frames sees the gap), `base`
//! (in a delta: the `seq` of the frame it is a change from, which is always the last frame this client was given),
//! `t` (the match clock, s), `kind` (`full` / `delta`), `ack` (the answer to the last action, once). Then the
//! seat's content ([`crate::perception`]); a delta carries only the keys whose printed value changed (a change below a
//! key's resolution is no change) and a `gone` list of dotted paths that left (`panel.ralt_ft`, `view.pad-16`).
//!
//! **The newest frame wins.** The session takes a [`Snapshot`] every tick; a client's writer, when it may send (its
//! rate, and its socket free), takes the newest snapshot and composes the frame against what that client was last
//! given. Snapshots it never took are simply never sent: a slow reader never falls behind a queue, and since every
//! delta is against the last frame delivered, skipping costs it nothing but the skipped ticks (the gap in `seq`).
//! Cues (sounds) are carried by tick, so a frame gives every cue since the client's last frame.

use crate::perception::Perceiver;
use crate::session::Session;
use crate::yaml::{Node, to_json, to_yaml};

/// The schema's version.
pub const SCHEMA: i64 = 0;

/// The seat's state at one tick, as the filter gives it.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub tick: u64,
    pub t: f64,
    pub content: Node,
    /// the cues of the last seconds, by tick
    pub cues: Vec<(u64, &'static str)>,
}

/// Take the snapshot now.
pub fn snapshot(s: &mut Session, p: &mut Perceiver) -> Snapshot {
    let content = Node::Map(p.observe(s).into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    Snapshot { tick: s.tick, t: s.t(), content, cues: s.cues.clone() }
}

/// One client's feed state.
#[derive(Clone, Debug)]
pub struct Feed {
    /// what this client was last given (the merged content), and its tick
    pub last: Option<(u64, Node)>,
    pub last_full_t: f64,
    /// a full frame at least this often (s of match clock)
    pub full_every_s: f64,
    pub force_full: bool,
    /// the answer to the last action, for the next frame
    pub ack: Option<Node>,
    pub json: bool,
    /// frames and bytes given, full and delta
    pub sent: [u64; 2],
    pub bytes: [u64; 2],
}

impl Default for Feed {
    fn default() -> Self {
        Feed::new(3.0)
    }
}

impl Feed {
    pub fn new(full_every_s: f64) -> Feed {
        Feed {
            last: None,
            last_full_t: f64::NEG_INFINITY,
            full_every_s,
            force_full: false,
            ack: None,
            json: false,
            sent: [0; 2],
            bytes: [0; 2],
        }
    }

    /// The answer to an action (`seq` the frame it named; `err` why it was refused).
    pub fn acknowledge(&mut self, seq: Option<u64>, err: Option<String>) {
        let mut kv = vec![("ok", Node::Bool(err.is_none()))];
        if let Some(s) = seq {
            kv.insert(0, ("seq", Node::int(s as i64)));
        }
        if let Some(e) = err {
            kv.push(("err", Node::str(e)));
        }
        self.ack = Some(Node::map(kv));
    }

    /// The frame for this snapshot (YAML document, or one line of JSON), and whether it is full.
    pub fn compose(&mut self, snap: &Snapshot) -> (String, bool) {
        let base = self.last.as_ref().map(|l| l.0);
        let full = self.force_full || base.is_none() || snap.t - self.last_full_t >= self.full_every_s - 1e-9;
        let mut content = snap.content.clone();
        // the cues since this client's last frame
        let cues: Vec<Node> =
            snap.cues.iter().filter(|(t, _)| base.is_none_or(|b| *t > b)).map(|(_, c)| Node::str(*c)).collect();
        if let Some(sound) = content.get_mut("sound").filter(|_| !cues.is_empty()) {
            sound.set("cues", Node::List(cues));
        }
        let mut doc = vec![("v".to_string(), Node::int(SCHEMA)), ("seq".to_string(), Node::int(snap.tick as i64))];
        if !full {
            doc.push(("base".to_string(), Node::int(base.unwrap() as i64)));
        }
        doc.push(("t".to_string(), Node::num(snap.t, 3)));
        doc.push(("kind".to_string(), Node::str(if full { "full" } else { "delta" })));
        if let Some(a) = self.ack.take() {
            doc.push(("ack".to_string(), a));
        }
        if full {
            if let Node::Map(kv) = &content {
                doc.extend(kv.iter().cloned());
            }
            self.last_full_t = snap.t;
            self.force_full = false;
        } else {
            let prev = &self.last.as_ref().unwrap().1;
            let mut gone = Vec::new();
            if let Some(Node::Map(kv)) = diff(prev, &content, "", &mut gone) {
                doc.extend(kv);
            }
            if !gone.is_empty() {
                doc.push(("gone".to_string(), Node::List(gone.into_iter().map(Node::Str).collect())));
            }
        }
        self.last = Some((snap.tick, content));
        let node = Node::Map(doc);
        let text = if self.json {
            let mut s = serde_json::to_string(&to_json(&node)).unwrap_or_default();
            s.push('\n');
            s
        } else {
            to_yaml(&node)
        };
        let k = if full { 0 } else { 1 };
        self.sent[k] += 1;
        self.bytes[k] += text.len() as u64;
        (text, full)
    }
}

/// A list of maps that all carry an `id` is keyed by it.
fn keyed(l: &[Node]) -> bool {
    l.iter().all(|x| x.get("id").and_then(Node::as_str).is_some())
}

/// What changed from `prev` to `cur` (None: nothing), and the paths that went.
pub fn diff(prev: &Node, cur: &Node, path: &str, gone: &mut Vec<String>) -> Option<Node> {
    let join = |k: &str| if path.is_empty() { k.to_string() } else { format!("{path}.{k}") };
    match (prev, cur) {
        (Node::Map(a), Node::Map(b)) => {
            let mut out = Vec::new();
            for (k, v) in b {
                match a.iter().find(|(ka, _)| ka == k) {
                    None => out.push((k.clone(), v.clone())),
                    Some((_, pv)) => {
                        if let Some(d) = diff(pv, v, &join(k), gone) {
                            out.push((k.clone(), d));
                        }
                    }
                }
            }
            for (k, _) in a {
                if !b.iter().any(|(kb, _)| kb == k) {
                    gone.push(join(k));
                }
            }
            if out.is_empty() { None } else { Some(Node::Map(out)) }
        }
        (Node::List(a), Node::List(b)) if !b.is_empty() && keyed(a) && keyed(b) => {
            let id = |x: &Node| x.get("id").and_then(Node::as_str).unwrap_or("").to_string();
            let mut out = Vec::new();
            for it in b {
                let i = id(it);
                if !a.iter().any(|p| id(p) == i && p.same(it)) {
                    out.push(it.clone());
                }
            }
            for p in a {
                let i = id(p);
                if !b.iter().any(|x| id(x) == i) {
                    gone.push(join(&i));
                }
            }
            if out.is_empty() { None } else { Some(Node::List(out)) }
        }
        (Node::List(a), Node::List(b)) if b.is_empty() && keyed(a) => {
            for p in a {
                gone.push(join(p.get("id").and_then(Node::as_str).unwrap_or("")));
            }
            None
        }
        _ => {
            if prev.same(cur) {
                None
            } else {
                Some(cur.clone())
            }
        }
    }
}

/// A reader's side: fold a frame into what it knows (a full frame replaces it; a delta merges, keyed lists by `id`,
/// and `gone` removes). Answers false when a delta's `base` is not the frame the reader last folded in (it then
/// should ask for `resync`).
pub fn fold(state: &mut Option<Node>, frame: &Node) -> bool {
    let kind = frame.get("kind").and_then(Node::as_str).unwrap_or("full");
    if kind == "full" || state.is_none() {
        if kind != "full" {
            return false;
        }
        *state = Some(frame.clone());
        return true;
    }
    let st = state.as_mut().unwrap();
    let base = frame.get("base").and_then(Node::as_f64);
    if base != st.get("seq").and_then(Node::as_f64) {
        return false;
    }
    merge(st, frame);
    if let Some(g) = frame.get("gone").and_then(Node::as_list) {
        for p in g.iter().filter_map(Node::as_str) {
            remove_path(st, p);
        }
    }
    st.remove("gone");
    st.remove("base");
    if frame.get("ack").is_none() {
        st.remove("ack");
    }
    true
}

fn merge(dst: &mut Node, src: &Node) {
    match (dst, src) {
        (d @ Node::Map(_), Node::Map(s)) => {
            for (k, v) in s {
                match d.get_mut(k) {
                    Some(dv @ Node::Map(_)) if matches!(v, Node::Map(_)) => merge(dv, v),
                    Some(Node::List(dl)) if matches!(v, Node::List(l) if !l.is_empty() && keyed(l)) && keyed(dl) => {
                        for it in v.as_list().unwrap() {
                            let i = it.get("id");
                            match dl.iter_mut().find(|x| x.get("id") == i) {
                                Some(x) => *x = it.clone(),
                                None => dl.push(it.clone()),
                            }
                        }
                    }
                    _ => d.set(k, v.clone()),
                }
            }
        }
        (d, s) => *d = s.clone(),
    }
}

fn remove_path(n: &mut Node, p: &str) {
    match p.split_once('.') {
        None => {
            n.remove(p);
        }
        Some((head, rest)) => match n.get_mut(head) {
            Some(Node::List(l)) => l.retain(|x| x.get("id").and_then(Node::as_str) != Some(rest)),
            Some(c) => remove_path(c, rest),
            None => {}
        },
    }
}
