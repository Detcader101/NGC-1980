//! game/js/units/wheeled/wheelinput.js: a racing wheel and pedals through the Gamepad API's view of them (pedals
//! found from their rest values, the user's axis override, paddles and buttons as edges). Engine-free: the host hands
//! in the pads it sees each frame as [`Pad`]s.
//!
//! `WHEEL_ID` is a regular expression in the JS; the workspace has no regex crate, so [`wheel_id`] is the same
//! pattern written out (case-insensitive ASCII, `\b` as JS's word boundary).

/// One pad as `navigator.getGamepads()` reports it. `uid` stands for the JS object's identity (the reader re-learns
/// when the pad object changes).
#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    pub uid: u64,
    pub id: String,
    /// `p.connected !== false`
    pub connected: bool,
    pub axes: Vec<f64>,
    pub buttons: Vec<bool>,
}

/// An axis assignment `{ i, inv }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    /// the axis number (a JS number: an override can name 1e23)
    pub i: f64,
    pub inv: bool,
}

/// `{ steer, gas, brake, clutch }`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisMap {
    pub steer: Option<Axis>,
    pub gas: Option<Axis>,
    pub brake: Option<Axis>,
    pub clutch: Option<Axis>,
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}
fn boundary_before(s: &[u8], i: usize) -> bool {
    // \b before position i where s[i] is a word character
    i == 0 || !is_word(s[i - 1])
}
fn boundary_after(s: &[u8], i: usize) -> bool {
    // \b at position i (just after a word character)
    i >= s.len() || !is_word(s[i])
}
fn find_all(s: &[u8], pat: &[u8]) -> impl Iterator<Item = usize> {
    let n = pat.len();
    let pat = pat.to_vec();
    let s = s.to_vec();
    (0..=s.len().saturating_sub(n)).filter(move |&i| s.len() >= n && s[i..i + n] == pat[..])
}

/// wheelinput.js `WHEEL_ID.test(id)`:
/// `/wheel|racing|driving force|g2[79]\b|g9[02][03]\b|g923|\bt150\b|\bt300|\btmx\b|\bt248|\bt-?gt\b|t500|fanatec|csl\b|moza|simucube|ferrari.*(458|599)/i`
pub fn wheel_id(id: &str) -> bool {
    let low: Vec<u8> = id.bytes().map(|c| c.to_ascii_lowercase()).collect();
    let s = &low[..];
    let has = |p: &str| find_all(s, p.as_bytes()).next().is_some();
    if ["wheel", "racing", "driving force", "g923", "t500", "fanatec", "moza", "simucube"].iter().any(|p| has(p)) {
        return true;
    }
    for i in find_all(s, b"g2") {
        if i + 2 < s.len() && (s[i + 2] == b'7' || s[i + 2] == b'9') && boundary_after(s, i + 3) {
            return true;
        }
    }
    for i in find_all(s, b"g9") {
        if i + 3 < s.len()
            && (s[i + 2] == b'0' || s[i + 2] == b'2')
            && (s[i + 3] == b'0' || s[i + 3] == b'3')
            && boundary_after(s, i + 4)
        {
            return true;
        }
    }
    let bounded = |p: &str, after: bool| {
        find_all(s, p.as_bytes()).any(|i| boundary_before(s, i) && (!after || boundary_after(s, i + p.len())))
    };
    if bounded("t150", true)
        || bounded("t300", false)
        || bounded("tmx", true)
        || bounded("t248", false)
        || bounded("tgt", true)
        || bounded("t-gt", true)
    {
        return true;
    }
    if find_all(s, b"csl").any(|i| boundary_after(s, i + 3)) {
        return true;
    }
    // ferrari.*(458|599): `.` stops at a line terminator
    for i in find_all(s, b"ferrari") {
        let rest = &id[i + 7..];
        let line = rest.split(['\n', '\r', '\u{2028}', '\u{2029}']).next().unwrap_or("");
        if line.contains("458") || line.contains("599") {
            return true;
        }
    }
    false
}

/// JS `String.prototype.trim` (white space and line terminators, the BOM included).
fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// JS `parseInt(s, 10)`: leading white space, a sign, the digits up to the first non-digit; NaN without digits.
fn parse_int10(s: &str) -> f64 {
    let s = js_trim(s);
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return f64::NAN;
    }
    let v: f64 = digits.parse().unwrap_or(f64::INFINITY);
    if neg { -v } else { v }
}

/// wheelinput.js `parseAxes(s)`: "steer,gas,brake[,clutch]" (a leading '!' inverts an axis); None for anything
/// that is not a string of at least three entries.
pub fn parse_axes(s: Option<&str>) -> Option<AxisMap> {
    let s = s?;
    if s.is_empty() {
        return None;
    }
    let out: Vec<Option<Axis>> = s
        .split(',')
        .map(|t| {
            let t = js_trim(t);
            let inv = t.starts_with('!');
            let n = parse_int10(if inv { &t[1..] } else { t });
            if n.is_finite() && n >= 0.0 { Some(Axis { i: n, inv }) } else { None }
        })
        .collect();
    if out.len() >= 3 {
        Some(AxisMap { steer: out[0], gas: out[1], brake: out[2], clutch: out.get(3).copied().flatten() })
    } else {
        None
    }
}

/// What `read()` returns for a wheel.
#[derive(Clone, Debug, PartialEq)]
pub struct WheelRead {
    pub id: String,
    pub steer: f64,
    pub gas: f64,
    pub brake: f64,
    pub clutch: f64,
    pub up: bool,
    pub down: bool,
    pub horn: bool,
    pub engine: bool,
    pub view: bool,
    pub handbrake: bool,
    pub seat_next: bool,
    pub seat_prev: bool,
}

/// `store.get(key)`: Ok(None) = nothing stored, Err = the store threw.
pub type Store = Box<dyn Fn(&str) -> Result<Option<String>, ()>>;

/// `createWheelInput({ store })`. `store` answers `store.get('tz_wheel_axes')` (None = no store or no value; an
/// `Err` stands for a store that throws).
pub struct WheelInput {
    pub store: Option<Store>,
    /// the pad object learnt (its uid)
    pub pad: Option<u64>,
    pub rest: Vec<f64>,
    pub moved: Vec<bool>,
    pub prev_b: Vec<bool>,
    pub map: Option<AxisMap>,
    pub id: String,
}

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}

impl WheelInput {
    pub fn new(store: Option<Store>) -> WheelInput {
        WheelInput {
            store,
            pad: None,
            rest: Vec::new(),
            moved: Vec::new(),
            prev_b: Vec::new(),
            map: None,
            id: String::new(),
        }
    }

    fn pick(pads: &[Option<Pad>]) -> Option<&Pad> {
        pads.iter().flatten().find(|p| p.connected && wheel_id(&p.id) && p.axes.len() >= 2)
    }

    fn learn(&mut self, p: &Pad) {
        self.id = p.id.clone();
        self.rest = p.axes.clone();
        self.moved = vec![false; p.axes.len()];
        self.prev_b = Vec::new();
        let user = match &self.store {
            Some(get) => match get("tz_wheel_axes") {
                Ok(v) => parse_axes(v.as_deref()),
                Err(()) => None,
            },
            None => None,
        };
        if let Some(u) = user {
            self.map = Some(u);
            return;
        }
        let mut pedals = Vec::new();
        for i in 1..p.axes.len() {
            if p.axes[i].abs() > 0.9 && p.axes[i].abs() < 1.05 {
                pedals.push(Axis { i: i as f64, inv: false });
            }
        }
        self.map = Some(AxisMap {
            steer: Some(Axis { i: 0.0, inv: false }),
            gas: pedals.first().copied(),
            brake: pedals.get(1).copied(),
            clutch: pedals.get(2).copied(),
        });
    }

    fn pedal(&mut self, p: &Pad, a: Option<Axis>) -> f64 {
        let Some(a) = a else { return 0.0 };
        if a.i >= p.axes.len() as f64 {
            return 0.0;
        }
        let ai = a.i as usize;
        let v = p.axes[ai];
        let r = self.rest.get(ai).copied().unwrap_or(f64::NAN);
        if !self.moved.get(ai).copied().unwrap_or(false) {
            if (v - r).abs() > 0.05 {
                if self.moved.len() <= ai {
                    self.moved.resize(ai + 1, false);
                }
                self.moved[ai] = true;
            } else {
                return 0.0;
            }
        }
        let rest = if r.abs() > 0.5 {
            ngc_core::jsmath::sign(r)
        } else if a.inv {
            -1.0
        } else {
            1.0
        };
        clamp((v - rest).abs() / 2.0, 0.0, 1.0)
    }

    /// `W.read(pads)`: None when no wheel is plugged in (the gamepad path drives).
    pub fn read(&mut self, pads: &[Option<Pad>]) -> Option<WheelRead> {
        let Some(p) = Self::pick(pads).cloned() else {
            self.pad = None;
            return None;
        };
        if self.pad != Some(p.uid) || self.id != p.id || self.map.is_none() {
            self.pad = Some(p.uid);
            self.learn(&p);
        }
        let m = self.map.unwrap();
        let b = |i: usize| p.buttons.get(i).copied().unwrap_or(false);
        let prev = self.prev_b.clone();
        let edge = |i: usize| b(i) && !prev.get(i).copied().unwrap_or(false);
        let mut steer = match m.steer {
            Some(s) if s.i < p.axes.len() as f64 => p.axes[s.i as usize],
            _ => 0.0,
        };
        if m.steer.is_some_and(|s| s.inv) {
            steer = -steer;
        }
        let gas = self.pedal(&p, m.gas);
        let brake = self.pedal(&p, m.brake);
        let clutch = self.pedal(&p, m.clutch);
        let r = WheelRead {
            id: p.id.clone(),
            steer: if steer.abs() < 0.01 { 0.0 } else { clamp(steer, -1.0, 1.0) },
            gas,
            brake,
            clutch,
            up: edge(4),
            down: edge(5),
            horn: b(0),
            engine: edge(1),
            view: edge(2),
            handbrake: b(3),
            seat_next: edge(6),
            seat_prev: edge(7),
        };
        let n = p.buttons.len().min(24);
        if self.prev_b.len() < n {
            self.prev_b.resize(n, false);
        }
        for i in 0..n {
            self.prev_b[i] = b(i);
        }
        Some(r)
    }
}
