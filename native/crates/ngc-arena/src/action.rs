//! The action intake: one YAML (or JSON-as-flow) document per action, read strictly.
//!
//! ```yaml
//! seq: 1841                 # the frame this answers
//! set: {cyclic: [0.00, -0.06], collective: 0.52, pedal: 0.02}   # axes hold their value until set again
//! press: [sas_on]
//! head: {yaw_deg: 20, pitch_deg: -10}
//! ```
//!
//! Keys: `seq` (the frame answered: the server measures the delay from it), `set` (`cyclic` [x + right, y + aft] each
//! -1..1, `collective` 0..1, `pedal` -1..1 + right), `press` (buttons, see [`Press`]), `head` (`yaw_deg` + right,
//! `pitch_deg` + up, in the airframe; clamped to the seat's limits), `resync` (true: the next frame is full),
//! `rate_hz` (the frames a second this client wants, 1..360). An unknown key, a value of the wrong kind or out of
//! range refuses the whole action (nothing of it is applied) and the next frame's `ack` says why.

use crate::yaml::{Node, parse};

/// A button: the functions the program binds for the UH-1H that E0 can use (binds.rs). Each is a press, as a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// H: the stability assist, toggled
    Sas,
    /// the stability assist on / off (the program's pair beside the toggle)
    SasOn,
    SasOff,
    /// the FORCE TRIM switch
    Trim,
    /// I: the engine (the one-key start, or the fuel cut)
    Engine,
    /// U: the hydraulic boost
    Hyd,
    /// O: the fire extinguisher
    FireExt,
    /// N: the landing light
    Light,
}

impl Press {
    pub const ALL: [(Press, &'static str); 8] = [
        (Press::Sas, "sas"),
        (Press::SasOn, "sas_on"),
        (Press::SasOff, "sas_off"),
        (Press::Trim, "force_trim"),
        (Press::Engine, "engine"),
        (Press::Hyd, "hyd_boost"),
        (Press::FireExt, "fire_ext"),
        (Press::Light, "landing_light"),
    ];
    pub fn name(self) -> &'static str {
        Press::ALL.iter().find(|p| p.0 == self).map_or("?", |p| p.1)
    }
    pub fn from_name(s: &str) -> Option<Press> {
        Press::ALL.iter().find(|p| p.1 == s).map(|p| p.0)
    }
}

/// An action as read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Action {
    pub seq: Option<u64>,
    pub cyclic: Option<[f64; 2]>,
    pub collective: Option<f64>,
    pub pedal: Option<f64>,
    pub press: Vec<Press>,
    pub head_yaw: Option<f64>,
    pub head_pitch: Option<f64>,
    pub resync: bool,
    pub rate_hz: Option<f64>,
}

fn num(n: &Node, what: &str, lo: f64, hi: f64) -> Result<f64, String> {
    let x = n.as_f64().ok_or(format!("{what}: not a number"))?;
    if !(x >= lo && x <= hi) {
        return Err(format!("{what}: {x} is outside {lo}..{hi}"));
    }
    Ok(x)
}

fn keys(n: &Node, what: &str, allowed: &[&str]) -> Result<(), String> {
    let Node::Map(kv) = n else { return Err(format!("{what}: not a map")) };
    for (k, _) in kv {
        if !allowed.contains(&k.as_str()) {
            return Err(format!("{what}: unknown key `{k}`"));
        }
    }
    Ok(())
}

impl Action {
    /// Read one action document. All or nothing.
    pub fn parse(text: &str) -> Result<Action, String> {
        let n = parse(text).map_err(|e| e.to_string())?;
        Action::from_node(&n)
    }

    pub fn from_node(n: &Node) -> Result<Action, String> {
        keys(n, "action", &["seq", "set", "press", "head", "resync", "rate_hz"])?;
        let mut a = Action::default();
        if let Some(s) = n.get("seq") {
            let x = num(s, "seq", 0.0, 9.0e15)?;
            if x.fract() != 0.0 {
                return Err("seq: not a whole number".into());
            }
            a.seq = Some(x as u64);
        }
        if let Some(s) = n.get("set") {
            keys(s, "set", &["cyclic", "collective", "pedal"])?;
            if let Some(c) = s.get("cyclic") {
                let l = c.as_list().ok_or("set.cyclic: not [x, y]")?;
                if l.len() != 2 {
                    return Err("set.cyclic: not [x, y]".into());
                }
                a.cyclic = Some([num(&l[0], "set.cyclic x", -1.0, 1.0)?, num(&l[1], "set.cyclic y", -1.0, 1.0)?]);
            }
            if let Some(c) = s.get("collective") {
                a.collective = Some(num(c, "set.collective", 0.0, 1.0)?);
            }
            if let Some(c) = s.get("pedal") {
                a.pedal = Some(num(c, "set.pedal", -1.0, 1.0)?);
            }
        }
        if let Some(p) = n.get("press") {
            let l = p.as_list().ok_or("press: not a list")?;
            for b in l {
                let name = b.as_str().ok_or("press: an item is not a name")?;
                a.press.push(Press::from_name(name).ok_or(format!("press: unknown button `{name}`"))?);
            }
        }
        if let Some(h) = n.get("head") {
            keys(h, "head", &["yaw_deg", "pitch_deg"])?;
            if let Some(y) = h.get("yaw_deg") {
                a.head_yaw = Some(num(y, "head.yaw_deg", -180.0, 180.0)?);
            }
            if let Some(p) = h.get("pitch_deg") {
                a.head_pitch = Some(num(p, "head.pitch_deg", -90.0, 90.0)?);
            }
        }
        if let Some(r) = n.get("resync") {
            a.resync = r.as_bool().ok_or("resync: not true / false")?;
        }
        if let Some(r) = n.get("rate_hz") {
            a.rate_hz = Some(num(r, "rate_hz", 1.0, 360.0)?);
        }
        Ok(a)
    }

    /// The action as one line of flow YAML, every number in the shortest form that reads back to the same double (the
    /// record replays it bit for bit).
    pub fn to_yaml_line(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if let Some(s) = self.seq {
            parts.push(format!("seq: {s}"));
        }
        let mut set: Vec<String> = Vec::new();
        if let Some([x, y]) = self.cyclic {
            set.push(format!("cyclic: [{x}, {y}]"));
        }
        if let Some(c) = self.collective {
            set.push(format!("collective: {c}"));
        }
        if let Some(p) = self.pedal {
            set.push(format!("pedal: {p}"));
        }
        if !set.is_empty() {
            parts.push(format!("set: {{{}}}", set.join(", ")));
        }
        if !self.press.is_empty() {
            let p: Vec<&str> = self.press.iter().map(|p| p.name()).collect();
            parts.push(format!("press: [{}]", p.join(", ")));
        }
        let mut head: Vec<String> = Vec::new();
        if let Some(y) = self.head_yaw {
            head.push(format!("yaw_deg: {y}"));
        }
        if let Some(p) = self.head_pitch {
            head.push(format!("pitch_deg: {p}"));
        }
        if !head.is_empty() {
            parts.push(format!("head: {{{}}}", head.join(", ")));
        }
        if self.resync {
            parts.push("resync: true".into());
        }
        if let Some(r) = self.rate_hz {
            parts.push(format!("rate_hz: {r}"));
        }
        format!("{{{}}}", parts.join(", "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_example_and_round_trips() {
        let a = Action::parse(
            "seq: 1841\nset: {cyclic: [0.00, -0.06], collective: 0.52, pedal: 0.02}\npress: [sas_on]\n\
             head: {yaw_deg: 20, pitch_deg: -10}\n",
        )
        .unwrap();
        assert_eq!(a.seq, Some(1841));
        assert_eq!(a.cyclic, Some([0.0, -0.06]));
        assert_eq!(a.press, vec![Press::SasOn]);
        let b = Action::parse(&a.to_yaml_line()).unwrap();
        assert_eq!(a, b);
        let c = Action { collective: Some(0.1 + 0.2), cyclic: Some([1e-7, -0.333_333_333_333_333_3]), ..a };
        assert_eq!(Action::parse(&c.to_yaml_line()).unwrap(), c);
    }

    #[test]
    fn refuses_strictly() {
        for (t, why) in [
            ("set: {collective: 1.2}\n", "outside"),
            ("set: {cyclic: [0.1]}\n", "[x, y]"),
            ("set: {throttle: 1}\n", "unknown key"),
            ("fire: true\n", "unknown key"),
            ("press: [rockets]\n", "unknown button"),
            ("head: {yaw_deg: 400}\n", "outside"),
            ("seq: 1.5\n", "whole"),
            ("set: {pedal: left}\n", "not a number"),
        ] {
            let e = Action::parse(t).unwrap_err();
            assert!(e.contains(why), "{t}: {e}");
        }
    }
}
