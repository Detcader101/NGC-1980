//! MV-22B Osprey (tiltrotor): port of `game/js/units/air/rotary/mv22fm.js` (`MV22`, `createMV22Sim`). Two gimballed
//! proprotors on tilting nacelles (rotor.js discs), FCS mixing by nacelle angle, the collective schedule with axial
//! inflow and the two-speed rotor governor, wing halves in the downwash, flaperons, H-tail and twin fins, fuselage.
//!
//! JS defect carried: the landing-gear actuator line sits inside a `//` comment at the end of the nacelle line in the
//! JS (`... (last ~10 deg slower) if (ctl.gear !== undefined) ...`), so `ctl.gear` does nothing, `S.gear` stays 1 and
//! `body.gearDown` stays true unless a caller sets them. The port leaves the gear alone the same way.

use super::rb::{Att, Body, Gear, Ground, V3, attitude, clamp, cross, sstep};
use super::rotor::{Rotor, RotorInput, RotorParams};
use crate::{max, min, or0, truthy};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

pub const KT: f64 = 1.94384;
pub const HP: f64 = 745.7;
pub const D2R: f64 = PI / 180.0;

/// `MV22`: the airframe's numbers.
pub mod spec {
    use super::{D2R, HP, PI};
    pub const EMPTY: f64 = 14432.0;
    pub const GROSS: f64 = 17917.0;
    pub const MTOW_V: f64 = 23859.0;
    pub const CREW: f64 = 3.0 * 90.0;
    pub const FUEL_KG: f64 = 3000.0;
    pub const TROOPER_KG: f64 = 150.0;
    pub const I: [f64; 3] = [150000.0, 175000.0, 290000.0];
    pub const R: f64 = 5.805;
    pub const NB: f64 = 3.0;
    pub const CHORD: f64 = 0.638;
    pub const TWIST: f64 = -0.70;
    pub const LOCK: f64 = 3.8;
    pub const K_SPRING: f64 = 30000.0;
    pub const OMEGA_H: f64 = 412.0 * PI / 30.0;
    pub const OMEGA_A: f64 = 333.0 * PI / 30.0;
    pub const PIVOT: [f64; 3] = [0.05, 7.0, -1.9];
    pub const MAST: f64 = 1.9;
    pub const CG_H: f64 = 2.35;
    pub const NAC_MAX: f64 = 97.5 * D2R;
    pub const NAC_RATE: f64 = 7.5 * D2R;
    pub const P_ENG: f64 = 6150.0 * HP;
    pub const I_ROT: f64 = 2.0 * 4200.0 + 2500.0;
    pub const TH_SPAN: f64 = 28.0 * D2R;
    pub const DIFF: f64 = 3.5 * D2R;
    pub const CYC: f64 = 8.0 * D2R;
    pub const DCYC: f64 = 6.0 * D2R;
    // WING
    pub const WING_S: f64 = 28.0;
    pub const WING_B: f64 = 14.0;
    pub const WING_INC: f64 = 3.0 * D2R;
    pub const WING_A: f64 = 4.6;
    pub const WING_CL0: f64 = 0.15;
    pub const WING_CLMAX: f64 = 1.6;
    pub const WING_CD0: f64 = 0.009;
    pub const WING_E: f64 = 0.78;
    pub const WING_X: f64 = 0.0;
    pub const WING_Z: f64 = -1.8;
    pub const WING_FLAP_CL: f64 = 0.45;
    pub const WING_AIL: f64 = 0.35;
    // HT
    pub const HT_S: f64 = 8.9;
    pub const HT_X: f64 = -8.3;
    pub const HT_Z: f64 = -1.2;
    pub const HT_A: f64 = 3.6;
    pub const HT_INC: f64 = -3.0 * PI / 180.0;
    pub const HT_TAU: f64 = 0.5;
    pub const HT_MAX_EL: f64 = 20.0 * D2R;
    // VT
    pub const VT_S: f64 = 11.4;
    pub const VT_X: f64 = -8.6;
    pub const VT_Z: f64 = -2.2;
    pub const VT_A: f64 = 3.0;
    pub const VT_TAU: f64 = 0.45;
    pub const VT_MAX_RUD: f64 = 20.0 * D2R;
    // FUS
    pub const FUS_F: f64 = 3.55;
    pub const FUS_FY: f64 = 30.0;
    pub const FUS_FZ: f64 = 40.0;
    pub const FUS_MW: f64 = 45.0;
    pub const FUS_NV: f64 = 60.0;
    pub const WASH: f64 = 1.45;
    pub const GEAR: [[f64; 3]; 3] = [[5.3, 0.0, 2.35], [-0.9, -2.2, 2.35], [-0.9, 2.2, 2.35]];
    pub const PUB_VMAX: f64 = 275.0;
    pub const PUB_VSTALL: f64 = 110.0;
    pub const PUB_ROC: [f64; 2] = [2320.0, 4000.0];
    pub const PUB_DL: f64 = 20.9;
}
use spec as C;

/// `MV22.PILOT`: the AI pilot's helicopter-mode gains.
pub const MV22_PILOT: super::pilot::Gains = super::pilot::Gains {
    kv: 0.5,
    a_max: 2.2,
    tilt: 0.2,
    th: [3.2, 1.4, 1.4],
    ph: [3.0, 1.4, 1.0],
    vz: [0.08, 0.06],
    coll0: 0.5,
    psi: [0.8, 0.3],
    r: [1.4, 0.8],
    trim_i: 0.004,
    lon0: None,
    ped0: None,
    th0: None,
    rate: Some(0.14),
};

fn rotor_params(dir: f64) -> RotorParams {
    RotorParams {
        r: C::R,
        nb: C::NB,
        chord: C::CHORD,
        root: 0.15,
        twist: C::TWIST,
        a: 5.9,
        cd0: 0.0085,
        d2: 0.3,
        a_stall: 0.26,
        omega0: C::OMEGA_H,
        dir,
        lock: C::LOCK,
        e: 0.0,
        sb: 0.0,
        k_spring: C::K_SPRING,
        tip_loss: None,
        n: 10,
        k_ind: None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eng {
    pub ok: bool,
    pub n1: f64,
    pub p: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    pub tcl: f64,
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
}
/// `ctl`: thrust lever, stick, pedals, nacelle command (deg), gear (inert: see the module doc), flaps, engines,
/// the rotor brake. `None` = not given.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ctl {
    pub tcl: Option<f64>,
    pub lon: Option<f64>,
    pub lat: Option<f64>,
    pub ped: Option<f64>,
    pub nac: Option<f64>,
    pub gear: Option<f64>,
    pub flap: Option<f64>,
    pub eng: [Option<bool>; 2],
    pub rotor_brake: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mods {
    pub sas_ok: Option<bool>,
    pub lift_r: Option<f64>,
    pub lift_l: Option<f64>,
    pub eng: [Option<bool>; 2],
}
pub struct Env<'a> {
    pub ground: Ground<'a>,
    pub mods: Option<Mods>,
    pub rho: Option<f64>,
    pub floats: bool,
}
/// The conversion corridor at a nacelle angle (KCAS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corridor {
    pub min: f64,
    pub max: f64,
}

/// `createMV22Sim(G)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Mv22 {
    pub grav: f64,
    pub payload: f64,
    pub fuel_kg: f64,
    pub omega: f64,
    pub r_r: Rotor,
    pub r_l: Rotor,
    pub eng: [Eng; 2],
    pub nac: f64,
    pub nac_cmd: f64,
    pub gear: f64,
    pub gear_cmd: f64,
    pub flap: f64,
    pub c: Controls,
    pub ias: f64,
    pub alpha: f64,
    pub beta: f64,
    pub agl: f64,
    pub landed: bool,
    pub power: f64,
    pub torque: f64,
    pub events: Vec<&'static str>,
    pub dead: Option<&'static str>,
    pub rho: f64,
    pub mods: Option<Mods>,
    pub wing_l: f64,
    pub download: f64,
    pub rpm_cmd: f64,
    pub k_h: f64,
    pub th_gov: f64,
    pub th75: Option<f64>,
    pub os_i: Option<f64>,
    pub gov_i: Option<f64>,
    pub live: Option<f64>,
    pub body: Body,
}

impl Mv22 {
    pub fn new(grav: f64) -> Mv22 {
        let gears = C::GEAR.iter().map(|&at| Gear { at, k: 500000.0, c: 60000.0, mu: 0.7, mu_s: None }).collect();
        Mv22 {
            grav,
            payload: 12.0 * C::TROOPER_KG,
            fuel_kg: C::FUEL_KG,
            omega: C::OMEGA_H,
            r_r: Rotor::new(rotor_params(1.0)),
            r_l: Rotor::new(rotor_params(-1.0)),
            eng: [Eng { ok: true, n1: 0.9, p: 0.0 }; 2],
            nac: 90.0 * D2R,
            nac_cmd: 90.0 * D2R,
            gear: 1.0,
            gear_cmd: 1.0,
            flap: 1.0,
            c: Controls::default(),
            ias: 0.0,
            alpha: 0.0,
            beta: 0.0,
            agl: 0.0,
            landed: true,
            power: 0.0,
            torque: 0.0,
            events: vec![],
            dead: None,
            rho: 1.225,
            mods: None,
            wing_l: 0.0,
            download: 0.0,
            rpm_cmd: 1.0,
            k_h: 1.0,
            th_gov: 0.2,
            th75: None,
            os_i: None,
            gov_i: None,
            live: None,
            body: Body::new(C::I, gears),
        }
    }
    pub fn mass(&self) -> f64 {
        C::EMPTY + C::CREW + self.fuel_kg + self.payload
    }
    pub fn rpm(&self) -> f64 {
        self.omega / C::OMEGA_H
    }
    pub fn attitude(&self) -> Att {
        attitude(self.body.q)
    }
    /// `S.vStall`: the flapped wing's stall speed at this weight (KCAS).
    pub fn v_stall(&self) -> f64 {
        (self.mass() * self.grav / (0.5 * self.rho * C::WING_S * (C::WING_CLMAX + C::WING_FLAP_CL))).sqrt()
            * KT
            * (self.rho / 1.225).sqrt()
    }
    /// `S.corridor(nacDeg)`.
    pub fn corridor(&self, nac_deg: f64) -> Corridor {
        let n = clamp(nac_deg, 0.0, 97.5);
        let vs = self.v_stall();
        Corridor {
            min: if n >= 75.0 { if n > 90.0 { -35.0 } else { 0.0 } } else { vs * 1.15 * m::pow(1.0 - n / 75.0, 0.55) },
            max: min(300.0, 120.0 + (90.0 - n) * 2.3),
        }
    }
    /// `reset(pos, yaw, landed, env, nacDeg)` (JS defaults: 0, true, null, 90).
    pub fn reset(&mut self, pos: V3, yaw: f64, landed: bool, env: Option<&Ground>, nac_deg: f64) {
        self.body.reset(pos, yaw, landed, env);
        self.omega = C::OMEGA_H;
        self.dead = None;
        self.nac = nac_deg * D2R;
        self.nac_cmd = self.nac;
        self.gear = 1.0;
        self.gear_cmd = 1.0;
        self.r_r.reset(if landed { 0.01 } else { 0.08 });
        self.r_l.reset(if landed { 0.01 } else { 0.08 });
        for e in &mut self.eng {
            e.ok = true;
            e.n1 = if landed { 0.8 } else { 0.92 };
        }
        self.c.tcl = if landed { 0.0 } else { 0.5 };
        self.c.lon = 0.0;
        self.c.lat = 0.0;
        self.c.ped = 0.0;
        self.events.clear();
    }
    #[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(dt > 0)`: a NaN step returns too, as in the JS
    pub fn step(&mut self, dt: f64, ctl: &Ctl, env: &Env) -> Option<&'static str> {
        self.events.clear();
        if !(dt > 0.0) {
            return None;
        }
        let n = max(1.0, (dt / (1.0 / 120.0)).ceil());
        let h = dt / n;
        let mut i = 0.0;
        while i < n && self.dead.is_none() {
            self.sub(h, ctl, env);
            i += 1.0;
        }
        self.events.first().copied()
    }

    /// `axes(n)`: shaft axes (X, Z) and the two hubs for a nacelle angle.
    fn axes(n: f64) -> (V3, V3, V3, V3) {
        let cs = m::cos(n);
        let sn = m::sin(n);
        let z = [-cs, 0.0, sn];
        let x = [sn, 0.0, cs];
        let hub = |s: f64| [C::PIVOT[0] + C::MAST * cs, s * C::PIVOT[1], C::PIVOT[2] - C::MAST * sn];
        (x, z, hub(1.0), hub(-1.0))
    }
    fn hub_h(&self, hub: V3, env: &Ground) -> f64 {
        let p = self.body.world_point(hub);
        p[1] - max((env.ground_y)(p[0], p[2]), -50.0)
    }
    /// `surface(...)`: a lifting surface at r (FRD); `fs` is the JS's closure scratch `_f`, which the caller reads.
    #[allow(clippy::too_many_arguments)]
    fn surface(
        &mut self,
        fs: &mut V3,
        r: V3,
        vb: V3,
        wb: V3,
        s_: f64,
        a: f64,
        cl0: f64,
        clmax: f64,
        cd0: f64,
        inc: f64,
        horizontal: bool,
        k: f64,
        q_scale: f64,
        downw: f64,
    ) -> f64 {
        let rr = cross(wb, r);
        let u = vb[0] + rr[0];
        let v = vb[1] + rr[1];
        let w = vb[2] + rr[2] - downw;
        if horizontal {
            let v2 = u * u + w * w;
            if v2 < 1.0 {
                return 0.0;
            }
            let al = m::atan2(w, max(0.1, u)) + inc;
            let sa = al.abs();
            let st = sstep(clmax / a, clmax / a + 0.12, sa);
            let cl = ((cl0 + a * al) * (1.0 - st) + m::sign(al) * 1.1 * m::sin(2.0 * sa) * st) * k;
            let s = m::sin(al);
            let cd = cd0 + cl * cl * 0.04 + st * 1.2 * (s * s);
            let q = 0.5 * self.rho * v2 * s_ * q_scale;
            let vv = v2.sqrt();
            let l = cl * q;
            let d = cd * q;
            *fs = [(l * w - d * u) / vv, 0.0, (-l * u - d * w) / vv];
            self.body.f[0] += fs[0];
            self.body.f[2] += fs[2];
            let mm = cross(r, *fs);
            self.body.m[0] += mm[0];
            self.body.m[1] += mm[1];
            self.body.m[2] += mm[2];
            return l;
        }
        let v2 = u * u + v * v;
        if v2 < 1.0 {
            return 0.0;
        }
        let b = m::atan2(v, max(0.1, u));
        let sb = b.abs();
        let st = sstep(0.35, 0.5, sb);
        let cy = (-(a * b) * (1.0 - st) - m::sign(b) * 1.0 * m::sin(2.0 * sb) * st) + (k - 1.0);
        let q = 0.5 * self.rho * v2 * s_;
        *fs = [-cd0 * q, cy * q, 0.0];
        self.body.f[0] += fs[0];
        self.body.f[1] += fs[1];
        let mm = cross(r, *fs);
        self.body.m[0] += mm[0];
        self.body.m[1] += mm[1];
        self.body.m[2] += mm[2];
        0.0
    }

    fn sub(&mut self, h: f64, ctl: &Ctl, env: &Env) {
        let mm = env.mods.or(self.mods).unwrap_or_default();
        self.rho = env.rho.unwrap_or(1.225);
        let mv = |cur: f64, t: f64, r: f64| cur + clamp(t - cur, -r * h, r * h);
        let c = &mut self.c;
        c.tcl = mv(c.tcl, clamp(ctl.tcl.unwrap_or(0.0), 0.0, 1.0), 1.2);
        c.lon = mv(c.lon, clamp(ctl.lon.unwrap_or(0.0), -1.0, 1.0), 4.0);
        c.lat = mv(c.lat, clamp(ctl.lat.unwrap_or(0.0), -1.0, 1.0), 4.0);
        c.ped = mv(c.ped, clamp(ctl.ped.unwrap_or(0.0), -1.0, 1.0), 4.0);
        if let Some(n) = ctl.nac {
            self.nac_cmd = clamp(n * D2R, 0.0, C::NAC_MAX);
        }
        self.nac =
            mv(self.nac, self.nac_cmd, C::NAC_RATE * (0.45 + 0.55 * sstep(0.0, 0.2, (self.nac_cmd - self.nac).abs())));
        // (the JS's gear line is inside a comment: see the module doc)
        if let Some(f) = ctl.flap {
            self.flap = mv(self.flap, clamp(f, 0.0, 1.0), 0.2);
        }
        let (ax_x, ax_z, hub_r, hub_l) = Self::axes(self.nac);
        let vb = self.body.body_vel();
        let wb = self.body.w;
        let u = vb[0];
        self.ias = max(0.0, u) * KT * (self.rho / 1.225).sqrt();
        self.alpha = m::atan2(vb[2], max(1.0, u));
        self.beta = m::atan2(vb[1], max(1.0, u));
        let sas = if mm.sas_ok == Some(false) { 0.0 } else { 1.0 };
        let sn = m::sin(self.nac);
        let cs = m::cos(self.nac);
        let lon = self.c.lon - clamp(0.6 * wb[1], -0.2, 0.2) * sas;
        let lat = self.c.lat - clamp(0.45 * wb[0], -0.2, 0.2) * sas;
        let ped = self.c.ped - clamp(1.0 * wb[2], -0.25, 0.25) * sas;
        let ax_ = max(0.0, u * cs - vb[2] * sn);
        let base = m::atan2(ax_, 0.75 * self.omega * C::R) - 5.5 * D2R;
        let k_h = sstep(25.0 * D2R, 60.0 * D2R, self.nac);
        self.k_h = k_h;
        let nr = self.omega / C::OMEGA_H;
        let gerr = nr - self.rpm_cmd;
        let os_prev = or0(self.os_i);
        let os_i = clamp(os_prev + (if gerr > 0.02 { (gerr - 0.02) * 1.5 } else { -0.3 * os_prev }) * h, 0.0, 0.3);
        self.os_i = Some(os_i);
        let os = os_i + max(0.0, gerr - 0.02) * 1.2;
        if k_h > 0.995 {
            self.th_gov = base + C::TH_SPAN * self.c.tcl + os;
        } else {
            self.th_gov = clamp(self.th_gov + gerr * 1.6 * h, base - 0.15, base + 0.5);
        }
        let th_air = self.th_gov + gerr * 0.9;
        let th = k_h * (base + C::TH_SPAN * self.c.tcl + os) + (1.0 - k_h) * th_air;
        let rk = sn * sn;
        let dif = C::DIFF * lat * (0.4 + 0.6 * rk);
        let mut in_r = RotorInput::default();
        let mut in_l = RotorInput::default();
        in_r.th75 = th - dif;
        in_l.th75 = th + dif;
        self.th75 = Some(th);
        in_r.lon = -C::CYC * lon * rk;
        in_l.lon = in_r.lon;
        in_r.lon += -C::DCYC * ped * rk;
        in_l.lon += C::DCYC * ped * rk;
        in_r.lat = 0.0;
        in_l.lat = 0.0;
        in_r.lift = mm.lift_r.unwrap_or(1.0);
        in_l.lift = mm.lift_l.unwrap_or(1.0);
        let rotor_in = |inp: &mut RotorInput, hub: V3, zg: f64, om: f64, rho: f64| {
            let c = cross(wb, hub);
            let hv = [c[0] + vb[0], c[1] + vb[1], c[2] + vb[2]];
            inp.u = hv[0] * ax_x[0] + hv[2] * ax_x[2];
            inp.v = hv[1];
            inp.w = hv[0] * ax_z[0] + hv[2] * ax_z[2];
            inp.p = wb[0] * ax_x[0] + wb[2] * ax_x[2];
            inp.q = wb[1];
            inp.zg = zg;
            inp.om = om;
            inp.rho = rho;
        };
        let zr = self.hub_h(hub_r, &env.ground);
        rotor_in(&mut in_r, hub_r, zr, self.omega, self.rho);
        let zl = self.hub_h(hub_l, &env.ground);
        rotor_in(&mut in_l, hub_l, zl, self.omega, self.rho);
        self.r_r.step(h, &in_r);
        self.r_l.step(h, &in_l);
        let mut fs: V3 = [0.0; 3];
        for (rf, rm, hub) in [(self.r_r.f, self.r_r.m, hub_r), (self.r_l.f, self.r_l.m, hub_l)] {
            fs = [rf[0] * ax_x[0] + rf[2] * ax_z[0], rf[1], rf[0] * ax_x[2] + rf[2] * ax_z[2]];
            let b = &mut self.body;
            b.f[0] += fs[0];
            b.f[1] += fs[1];
            b.f[2] += fs[2];
            let c = cross(hub, fs);
            b.m[0] += c[0] + rm[0] * ax_x[0] + rm[2] * ax_z[0];
            b.m[1] += c[1] + rm[1];
            b.m[2] += c[2] + rm[0] * ax_x[2] + rm[2] * ax_z[2];
        }
        self.drivetrain(h, ctl, &mm);
        // wing halves, flaperons
        let wake = (1.0 - sstep(8.0, 30.0, u.abs())) * sn * sn;
        let vi = 0.5 * (self.r_r.vi + self.r_l.vi);
        let wr = [C::WING_X, C::WING_B / 4.0, C::WING_Z];
        let wl = [C::WING_X, -C::WING_B / 4.0, C::WING_Z];
        let fl = C::WING_FLAP_CL * self.flap;
        let ail = C::WING_AIL * clamp(lat, -1.0, 1.0) * (1.0 - 0.5 * rk);
        let mut dl = 0.0;
        let (clmx, cd0w) = (C::WING_CLMAX + fl * 0.8, C::WING_CD0 + 0.02 * self.flap);
        let dw = C::WASH * vi * wake;
        let lr = self.surface(
            &mut fs,
            wr,
            vb,
            wb,
            C::WING_S / 2.0,
            C::WING_A,
            C::WING_CL0 + fl - ail,
            clmx,
            cd0w,
            C::WING_INC,
            true,
            1.0,
            1.0,
            dw,
        );
        dl += fs[2];
        let ll = self.surface(
            &mut fs,
            wl,
            vb,
            wb,
            C::WING_S / 2.0,
            C::WING_A,
            C::WING_CL0 + fl + ail,
            clmx,
            cd0w,
            C::WING_INC,
            true,
            1.0,
            1.0,
            dw,
        );
        self.wing_l = lr + ll;
        dl += fs[2];
        self.download = dl;
        // tail
        let el = clamp(-lon, -1.0, 1.0) * C::HT_MAX_EL * (1.0 - 0.3 * rk);
        let rd = clamp(ped, -1.0, 1.0) * C::VT_MAX_RUD;
        let inc = C::HT_INC - 0.35 * max(0.0, self.alpha);
        self.surface(
            &mut fs,
            [C::HT_X, 0.0, C::HT_Z],
            vb,
            wb,
            C::HT_S,
            C::HT_A,
            C::HT_A * C::HT_TAU * el,
            1.2,
            0.008,
            inc,
            true,
            1.0,
            1.0,
            0.0,
        );
        self.surface(
            &mut fs,
            [C::VT_X, 0.0, C::VT_Z],
            vb,
            wb,
            C::VT_S,
            C::VT_A,
            0.008,
            1.0,
            0.008,
            0.0,
            false,
            1.0 - C::VT_A * C::VT_TAU * rd,
            1.0,
            0.0,
        );
        // fuselage
        let q0 = 0.5 * self.rho;
        let w = vb[2] - 1.2 * vi * wake * 0.3;
        let gear = self.gear;
        let b = &mut self.body;
        b.f[0] += -q0 * (C::FUS_F + (if gear > 0.1 { 0.6 * gear } else { 0.0 })) * u * u.abs();
        b.f[1] += -q0 * C::FUS_FY * vb[1] * vb[1].abs();
        b.f[2] += -q0 * C::FUS_FZ * w * w.abs() * 0.5;
        b.m[1] += q0 * C::FUS_MW * vb[2] * u.abs();
        b.m[2] += -q0 * C::FUS_NV * vb[1] * u.abs() * 0.3;
        b.m[0] += -20000.0 * wb[0];
        b.m[1] += -40000.0 * wb[1];
        b.m[2] += -60000.0 * wb[2];
        let mass = self.mass();
        self.body.integrate(h, &env.ground, mass, self.grav);
        // gear up: from the belly (the ground asked only then, as the JS's ternary does)
        self.agl = if self.body.gear_down {
            self.body.agl
        } else {
            max(0.0, self.body.pos[1] - C::CG_H - (env.ground.ground_y)(self.body.pos[0], self.body.pos[2]))
        };
        self.landed = self.body.landed;
        if !self.body.gear_down && self.body.pos[1] - (env.ground.ground_y)(self.body.pos[0], self.body.pos[2]) < 1.6 {
            let wet = env.ground.water.is_some_and(|wf| wf(self.body.pos[0], self.body.pos[2]));
            self.events.push(if wet { "water" } else { "crash" });
            self.dead = Some("belly");
        }
        if self.body.obstructed {
            self.events.push("crash");
            self.dead = Some("collision");
        }
        if let Some(t) = self.body.touch.take() {
            self.events.push(if t.vy < -4.0 || t.hs > 10.0 { "hardland" } else { "land" });
            if t.vy < -9.0 || (!self.body.gear_down && t.hs > 2.0) {
                self.events.push("crash");
                self.dead = Some("crash");
            }
        }
        if self.body.wet && !env.floats {
            self.events.push("water");
            self.dead = Some("water");
        }
        let att = self.attitude();
        if truthy(self.body.contacts) && att.roll.abs() > 0.5 {
            self.events.push("crash");
            self.dead = Some("rollover");
        }
        if self.nac < 60.0 * D2R && self.agl < 1.5 && self.omega > 0.3 * C::OMEGA_H && truthy(self.body.contacts) {
            self.events.push("crash");
            self.dead = Some("proprotor strike");
        }
    }

    fn drivetrain(&mut self, h: f64, ctl: &Ctl, mm: &Mods) {
        self.rpm_cmd = if self.nac < 30.0 * D2R && self.ias > 140.0 { C::OMEGA_A / C::OMEGA_H } else { 1.0 };
        let lapse = m::pow(self.rho / 1.225, 1.0);
        let nr = self.omega / C::OMEGA_H;
        let err = self.rpm_cmd - nr;
        let gov_i = clamp(self.gov_i.unwrap_or(0.6) + err * 3.0 * h, 0.3, 1.05);
        self.gov_i = Some(gov_i);
        let (mut qe, mut live) = (0.0, 0.0);
        for i in 0..2 {
            let tcl = self.c.tcl;
            let k_h = self.k_h;
            let e = &mut self.eng[i];
            let ok = e.ok && mm.eng[i].unwrap_or(true) && ctl.eng[i] != Some(false);
            let dem_h = clamp(gov_i + err * 8.0 + 0.2 * tcl - 0.1, 0.62, 1.0);
            let dem_a = 0.62 + 0.38 * m::pow(clamp(tcl, 0.0, 1.0), 0.67);
            let dem = if ok { k_h * dem_h + (1.0 - k_h) * dem_a } else { 0.0 };
            e.n1 += clamp((dem - e.n1) * 1.8, -0.3, 0.12) * h;
            e.p = if ok { C::P_ENG * lapse * m::pow(max(0.0, (e.n1 - 0.6) / 0.4), 1.5) } else { 0.0 };
            if ok {
                live += 1.0;
            }
            qe += e.p / C::OMEGA_H * max(0.0, 2.0 - nr);
        }
        self.live = Some(live);
        let q_load = self.r_r.q
            + self.r_l.q
            + 0.03 * C::P_ENG / C::OMEGA_H * nr
            + (if ctl.rotor_brake { 40000.0 * min(1.0, self.omega) } else { 0.0 });
        self.omega = max(0.0, self.omega + (qe - q_load) / C::I_ROT * h);
        self.power = qe * self.omega;
        self.torque = self.power / (2.0 * C::P_ENG);
    }
}
