//! The player's helicopter control layer: port of `game/js/heli.js` `createHeliInput` (`read`: the keyboard's
//! virtual stick, the collective from the keys or the HOTAS throttle, the HOTAS stick / pedals / buttons merged in; and
//! `assist`: the stability assist, an attitude command on the cyclic with a hands-off hover hold and a yaw-rate command
//! on the pedals fading into a yaw damper at speed). Engine-free: the keys and the HOTAS state come in as plain
//! structs ([`Keys`], [`HotasState`]), what the JS gets from `keyDown(...)` and `CTL.state` (hotas.js).
//!
//! The JS keeps the input's state in `createHeliInput`'s closure (`sas`, `sasByUser`, `collKb`, `collSrc`, `lastHw`,
//! the virtual stick `kb`, the assist's integrators `I`) and one field on the API object (`stickUsed`); here all of it
//! is [`HeliInput`]. The flight model the assist reads is [`crate::huey::HueySim`].
//!
//! Not ported here: `createHeliSystems` (electrics, the engine-start sequence, cautions) and the HELI constants used by
//! the renderer and the 2D cave.

use crate::huey::{HueySim, Mods};
use crate::{max, min};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;

/// heli.js `clamp`: `Math.min(b, Math.max(a, v))`.
#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
#[inline]
fn or0(x: Option<f64>) -> f64 {
    crate::or0(x)
}

/// What `keyDown(...)` answers for each key combination heli.js reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Keys {
    /// `KeyD` / `ArrowRight`: cyclic right
    pub right: bool,
    /// `KeyA` / `ArrowLeft`
    pub left: bool,
    /// `KeyS` / `ArrowDown`: cyclic aft (the winch in the 2D cave)
    pub back: bool,
    /// `KeyW` / `ArrowUp`
    pub fwd: bool,
    /// `KeyE`: right pedal
    pub ped_r: bool,
    /// `KeyQ`
    pub ped_l: bool,
    /// `KeyR`: winch
    pub winch: bool,
    /// `Space` / `ShiftLeft` / `ShiftRight`: collective up
    pub coll_up: bool,
    /// `ControlLeft` / `KeyZ`: collective down
    pub coll_dn: bool,
}

/// `CTL.state.actions` (the held buttons).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Actions {
    pub fire: bool,
    pub pickle: bool,
    pub airbrake: bool,
    pub missile: bool,
    pub bomb: bool,
    pub wheelbrake: bool,
    /// the jets: eject (held a second)
    pub eject: bool,
    /// the TOMCAT's wing sweep switch (held)
    pub sweepfwd: bool,
    pub sweepaft: bool,
    /// a setting, not a button: the hat looks around (`actions.lookhat`, `None` = undefined)
    pub lookhat: Option<bool>,
}
/// `CTL.state.pressed` (the buttons pressed this frame).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pressed {
    pub gear: bool,
    pub flaps: bool,
    pub hook: bool,
    pub view: bool,
    /// the jets' weapons and countermeasures
    pub missile: bool,
    pub bomb: bool,
    pub pickle: bool,
    pub flare: bool,
    pub chaff: bool,
    /// the TOMCAT's sweep AUTO
    pub sweepauto: bool,
}
/// `CTL.state` (hotas.js): what the stick, throttle, pedals and buttons report (`None` = undefined / null).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HotasState {
    pub throttle: Option<f64>,
    /// `st.stick`: its x and y (`st.stick.x || 0`)
    pub stick: Option<(Option<f64>, Option<f64>)>,
    pub rudder: Option<f64>,
    pub has_pedals: bool,
    pub source: Option<String>,
    pub actions: Option<Actions>,
    pub hat_x: Option<f64>,
    pub hat_y: Option<f64>,
    pub pressed: Option<Pressed>,
    /// the toe brakes (the jets)
    pub brake_l: Option<f64>,
    pub brake_r: Option<f64>,
}

/// `out.press`: HOTAS buttons for the Huey's switches.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Press {
    pub sas: bool,
    pub trim: bool,
    pub light: bool,
    pub view: bool,
}
/// What `read` returns: the controls for the flight model and the weapons / winch buttons.
#[derive(Clone, Debug, PartialEq)]
pub struct HeliCtl {
    pub cx: f64,
    pub cy: f64,
    pub pedal: f64,
    pub coll: f64,
    pub sas: bool,
    pub fire: bool,
    pub winch: bool,
    pub rocket: bool,
    pub bomb: bool,
    pub hat_x: f64,
    pub hat_y: f64,
    pub source: String,
    /// `out.raw`: the stick before the assist
    pub raw: (f64, f64, f64),
    /// `out.starter` (set only with hardware on)
    pub starter: Option<bool>,
    pub press: Option<Press>,
}

/// heli.js `I`: the stability assist's integrators (and its hover trim on the skids).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AssistI {
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
    pub th: f64,
    pub ph: f64,
}
impl Default for AssistI {
    fn default() -> Self {
        AssistI { lon: 0.0, lat: 0.0, ped: -0.2, th: 0.07, ph: -0.02 }
    }
}

/// Where the collective comes from: the keys or the HOTAS throttle, whichever moved last (`collSrc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollSrc {
    Kb,
    Hotas,
}

/// `createHeliInput(...)`: the input's state.
#[derive(Clone, Debug, PartialEq)]
pub struct HeliInput {
    pub sas: bool,
    pub sas_by_user: bool,
    pub coll_kb: f64,
    pub coll_src: CollSrc,
    /// `lastHw` (undefined until the throttle is first seen)
    pub last_hw: Option<f64>,
    /// the keyboard's virtual stick: x, y, pedal (`kb`)
    pub kb: [f64; 3],
    pub i: AssistI,
    /// `api.stickUsed`
    pub stick_used: bool,
    /// Native option (not in the JS): the assist's yaw channel at speed. [`AssistTune::SOURCE`] (the default) is
    /// heli.js's `assist` exactly.
    pub assist_tune: AssistTune,
}
impl Default for HeliInput {
    fn default() -> Self {
        Self::new()
    }
}

pub const SAY_SAS_ON: &str = "STABILITY ASSIST ON  -  CYCLIC HOLDS ATTITUDE, PEDALS HOLD HEADING";
pub const SAY_SAS_OFF: &str = "STABILITY ASSIST OFF  -  FULL MANUAL";
pub const SAY_STICK: &str = "FLIGHT STICK  -  FULL MANUAL (H FOR THE STABILITY ASSIST)";

impl HeliInput {
    pub fn new() -> Self {
        HeliInput {
            sas: true,
            sas_by_user: false,
            coll_kb: 0.0,
            coll_src: CollSrc::Kb,
            last_hw: None,
            kb: [0.0; 3],
            i: AssistI::default(),
            stick_used: false,
            assist_tune: AssistTune::SOURCE,
        }
    }
    /// `toggleSas()`: `say(text, seconds)` gets the message.
    pub fn toggle_sas(&mut self, say: &mut dyn FnMut(&str, f64)) {
        self.sas = !self.sas;
        self.sas_by_user = true;
        say(if self.sas { SAY_SAS_ON } else { SAY_SAS_OFF }, 1.8);
    }
    /// `setCollective(v)`.
    pub fn set_collective(&mut self, v: f64) {
        self.coll_kb = v;
        self.coll_src = CollSrc::Kb;
    }

    /// `read(dt, H, { trim, mods })`: `h` is `H` (`None` in the 2D cave), `st` is `CTL.state` (`None`: `{}`), `hw` is
    /// `hwOn()`, `trim_on` the force trim (`trim`, default true), `mods` the damage model's (`None`: undefined).
    #[allow(clippy::too_many_arguments)]
    pub fn read(
        &mut self,
        dt: f64,
        h: Option<&HueySim>,
        keys: &Keys,
        st: Option<&HotasState>,
        hw: bool,
        trim_on: bool,
        mods: Option<&Mods>,
        say: &mut dyn FnMut(&str, f64),
    ) -> HeliCtl {
        let empty = HotasState::default();
        let st = st.unwrap_or(&empty);
        let mut out = HeliCtl {
            cx: 0.0,
            cy: 0.0,
            pedal: 0.0,
            coll: 0.0,
            sas: self.sas,
            fire: false,
            winch: false,
            rocket: false,
            bomb: false,
            hat_x: 0.0,
            hat_y: 0.0,
            source: "KEYBOARD".into(),
            raw: (0.0, 0.0, 0.0),
            starter: None,
            press: None,
        };
        // keyboard: keys move a virtual stick at a finite rate; with force trim on (and no assist) it stays where you leave it
        let kx = (if keys.right { 1.0 } else { 0.0 }) - (if keys.left { 1.0 } else { 0.0 });
        let ky = (if keys.back { 1.0 } else { 0.0 }) - (if keys.fwd { 1.0 } else { 0.0 });
        let kp = (if keys.ped_r { 1.0 } else { 0.0 }) - (if keys.ped_l { 1.0 } else { 0.0 });
        let hold = !self.sas && trim_on;
        let mv = |v: f64, t: f64, held: bool| {
            if held {
                clamp(v + t * 1.2 * dt, -1.0, 1.0)
            } else if hold {
                v
            } else {
                v - clamp(v, -3.0 * dt, 3.0 * dt)
            }
        };
        let kb = &mut self.kb;
        kb[0] = if self.sas {
            if kx != 0.0 { clamp(kb[0] + kx * 2.5 * dt, -1.0, 1.0) } else { kb[0] - clamp(kb[0], -4.0 * dt, 4.0 * dt) }
        } else {
            mv(kb[0], kx, kx != 0.0)
        };
        kb[1] = if self.sas {
            if ky != 0.0 { clamp(kb[1] + ky * 2.5 * dt, -1.0, 1.0) } else { kb[1] - clamp(kb[1], -4.0 * dt, 4.0 * dt) }
        } else {
            mv(kb[1], ky, ky != 0.0)
        };
        kb[2] =
            if kp != 0.0 { clamp(kb[2] + kp * 3.0 * dt, -1.0, 1.0) } else { kb[2] - clamp(kb[2], -4.0 * dt, 4.0 * dt) };
        out.cx = kb[0];
        out.cy = kb[1];
        out.pedal = kb[2];
        out.winch = keys.winch || (h.is_none() && keys.back); // R (or S in the cave): winch
        // collective: keys (Shift / Space up, Ctrl / Z down) or the throttle lever, whichever moved last
        let (up, dn) = (keys.coll_up, keys.coll_dn);
        if up || dn {
            self.coll_src = CollSrc::Kb;
            self.coll_kb = clamp(
                self.coll_kb + ((if up { 1.0 } else { 0.0 }) - (if dn { 1.0 } else { 0.0 })) * 0.4 * dt,
                0.0,
                1.0,
            );
        }
        if hw && let Some(th) = st.throttle {
            if self.last_hw.is_none() {
                self.last_hw = Some(th);
            }
            if (th - self.last_hw.unwrap()).abs() > 0.03 {
                self.coll_src = CollSrc::Hotas;
            }
            if self.coll_src == CollSrc::Hotas {
                self.coll_kb = th;
                self.last_hw = Some(th);
            }
        }
        out.coll = self.coll_kb;
        if hw && let Some((sx, sy)) = st.stick {
            let sx = or0(sx);
            let sy = or0(sy);
            if sx.abs() > 0.001 || sy.abs() > 0.001 || self.stick_used {
                if !self.stick_used {
                    self.stick_used = true;
                    if !self.sas_by_user && self.sas {
                        self.sas = false;
                        out.sas = false;
                        say(SAY_STICK, 2.5);
                    }
                }
                out.cx = if sx.abs() > 0.001 || kx == 0.0 { sx } else { out.cx };
                out.cy = if sy.abs() > 0.001 || ky == 0.0 { sy } else { out.cy };
                out.source = match &st.source {
                    Some(s) if !s.is_empty() => s.clone(),
                    _ => "HOTAS".into(),
                };
            }
        }
        if hw && or0(st.rudder).abs() > 0.001 {
            out.pedal = st.rudder.unwrap();
        }
        if hw && st.has_pedals {
            out.source += " + PEDALS";
        }
        if hw {
            let a = st.actions.unwrap_or_default();
            out.fire = a.fire;
            out.winch = out.winch || (a.pickle || a.airbrake);
            out.rocket = a.missile;
            out.bomb = a.bomb;
            out.hat_x = or0(st.hat_x);
            out.hat_y = or0(st.hat_y);
            // ngc/hornethuey: the jets' buttons are the Huey's switches here (HOTAS 4 defaults)
            let pr = st.pressed.unwrap_or_default();
            out.starter = Some(a.wheelbrake);
            out.press = Some(Press { sas: pr.gear, trim: pr.flaps, light: pr.hook, view: pr.view });
        }
        out.raw = (out.cx, out.cy, out.pedal);
        if self.sas
            && let Some(h) = h
        {
            assist_tuned(&mut out, h, dt, &mut self.i, mods, &self.assist_tune);
        }
        out.sas = self.sas;
        out
    }
}

/// heli.js `assist(c, H, dt, mods)`: the stability assist (not part of the real aircraft; the flight model is
/// untouched). Cyclic = attitude command (+ hover drift hold hands-off), pedals = yaw-rate command with automatic pedal
/// trim fading into a yaw damper at speed. It rides on the hydraulics: nothing with `mods.hydOk` false.
pub fn assist(c: &mut HeliCtl, h: &HueySim, dt: f64, i: &mut AssistI, mods: Option<&Mods>) {
    if mods.is_some_and(|m| !m.hyd_ok) {
        return;
    }
    let (pitch, a_roll, _) = h.attitude();
    let roll = -a_roll;
    let q = h.w.x;
    let p = -h.w.z;
    let r = -h.w.y;
    let mut f: Vector3 = h.forward();
    f.y = 0.0;
    let f = f.normalize();
    let u = h.vel.dot(f);
    let v = h.vel.x * -f.z + h.vel.z * f.x;
    let spd = m::hypot2(h.vel.x, h.vel.z);
    let hands = 1.0 - clamp(m::hypot2(c.cx, c.cy) * 3.0, 0.0, 1.0);
    let slow = 1.0 - clamp((spd - 4.0) / 6.0, 0.0, 1.0);
    let air = !h.landed;
    // targets: stick deflection -> pitch / bank; hands-off and slow -> lean against the drift (hover hold)
    i.th = clamp(i.th + (if air { (u * 0.004 * hands * slow) * dt } else { 0.0 }), -0.1, 0.2);
    let th_t = clamp(i.th + c.cy * 0.33 + hands * slow * u * 0.05, -0.45, 0.4);
    let ph_t = clamp(c.cx * 0.55 - hands * slow * v * 0.055 + i.ph, -0.6, 0.6);
    if air {
        i.lon = clamp(i.lon + (th_t - pitch) * 0.6 * dt, -0.7, 0.7);
        i.lat = clamp(i.lat + (ph_t - roll) * 0.8 * dt, -0.7, 0.7);
        i.ph = clamp(i.ph - v * 0.002 * hands * slow * dt, -0.05, 0.05);
    }
    c.cy = clamp(i.lon + (th_t - pitch) * 2.2 - q * 0.9, -1.0, 1.0); // + aft
    c.cx = clamp(i.lat + (ph_t - roll) * 2.4 - p * 0.7, -1.0, 1.0);
    // yaw: rate command when slow, fading to a damper + slip-ball centring at speed
    let fast = clamp((spd - 15.0) / 20.0, 0.0, 1.0);
    let rc = c.pedal * 0.8;
    let beta = if spd > 3.0 { m::atan2(v, max(1.0, u)) } else { 0.0 };
    if air {
        i.ped = clamp(i.ped + ((rc - r) * 0.6 * (1.0 - fast) - beta * 0.2 * fast) * dt, -1.0, 1.0);
    }
    c.pedal = clamp(i.ped + (rc - r) * 1.6 * (1.0 - fast * 0.6) + c.pedal * fast * 0.5 - beta * fast * 0.8, -1.0, 1.0);
    if !air {
        // on the skids: the Huey's hover trim (aft and LEFT cyclic, see the bench) ready for the lift-off
        i.lon = 0.1;
        i.lat = -0.15;
        i.th = 0.07;
        i.ph = -0.02;
    }
}

/// Native options for the assist's yaw channel at speed (heli-edge1, docs/ngc1980/findings/native-heli-edge.md; not
/// in the JS). [`AssistTune::SOURCE`] is heli.js's `assist` exactly ([`assist_tuned`] then calls [`assist`]).
///
/// The fault it cures: heli.js's slip-ball term is `- beta * fast * 0.8` (integrator `- beta * 0.2 * fast`) with
/// `beta = atan2(v, u)`, `v` the velocity to the RIGHT of the nose, and the pedal + right (nose right). Moving right of
/// the nose therefore commands left pedal: the nose is turned away from the velocity, positive feedback on the
/// sideslip, which only the fin's weathervaning holds. And at speed the yaw damper (`(rc - r) * 1.6 * 0.4`, `rc` = 0
/// hands-off) opposes the yaw rate every coordinated turn needs, so a turn is flown with the nose lagging the path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AssistTune {
    /// Slip-ball term on the pedal: `+ beta * fast * slip_p` (heli.js: -0.8).
    pub slip_p: f64,
    /// Slip-ball term on the pedal trim integrator: `+ beta * slip_i * fast` per second (heli.js: -0.2).
    pub slip_i: f64,
    /// Turn coordination: the damper's yaw-rate reference at speed gains `turn * fast * g tan(bank) / u`, the yaw
    /// rate of a coordinated turn at the bank flown (heli.js: 0, the damper holds r at 0 hands-off).
    pub turn: f64,
}
impl AssistTune {
    /// heli.js.
    pub const SOURCE: AssistTune = AssistTune { slip_p: -0.8, slip_i: -0.2, turn: 0.0 };
    /// The cure (heli-edge1): the slip terms' sign corrected (moving right of the nose gives right pedal) with
    /// the gains measured in the edge harness, and the turn's yaw rate fed to the damper.
    pub const NATIVE: AssistTune = AssistTune { slip_p: 3.0, slip_i: 0.6, turn: 1.0 };
}
impl Default for AssistTune {
    fn default() -> Self {
        AssistTune::SOURCE
    }
}

/// [`assist`] with the native yaw options. With [`AssistTune::SOURCE`] it is [`assist`] (bit-identical: it calls it).
/// Otherwise the same cyclic channel (copied line for line) and the yaw channel of [`AssistTune`].
pub fn assist_tuned(c: &mut HeliCtl, h: &HueySim, dt: f64, i: &mut AssistI, mods: Option<&Mods>, t: &AssistTune) {
    if *t == AssistTune::SOURCE {
        assist(c, h, dt, i, mods);
        return;
    }
    if mods.is_some_and(|m| !m.hyd_ok) {
        return;
    }
    let (pitch, a_roll, _) = h.attitude();
    let roll = -a_roll;
    let q = h.w.x;
    let p = -h.w.z;
    let r = -h.w.y;
    let mut f: Vector3 = h.forward();
    f.y = 0.0;
    let f = f.normalize();
    let u = h.vel.dot(f);
    let v = h.vel.x * -f.z + h.vel.z * f.x;
    let spd = m::hypot2(h.vel.x, h.vel.z);
    let hands = 1.0 - clamp(m::hypot2(c.cx, c.cy) * 3.0, 0.0, 1.0);
    let slow = 1.0 - clamp((spd - 4.0) / 6.0, 0.0, 1.0);
    let air = !h.landed;
    i.th = clamp(i.th + (if air { (u * 0.004 * hands * slow) * dt } else { 0.0 }), -0.1, 0.2);
    let th_t = clamp(i.th + c.cy * 0.33 + hands * slow * u * 0.05, -0.45, 0.4);
    let ph_t = clamp(c.cx * 0.55 - hands * slow * v * 0.055 + i.ph, -0.6, 0.6);
    if air {
        i.lon = clamp(i.lon + (th_t - pitch) * 0.6 * dt, -0.7, 0.7);
        i.lat = clamp(i.lat + (ph_t - roll) * 0.8 * dt, -0.7, 0.7);
        i.ph = clamp(i.ph - v * 0.002 * hands * slow * dt, -0.05, 0.05);
    }
    c.cy = clamp(i.lon + (th_t - pitch) * 2.2 - q * 0.9, -1.0, 1.0);
    c.cx = clamp(i.lat + (ph_t - roll) * 2.4 - p * 0.7, -1.0, 1.0);
    // yaw: rate command when slow, fading at speed to a damper about the coordinated turn's rate + slip-ball centring
    let fast = clamp((spd - 15.0) / 20.0, 0.0, 1.0);
    let rc = c.pedal * 0.8;
    let beta = if spd > 3.0 { m::atan2(v, max(1.0, u)) } else { 0.0 };
    let rt = t.turn * fast * h.grav * m::tan(clamp(roll, -1.2, 1.2)) / max(5.0, u);
    if air {
        i.ped = clamp(i.ped + ((rc + rt - r) * 0.6 * (1.0 - fast) + beta * t.slip_i * fast) * dt, -1.0, 1.0);
    }
    c.pedal = clamp(
        i.ped + (rc + rt - r) * 1.6 * (1.0 - fast * 0.6) + c.pedal * fast * 0.5 + beta * fast * t.slip_p,
        -1.0,
        1.0,
    );
    if !air {
        i.lon = 0.1;
        i.lat = -0.15;
        i.th = 0.07;
        i.ph = -0.02;
    }
}
