//! How the AI flies the MV-22: port of `game/js/units/air/rotary/mv22ai.js` (`MV22_AI`, `flyMV22`). The mission
//! profile for [`super::transportai`] and the adapter to the tiltrotor's controls: the tilt pilot's loops, a power
//! ceiling, nacelles up and gear down for the landing, hands off on the ground.
//!
//! The JS writes `cmd.agl`, `cmd.nac`, `cmd.gear` onto the transport AI's command object before handing it to the tilt
//! pilot; nothing else reads them (they are rewritten every flying frame), so they are the tilt command's fields here.
//! The power ceiling on the pilot object (`P.cMax`) is `c_max`.

use super::mv22::Mv22;
use super::pilot::State;
use super::rb::clamp;
use super::tiltpilot::{TiltCmd, TiltCtl, TiltPilot};
use super::transportai::{TCmd, TransportOpts};
use crate::{max, min};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

/// `MV22_AI`: up to 230 kt in airplane mode, 60 m over the terrain, a 7 deg approach to a 7 m hover.
pub const MV22_AI: TransportOpts = TransportOpts {
    kpos: Some(0.2),
    ..TransportOpts::base(118.0, 1.1, 0.8, 7.0 * PI / 180.0, 22.0, 7.0, 60.0, 20.0, 0.4, 4.5, 7.0, 90.0, 8.0, 3.0)
};

/// The tilt command `flyMV22` hands the pilot (with `agl`, `nac`, `gear` written as the JS writes them on `cmd`).
pub fn tilt_cmd(cmd: &TCmd, agl: f64) -> TiltCmd {
    // close to the landing point: helicopter mode and gear down whatever the speed schedule says
    let near = cmd.dist.is_some_and(|d| d < 160.0);
    let (nac, gear) = if near || cmd.speed.is_some_and(|s| s < 3.0) {
        (Some(max(85.0, min(95.0, 90.0 + cmd.closing.unwrap_or(0.0) * 0.0))), Some(1.0))
    } else {
        (None, None)
    };
    TiltCmd {
        vx: cmd.vx,
        vz: cmd.vz,
        vy: cmd.vy,
        hdg: cmd.hdg,
        ax: cmd.ax,
        az: cmd.az,
        nac,
        pitch: cmd.pitch,
        coll_fix: cmd.coll_fix,
        gear,
        agl: Some(agl),
    }
}

/// `flyMV22(S, P, st, cmd, dt, agl)` (`fold`: `cmd.fold`, the nacelles folded for stowing on the ground). Returns the
/// controls (`P.ctl`).
#[allow(clippy::too_many_arguments)]
pub fn fly_mv22(
    s: &Mv22,
    p: &mut TiltPilot,
    c_max: &mut Option<f64>,
    st: &State,
    cmd: &TCmd,
    dt: f64,
    agl: f64,
    fold: bool,
) -> TiltCtl {
    if cmd.ground {
        p.reset(s, cmd.coll_fix.unwrap_or(0.0));
        p.nac_t = 90.0;
        let k = m::exp(-dt / 0.8); // stick and pedals wash out from where they were, as ch46ai.js
        let c = &mut p.ctl;
        c.tcl = cmd.coll_fix.unwrap_or(0.0);
        c.lon *= k;
        c.lat *= k;
        c.ped *= k;
        c.nac = if fold { 0.0 } else { 90.0 };
        c.gear = 1.0;
        c.flap = 1.0;
        return *c;
    }
    if s.body.contacts >= 2.0 {
        p.i.lon = 0.0;
        p.i.lat = 0.0;
        p.i.th = 0.0;
        p.i.ph = 0.0;
        p.i.tcl = min(p.i.tcl, s.c.tcl + 0.04);
    }
    let tc = tilt_cmd(cmd, agl);
    let mut out = p.step(st, dt, &tc, s);
    // power ceiling in the helicopter regime: rotor power against the live engines' rating, and rotor droop
    let rating = match s.live {
        Some(l) => l * 6150.0 * 745.7,
        None => f64::NAN,
    };
    let rating = if crate::truthy(rating) { rating } else { 1.0 };
    let pw = (s.r_r.power + s.r_l.power) / rating;
    let cm = clamp(c_max.unwrap_or(1.0) + (0.96 - pw) * (if pw > 0.96 { 3.0 } else { 0.8 }) * dt, 0.3, 1.0);
    *c_max = Some(cm);
    let lim = cm;
    if p.k > 0.5 && out.tcl > lim {
        out.tcl = max(0.0, lim);
        p.ctl.tcl = out.tcl;
        p.i.tcl = min(p.i.tcl, out.tcl);
    }
    out
}
