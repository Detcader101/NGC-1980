//! The stick, throttle and pedals: hotas.js's `createControls().poll()` with its default bindings, on the devices
//! Windows reports.
//!
//! - **Reading.** Windows.Gaming.Input's raw game controllers, polled on a thread of this module's own: every axis,
//!   every button and the hat of every device, as absolute values each time. (The engine's gamepad layer is not
//!   used for this: it keeps six named axes per device and reports an axis only once it has moved, so a throttle
//!   resting at 60 % would read as nothing.) Axes arrive as 0..1 and are handed on as -1..1, the browser's range.
//! - **Mapping.** TRANSCRIBED from game/js/hotas.js, not golden-tested: `classify` (which device is the stick,
//!   which the pedals), the default bindings (`defAxis`, `DEF_BTN.stick`), `centred` / `throttleVal` / `brakeVal`
//!   and the part of `poll` that fills `CTL.state`. The wiggle-to-bind wizard, stored bindings, the standard-mapped
//!   gamepad and the countermeasures rocker are not here. It belongs in an engine-free crate with goldens
//!   (tools/hotas-selftest.mjs is the JS's own test).
//! - **Axis numbers.** The JS defaults are Chrome's: X 0, Y 1, Z 2, Rx 3, Ry 4, Rz 5, slider 6. Windows.Gaming.Input
//!   lists only the axes a device has. Roll, pitch and throttle (0, 1, 2) and the pedals (2, 1, 0) are the same
//!   either way; the stick's twist (Chrome's 5) is taken as the device's fourth axis when it reports fewer than six.
//!   That guess is logged with the device at start; the pedals override the twist whenever they are plugged in.

use bevy::prelude::*;
use ngc_air::heli::{Actions, HotasState, Pressed};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// One device as the browser's Gamepad API would show it to hotas.js.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pad {
    pub name: String,
    pub vid: u16,
    pub pid: u16,
    /// -1..1
    pub axes: Vec<f64>,
    pub buttons: Vec<bool>,
    /// the first hat: x right, y up, each -1 / 0 / 1
    pub hat: [f64; 2],
    /// False while every axis still reads Windows' empty value (0 of 0..1): the device has not sent a report yet,
    /// or the window is not in front. Its axes then mean nothing (as -1..1 they would be full left, full forward
    /// and full throttle).
    pub reported: bool,
}

#[cfg(windows)]
mod wgi {
    use super::Pad;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    use windows::Foundation::EventHandler;
    use windows::Gaming::Input::{GameControllerSwitchPosition as Pos, RawGameController};

    fn hat(p: Pos) -> [f64; 2] {
        match p {
            Pos::Up => [0.0, 1.0],
            Pos::UpRight => [1.0, 1.0],
            Pos::Right => [1.0, 0.0],
            Pos::DownRight => [1.0, -1.0],
            Pos::Down => [0.0, -1.0],
            Pos::DownLeft => [-1.0, -1.0],
            Pos::Left => [-1.0, 0.0],
            Pos::UpLeft => [-1.0, 1.0],
            _ => [0.0, 0.0],
        }
    }

    /// Reads every raw controller about 250 times a second into `shared`, for as long as the program runs.
    pub fn start(shared: Arc<Mutex<Vec<Pad>>>) {
        let spawned = std::thread::Builder::new().name("hotas".into()).spawn(move || {
            // asking to be told about new controllers is what makes Windows start listing them
            let handler = EventHandler::<RawGameController>::new(|_, _| Ok(()));
            let _token = RawGameController::RawGameControllerAdded(&handler);
            let (mut buttons, mut switches, mut axes) = (Vec::new(), Vec::new(), Vec::new());
            loop {
                let mut pads = Vec::new();
                if let Ok(list) = RawGameController::RawGameControllers() {
                    for i in 0..list.Size().unwrap_or(0) {
                        let Ok(c) = list.GetAt(i) else { continue };
                        let count = |n: windows::core::Result<i32>| n.unwrap_or(0).max(0) as usize;
                        buttons.clear();
                        buttons.resize(count(c.ButtonCount()), false);
                        switches.clear();
                        switches.resize(count(c.SwitchCount()), Pos::default());
                        axes.clear();
                        axes.resize(count(c.AxisCount()), 0.0f64);
                        if c.GetCurrentReading(&mut buttons, &mut switches, &mut axes).is_err() {
                            continue;
                        }
                        pads.push(Pad {
                            reported: axes.iter().any(|v| *v != 0.0),
                            name: c.DisplayName().map(|s| s.to_string()).unwrap_or_default(),
                            vid: c.HardwareVendorId().unwrap_or(0),
                            pid: c.HardwareProductId().unwrap_or(0),
                            axes: axes.iter().map(|v| v * 2.0 - 1.0).collect(),
                            buttons: buttons.clone(),
                            hat: switches.first().map_or([0.0, 0.0], |&p| hat(p)),
                        });
                    }
                }
                if let Ok(mut s) = shared.lock() {
                    *s = pads;
                }
                std::thread::sleep(Duration::from_millis(4));
            }
        });
        if let Err(e) = spawned {
            bevy::log::warn!("controls: the reading thread did not start ({e}): keyboard only");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Hotas4,
    Stick,
    Pedals,
    /// A console-style pad (two thumb sticks and triggers): not a flight stick. Read as one, its left trigger became
    /// the throttle at half and a resting axis full left pedal (seen 2026-11-17 with an Xbox 360 pad left plugged
    /// in: the Huey would have lifted and spun by herself). It is left alone until it has a mapping of its own.
    Gamepad,
}

/// Whether a device is a console-style pad by its maker's ids or its name (hotas.js has no such test: a native
/// departure; a real stick or throttle never carries these names).
fn is_gamepad(p: &Pad) -> bool {
    let name = p.name.to_ascii_lowercase();
    // Microsoft's Xbox pads and Sony's DualShock / DualSense
    let by_id = (p.vid == 0x045e
        && matches!(p.pid, 0x028e | 0x028f | 0x02d1 | 0x02dd | 0x02e3 | 0x02ea | 0x02fd | 0x0b00 | 0x0b12 | 0x0b13))
        || (p.vid == 0x054c && matches!(p.pid, 0x05c4 | 0x09cc | 0x0ce6 | 0x0df2));
    by_id
        || ["xbox", "x-box", "xinput", "dualshock", "dualsense", "wireless controller", "gamepad", "pro controller"]
            .iter()
            .any(|k| name.contains(k))
}

/// hotas.js `dz(v, d)`
fn dz(v: f64, d: f64) -> f64 {
    if v.abs() < d { 0.0 } else { v.signum() * ((v.abs() - d) / (1.0 - d)).min(1.0) }
}
/// hotas.js `readFn`'s guard: a number in the Gamepad API's range
fn raw(pad: &Pad, axis: Option<usize>) -> Option<f64> {
    if !pad.reported {
        return None;
    }
    let v = *pad.axes.get(axis?)?;
    (v.is_finite() && v.abs() <= 1.05).then_some(v)
}
/// `centred(raw, { dz })` with the default centre and ends
fn centred(v: f64, d: f64) -> f64 {
    dz(v.clamp(-1.0, 1.0), d)
}
/// `throttleVal(raw, { min: 1, max: -1 })`: the lever's rear stop is +1
fn throttle_val(v: f64) -> f64 {
    let t = ((v - 1.0) / -2.0).clamp(0.0, 1.0);
    if t < 0.01 {
        0.0
    } else if t > 0.99 {
        1.0
    } else {
        t
    }
}

/// One scripted input of a picture run (`--hotas`): from frame `from` to frame `to` (inclusive) the virtual HOTAS
/// holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Virt {
    /// the hat at x (right), y (up)
    Hat(f64, f64),
    /// a button held (numbered from 0, hotas.js's `DEF_BTN.stick` order)
    Btn(usize),
    /// an axis (0 roll, 1 pitch, 2 throttle, 3 twist; -1..1 as the browser reads it) set to a value
    Axis(usize, f64),
    /// an axis swept linearly from one value to another over the span
    Sweep(usize, f64, f64),
}

/// `--hotas from[-to]:what,...` with `what` one of `hat=x/y`, `btn=n`, `axis=n/v`, `sweep=n/v0/v1`.
pub fn parse_script(spec: &str) -> Vec<(u32, u32, Virt)> {
    let mut out = Vec::new();
    for part in spec.split(',').filter(|p| !p.trim().is_empty()) {
        let parsed = (|| {
            let (span, what) = part.trim().split_once(':')?;
            let (a, b) = match span.split_once('-') {
                Some((a, b)) => (a.parse().ok()?, b.parse().ok()?),
                None => {
                    let a: u32 = span.parse().ok()?;
                    (a, a + 1)
                }
            };
            let (kind, args) = what.split_once('=')?;
            let v: Vec<f64> = args.split('/').filter_map(|s| s.trim().parse().ok()).collect();
            let virt = match (kind, v.as_slice()) {
                ("hat", [x, y]) => Virt::Hat(*x, *y),
                ("btn", [n]) => Virt::Btn(*n as usize),
                ("axis", [n, x]) => Virt::Axis(*n as usize, *x),
                ("sweep", [n, x0, x1]) => Virt::Sweep(*n as usize, *x0, *x1),
                _ => return None,
            };
            Some((a, b, virt))
        })();
        match parsed {
            Some(p) => out.push(p),
            None => eprintln!("ngc1980: --hotas: not from[-to]:hat=x/y | btn=n | axis=n/v | sweep=n/v0/v1: {part}"),
        }
    }
    out
}

/// The virtual HOTAS of a picture run: a Thrustmaster T.Flight HOTAS 4 as Windows lists it (five axes, fourteen
/// buttons, a hat), its stick centred and its throttle at the rear stop, with the script's inputs on top. While a
/// script is given it is the only device read (a hand on the real stick cannot spoil the check).
fn virtual_pad(script: &[(u32, u32, Virt)], frame: u32) -> Pad {
    let mut p = Pad {
        name: "VIRTUAL HOTAS (--hotas)".into(),
        vid: 0x044f,
        pid: 0xb67c,
        axes: vec![0.0, 0.0, 1.0, 0.0, 0.0],
        buttons: vec![false; 14],
        hat: [0.0; 2],
        reported: true,
    };
    for &(a, b, v) in script {
        if frame < a || frame > b {
            continue;
        }
        match v {
            Virt::Hat(x, y) => p.hat = [x, y],
            Virt::Btn(n) if n < p.buttons.len() => p.buttons[n] = true,
            Virt::Axis(n, x) if n < p.axes.len() => p.axes[n] = x,
            Virt::Sweep(n, x0, x1) if n < p.axes.len() => {
                let k = (frame - a) as f64 / (b - a).max(1) as f64;
                p.axes[n] = x0 + (x1 - x0) * k;
            }
            _ => {}
        }
    }
    p
}

/// What a scripted input is, in words (the report's lines).
pub fn describe(v: Virt) -> String {
    match v {
        Virt::Hat(x, y) => format!(
            "hat {}",
            match (x as i32, y as i32) {
                (0, 1) => "up".to_string(),
                (0, -1) => "down".to_string(),
                (1, 0) => "right".to_string(),
                (-1, 0) => "left".to_string(),
                (x, y) => format!("x {x} y {y}"),
            }
        ),
        Virt::Btn(n) => format!("button {n} held"),
        Virt::Axis(n, x) => format!("axis {n} at {x:+.2}"),
        Virt::Sweep(n, a, b) => format!("axis {n} swept {a:+.2} to {b:+.2}"),
    }
}

/// The controls: the devices and what hotas.js keeps between polls.
#[derive(Resource)]
pub struct Hotas {
    /// `--hotas`: the scripted inputs (empty: the real devices) and the frame they are counted in (`tick`)
    pub script: Vec<(u32, u32, Virt)>,
    pub frame: u32,
    /// The bindings (binds.rs, set each frame): each of hotas.js's fourteen slots' button, and each axis's device
    /// axis (`None`: the default) and whether it is inverted (roll, pitch, throttle, twist, rudder, toe brakes).
    pub slots: [usize; 14],
    pub axis_map: [(Option<usize>, bool); 7],
    /// each centred axis's dead zone and curve (binds.rs; the curve: 0 linear, 1 cubic at the centre): roll, pitch,
    /// twist, rudder (the throttle and the toe brakes keep hotas.js's ends)
    pub shape: [(f64, f64); 7],
    /// what the last poll saw: every device, and the stick's buttons (for the bindings screen)
    pub pads: Vec<Pad>,
    pub stick: Option<usize>,
    pub pedals: Option<usize>,
    pub stick_buttons: Vec<bool>,
    shared: Arc<Mutex<Vec<Pad>>>,
    /// toe brakes: the released end of each axis, learned at first sight (`rest[k]`)
    rest: HashMap<(usize, usize), f64>,
    prev_held: [bool; 14],
    /// the devices last announced
    known: Vec<(String, u16, u16, usize, usize)>,
    /// whether each has sent a first report (for the log)
    live: Vec<bool>,
    /// per device: each axis's lowest and highest value so far and each button ever pressed; written to
    /// `controls-seen.txt` beside the program so that a mapping can be checked after a flight
    seen: Vec<(Vec<[f64; 2]>, Vec<bool>)>,
    seen_dirty: bool,
    seen_written: Option<std::time::Instant>,
    /// for the HUD: what is plugged in and what it reads
    pub monitor: String,
    /// the toe brakes, 0..1 (hotas.js `S.brakeL`, `S.brakeR`; the Huey has none: for the jets)
    pub brakes: [f64; 2],
}

impl Default for Hotas {
    fn default() -> Self {
        let shared = Arc::new(Mutex::new(Vec::new()));
        #[cfg(windows)]
        wgi::start(shared.clone());
        Hotas {
            script: Vec::new(),
            frame: 0,
            slots: std::array::from_fn(|i| i),
            shape: crate::binds::SHAPE,
            axis_map: [
                (Some(0), false),
                (Some(1), false),
                (Some(2), false),
                (None, false),
                (Some(2), false),
                (Some(1), false),
                (Some(0), false),
            ],
            pads: Vec::new(),
            stick: None,
            pedals: None,
            stick_buttons: Vec::new(),
            shared,
            rest: HashMap::new(),
            prev_held: [false; 14],
            known: Vec::new(),
            live: Vec::new(),
            seen: Vec::new(),
            seen_dirty: false,
            seen_written: None,
            monitor: String::new(),
            brakes: [0.0; 2],
        }
    }
}

/// hotas.js `classify`: the kind of each device, then which one is the stick and which the pedals.
fn classify(pads: &[Pad]) -> (Vec<Kind>, Option<usize>, Option<usize>) {
    let kinds: Vec<Kind> = pads
        .iter()
        .map(|p| {
            let name = p.name.to_ascii_lowercase();
            if is_gamepad(p) {
                Kind::Gamepad
            } else if p.pid == 0xb67c {
                Kind::Hotas4
            } else if p.pid == 0xb679
                || name.contains("rudder")
                || name.contains("pedal")
                || (p.buttons.is_empty() && (2..=4).contains(&p.axes.len()))
            {
                Kind::Pedals
            } else {
                Kind::Stick
            }
        })
        .collect();
    // several sticks: a known HOTAS wins, then the one with the most axes (the first of equals, as a stable sort)
    let mut stick: Option<usize> = None;
    for (i, k) in kinds.iter().enumerate() {
        if matches!(k, Kind::Pedals | Kind::Gamepad) {
            continue;
        }
        let better = match stick {
            None => true,
            Some(s) => {
                let (a, b) = ((*k == Kind::Hotas4) as u8, (kinds[s] == Kind::Hotas4) as u8);
                a > b || (a == b && pads[i].axes.len() > pads[s].axes.len())
            }
        };
        if better {
            stick = Some(i);
        }
    }
    let pedals = kinds.iter().position(|k| *k == Kind::Pedals);
    (kinds, stick, pedals)
}

/// Chrome's axis number for the stick's twist is 5 (Rz). A device that lists fewer than six axes has no gap for the
/// missing Rx / Ry: its twist is taken as the fourth.
fn twist_axis(pad: &Pad) -> Option<usize> {
    match pad.axes.len() {
        0..=3 => None,
        4 | 5 => Some(3),
        _ => Some(5),
    }
}

impl Hotas {
    /// The controls with a picture run's script (`--hotas`; empty: the real devices).
    pub fn scripted(script: Vec<(u32, u32, Virt)>) -> Hotas {
        Hotas { script, ..Hotas::default() }
    }
    /// Keeps each axis's range and each button pressed, and writes them out every two seconds while they change.
    fn note_seen(&mut self, pads: &[Pad], prim: Option<usize>, ped: Option<usize>) {
        for (p, (axes, buttons)) in pads.iter().zip(self.seen.iter_mut()) {
            if !p.reported {
                continue;
            }
            for (v, range) in p.axes.iter().zip(axes.iter_mut()) {
                if *v < range[0] - 0.01 || *v > range[1] + 0.01 {
                    self.seen_dirty = true;
                }
                *range = [range[0].min(*v), range[1].max(*v)];
            }
            for (b, was) in p.buttons.iter().zip(buttons.iter_mut()) {
                if *b && !*was {
                    *was = true;
                    self.seen_dirty = true;
                }
            }
        }
        let due = self.seen_written.is_none_or(|t| t.elapsed().as_secs_f64() > 2.0);
        if !(self.seen_dirty && due) {
            return;
        }
        self.seen_dirty = false;
        self.seen_written = Some(std::time::Instant::now());
        let mut out =
            String::from("NGC-1980 native: what the controls have reported so far (axis: lowest .. highest, now)\n");
        for (i, (p, (axes, buttons))) in pads.iter().zip(&self.seen).enumerate() {
            let role = if Some(i) == prim {
                "STICK"
            } else if Some(i) == ped {
                "PEDALS"
            } else {
                "not used"
            };
            out += &format!(
                "\n{} [{:04x}:{:04x}] {} axes, {} buttons: {role}\n",
                p.name,
                p.vid,
                p.pid,
                p.axes.len(),
                p.buttons.len()
            );
            for (a, r) in axes.iter().enumerate() {
                if r[0] <= r[1] {
                    let moved = if r[1] - r[0] > 0.3 { "  MOVED" } else { "" };
                    out += &format!("  axis {a}: {:+.2} .. {:+.2}, now {:+.2}{moved}\n", r[0], r[1], p.axes[a]);
                } else {
                    out += &format!("  axis {a}: no report yet\n");
                }
            }
            let pressed: Vec<String> =
                buttons.iter().enumerate().filter(|(_, b)| **b).map(|(k, _)| k.to_string()).collect();
            out += &format!(
                "  buttons pressed (numbered from 0): {}\n  hat now: {:?}\n",
                if pressed.is_empty() { "none".into() } else { pressed.join(" ") },
                p.hat
            );
        }
        if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_path_buf())) {
            let _ = std::fs::write(dir.join("controls-seen.txt"), out);
        }
    }

    /// A centred axis through its dead zone (hotas.js `centred`) and its curve.
    fn shaped(&self, k: usize, v: f64) -> f64 {
        let (d, c) = self.shape[k];
        let x = centred(v, d);
        x * (1.0 - c) + x * x * x * c
    }
    /// hotas.js `poll()`: `CTL.state` for this frame.
    pub fn poll(&mut self) -> HotasState {
        let pads: Vec<Pad> = if self.script.is_empty() {
            self.shared.lock().map(|p| p.clone()).unwrap_or_default()
        } else {
            vec![virtual_pad(&self.script, self.frame)]
        };
        let (kinds, prim, ped) = classify(&pads);
        // say what is plugged in when it changes
        // (compared in place: the list of names is only built when something changed)
        let same = pads.len() == self.known.len()
            && pads.iter().zip(&self.known).all(|(p, k)| {
                p.vid == k.1 && p.pid == k.2 && p.axes.len() == k.3 && p.buttons.len() == k.4 && p.name == k.0
            });
        if !same {
            let now: Vec<_> =
                pads.iter().map(|p| (p.name.clone(), p.vid, p.pid, p.axes.len(), p.buttons.len())).collect();
            for (i, p) in pads.iter().enumerate() {
                let role = if Some(i) == prim {
                    match twist_axis(p) {
                        Some(t) => format!("STICK (roll 0, pitch 1, throttle 2, twist {t})"),
                        None => "STICK (roll 0, pitch 1, throttle 2, no twist)".to_string(),
                    }
                } else if Some(i) == ped {
                    "PEDALS (rudder 2, left brake 1, right brake 0)".to_string()
                } else if kinds[i] == Kind::Gamepad {
                    "a gamepad: not read as a flight stick (it has no mapping of its own yet)".to_string()
                } else {
                    "not used".to_string()
                };
                info!(
                    "controls: {} [{:04x}:{:04x}] {:?}: {} axes, {} buttons -> {role}",
                    p.name,
                    p.vid,
                    p.pid,
                    kinds[i],
                    p.axes.len(),
                    p.buttons.len()
                );
            }
            if pads.is_empty() && !self.known.is_empty() {
                info!("controls: no stick, throttle or pedals connected: keyboard only");
            }
            self.known = now;
            self.live = vec![false; pads.len()];
            self.seen = pads
                .iter()
                .map(|p| (vec![[f64::INFINITY, f64::NEG_INFINITY]; p.axes.len()], vec![false; p.buttons.len()]))
                .collect();
            self.rest.clear();
        }
        for (i, p) in pads.iter().enumerate() {
            if p.reported && !self.live[i] {
                self.live[i] = true;
                let v: Vec<String> = p.axes.iter().map(|v| format!("{v:+.2}")).collect();
                info!(
                    "controls: {} [{:04x}:{:04x}] first report: axes [{}], hat {:?}",
                    p.name,
                    p.vid,
                    p.pid,
                    v.join(" "),
                    p.hat
                );
            }
        }
        self.note_seen(&pads, prim, ped);
        let mut st = HotasState { source: Some("NONE".into()), ..HotasState::default() };
        // the pedals: rudder on axis 2, the toe brakes on 1 (left) and 0 (right)
        let am = self.axis_map;
        let ax = |p: &Pad, k: usize, def: Option<usize>| raw(p, am[k].0.or(def)).map(|v| if am[k].1 { -v } else { v });
        let rudder = ped.and_then(|i| ax(&pads[i], 4, Some(2))).map(|v| self.shaped(4, v));
        self.brakes = [0.0; 2];
        if let Some(i) = ped {
            for (slot, k) in [(0usize, 5usize), (1, 6)] {
                let axis = am[k].0.unwrap_or(if slot == 0 { 1 } else { 0 });
                let Some(v) = ax(&pads[i], k, Some(axis)) else { continue };
                // released at first sight; a pad that reads all zeros has not reported yet
                let unseen = !self.rest.contains_key(&(i, axis));
                if unseen && pads[i].axes.iter().all(|a| *a == 0.0) {
                    continue;
                }
                let rest = self.rest.entry((i, axis)).or_insert(if v.abs() > 0.5 { v.signum() } else { v });
                if v.signum() == rest.signum() && v.abs() > rest.abs() {
                    *rest = v;
                }
                let span = (1.0 - *rest).max(*rest + 1.0);
                let b = ((v - *rest).abs() / span).clamp(0.0, 1.0);
                self.brakes[slot] = if b < 0.03 { 0.0 } else { b };
            }
        }
        st.has_pedals = rudder.is_some();
        let mut twist = 0.0;
        if let Some(i) = prim.filter(|&i| pads[i].reported) {
            let p = &pads[i];
            let roll = ax(p, 0, Some(0)).map(|v| self.shaped(0, v));
            let pitch = ax(p, 1, Some(1)).map(|v| self.shaped(1, v));
            twist = ax(p, 3, twist_axis(p)).map_or(0.0, |v| self.shaped(3, v));
            st.stick = Some((Some(roll.unwrap_or(0.0)), Some(pitch.unwrap_or(0.0))));
            st.throttle = ax(p, 2, Some(2)).map(throttle_val);
            st.hat_x = Some(p.hat[0]);
            st.hat_y = Some(p.hat[1]);
            st.source = Some("HOTAS".into());
            // DEF_BTN.stick, 0-based: fire 0, pickle 1, missile 2, airbrake 3, bomb 4, gear 5, flaps 6, hook 7, view 8,
            // zoom 9, wheelbrake 10, eject 11, flare 12, chaff 13
            // (each slot's button as the bindings have it: by default slot n is button n, as hotas.js)
            let held: [bool; 14] = std::array::from_fn(|b| p.buttons.get(self.slots[b]).copied().unwrap_or(false));
            let pressed = |b: usize| held[b] && !self.prev_held[b];
            st.actions = Some(Actions {
                fire: held[0],
                pickle: held[1],
                missile: held[2],
                airbrake: held[3],
                bomb: held[4],
                wheelbrake: held[10],
                eject: held[11],
                // the sweep switch has no default buttons (bound in the JS's J panel); the hat looks around
                sweepfwd: false,
                sweepaft: false,
                lookhat: Some(true),
            });
            st.pressed = Some(Pressed {
                gear: pressed(5),
                flaps: pressed(6),
                hook: pressed(7),
                view: pressed(8),
                missile: pressed(2),
                bomb: pressed(4),
                pickle: pressed(1),
                flare: pressed(12),
                chaff: pressed(13),
                sweepauto: false,
            });
            self.prev_held = held;
        } else {
            self.prev_held = [false; 14];
        }
        st.rudder = Some(rudder.unwrap_or(twist));
        self.stick_buttons = prim.map_or(Vec::new(), |i| pads[i].buttons.clone());
        (self.stick, self.pedals) = (prim, ped);
        st.brake_l = Some(self.brakes[0]);
        st.brake_r = Some(self.brakes[1]);
        // the HUD's line
        self.monitor = match prim {
            None if ped.is_none() => String::new(),
            _ => {
                let (sx, sy) = st.stick.map_or((0.0, 0.0), |s| (s.0.unwrap_or(0.0), s.1.unwrap_or(0.0)));
                format!(
                    "{}{}  stick {:+.2} {:+.2}  throttle {}  rudder {:+.2}{}",
                    prim.map_or("NO STICK", |i| pads[i].name.as_str()),
                    ped.map_or(String::new(), |i| format!(" + {}", pads[i].name)),
                    sx,
                    sy,
                    st.throttle.map_or("--".to_string(), |t| format!("{:3.0} %", t * 100.0)),
                    st.rudder.unwrap_or(0.0),
                    if st.has_pedals { " (pedals)" } else { " (twist)" },
                )
            }
        };
        self.pads = pads;
        st
    }
}

/// PreUpdate: the frame the scripted inputs are counted in (the same count as `--press`).
pub fn tick(mut h: ResMut<Hotas>) {
    h.frame += 1;
}

/// Says when the window comes to the front or leaves it: Windows.Gaming.Input delivers readings only to the window
/// in front, so a device that "does not report" is usually a window that is not focused.
pub fn report_focus(windows: Query<&Window>, mut last: Local<Option<bool>>) {
    let Some(w) = windows.iter().next() else { return };
    if *last != Some(w.focused) {
        *last = Some(w.focused);
        info!(
            "controls: the window is {}",
            if w.focused { "in front: devices are read" } else { "not in front: devices read nothing" }
        );
    }
}
