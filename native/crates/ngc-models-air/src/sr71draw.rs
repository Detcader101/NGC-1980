//! `game/js/units/air/sr71cockpit.js`: the SR-71A cockpit's `update(A, inp, dt, extra)` (the throttle levers, the
//! stick, the rudder pedals, the caption lamps' colours; at 12 Hz the dial atlas, the RSO's display, the viewsight and
//! the NOSE OBC panel) and every canvas as the JS's calls on a [`Ctx2d`], compared with the JS by
//! tools/golden/models/canvas-sr71cockpit.mjs (drawings) and sr71cockpit-update.mjs (the moving parts).
//!
//! No clock and no dice: the clock dial reads the mission time (`extra.time`).

use crate::gaugekit::{D2R, DialFace, TAU, dial_face, drum, face_bg, hub, lin, needle_full, p2, radial, txt};
use crate::sr71cockpit::{LAMPS, Sr71Cockpit};
use crate::tomcatupdate::FT;
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed};
use ngc_core::three::{Color, Euler, Order, Quaternion, Vector3};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::Arc;

const SANS: &str = crate::gaugekit::SANS;

/// One engine as the cockpit reads it (`A.eng[k]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sr71Engine {
    pub n: f64,
    pub egt: f64,
    pub nozzle: f64,
    /// pph
    pub ff: f64,
    pub spike: f64,
    pub bypass: f64,
    /// truthy while unstarted
    pub unstart: f64,
    /// the throttle (`e.thr`), read when `inp.throttle` is absent
    pub thr: f64,
}

/// `A.dm` (sr71damage.js): the oil pressures' factors and the hydraulic pressures L, R, A, B
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sr71Dm {
    pub oil: [f64; 2],
    pub hyd_p: [f64; 4],
}

/// `A`: the SR-71's sim, the fields the cockpit reads.
#[derive(Clone, Debug, PartialEq)]
pub struct Sr71Airframe {
    pub q: Quaternion,
    pub vel: Vector3,
    pub keas: f64,
    pub mach: f64,
    pub alt_ft: f64,
    pub alpha: f64,
    pub cit: f64,
    pub sigma: f64,
    pub skin_t: f64,
    pub nz: f64,
    pub nz_max: f64,
    pub trim: f64,
    pub eng: [Sr71Engine; 2],
    pub dm: Option<Sr71Dm>,
}

impl Sr71Airframe {
    /// `A.heading` (sr71fm.js's getter: `atan2(-f.x, -f.z)`, the other sense from the jets')
    pub fn heading(&self) -> f64 {
        let f = Vector3::new(0.0, 0.0, -1.0).apply_quaternion(self.q);
        m::atan2(-f.x, -f.z)
    }
    /// `A.attitude()`: (pitch, roll)
    pub fn attitude(&self) -> (f64, f64) {
        let e = Euler::from_quaternion(self.q, Order::YXZ);
        (e.x, -e.z)
    }
}

/// `inp`: `P.ctl`
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sr71Controls {
    pub throttle: Option<[f64; 2]>,
    pub pitch: f64,
    pub roll: f64,
    pub yaw: f64,
}

/// `extra.map`: the Nav Map's picture
#[derive(Clone, Debug, PartialEq)]
pub struct Sr71Map {
    pub x: f64,
    pub z: f64,
    pub bound: f64,
    pub range: f64,
    /// (x, z, cameras on)
    pub trail: Vec<(f64, f64, bool)>,
    /// (x0, z0, x1, z1, half width)
    pub strips: Vec<[f64; 5]>,
    pub marks: Vec<[f64; 2]>,
    pub swath: f64,
    pub ok: bool,
}

/// `extra`: what sr71play.js hands the cockpit (an absent number reads 0, `filmRemain` 2000, as the JS's `||` / `??`)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sr71Extra {
    pub brg: f64,
    pub wpt_nm: f64,
    pub wpt_rel: Option<[f64; 2]>,
    pub time: f64,
    pub sched: f64,
    pub recon: bool,
    pub recon_ok: bool,
    pub film: f64,
    pub film_remain: f64,
    pub caution: bool,
    pub map: Option<Sr71Map>,
}

/// The dials' snapshot (`s` of the JS update).
#[derive(Clone, Debug)]
pub(crate) struct Snap {
    keas: f64,
    mach: f64,
    alt_ft: f64,
    vs: f64,
    pitch: f64,
    roll: f64,
    hdg: f64,
    brg: f64,
    wpt_nm: f64,
    wpt_rel: Option<[f64; 2]>,
    aoa: f64,
    cit: f64,
    cip: f64,
    skin_f: f64,
    time: f64,
    eng: [Sr71Engine; 2],
    sched: f64,
    oil_k: Option<[f64; 2]>,
    hyd_p: Option<[f64; 4]>,
    nz: f64,
    nz_max: f64,
    trim: f64,
    recon: bool,
    recon_ok: bool,
    film: f64,
    map: Option<Sr71Map>,
    gs: f64,
    film_remain: f64,
}

/// `update`'s state between calls and the 12 Hz redraws' snapshot.
#[derive(Clone, Debug, Default)]
pub struct Sr71Live {
    /// the canvases the last update redrew, in order
    pub redraws: Vec<String>,
    pub(crate) t_acc: f64,
    pub(crate) snap: Option<Arc<Snap>>,
    /// the viewsight's redraws so far (its drift lines inherit the line width the one before left)
    pub(crate) sight_draws: usize,
    pub(crate) lamp_on: HashMap<&'static str, bool>,
}

impl Sr71Cockpit {
    /// The canvases the last update redrew (draw these with `draw_canvas` after each update).
    pub fn redraws(&self) -> &[String] {
        &self.live.redraws
    }

    /// `update(A, inp, dt, extra)`. The model's root is the cockpit group; its parent's transform is the caller's.
    pub fn update(&mut self, a: &Sr71Airframe, inp: &Sr71Controls, dt: f64, extra: &Sr71Extra) {
        self.live.redraws.clear();
        for k in 0..2 {
            let t = match inp.throttle {
                Some(t) => t[k],
                None => a.eng[k].thr,
            };
            let o = self.levers[k];
            let mut e = self.model.graph[o].rotation();
            e.x = 0.5 - t * 1.0;
            self.model.graph[o].set_rotation(e);
        }
        let st = self.stick;
        let mut e = self.model.graph[st].rotation();
        e.x = inp.pitch * 0.25;
        self.model.graph[st].set_rotation(e);
        let mut e = self.model.graph[st].rotation();
        e.z = -inp.roll * 0.25;
        self.model.graph[st].set_rotation(e);
        let yw = inp.yaw;
        let (p0, p1) = (self.pedals[0], self.pedals[1]);
        self.model.graph[p0].position.z = self.ped_z0 + yw * 0.05;
        self.model.graph[p1].position.z = self.ped_z0 - yw * 0.05;
        for (g, _, mat) in self.lamps.clone() {
            let on = match g {
                "lampUnstL" => a.eng[0].unstart != 0.0 && !a.eng[0].unstart.is_nan(),
                "lampUnstR" => a.eng[1].unstart != 0.0 && !a.eng[1].unstart.is_nan(),
                "lampMC" => extra.caution,
                _ => a.keas > 440.0,
            };
            self.live.lamp_on.insert(g, on);
            self.model.material_mut(&mat).unwrap().color =
                Color::from_hex((if on { 0xffc040 } else { 0x332a10 }) as f64);
        }
        self.live.t_acc += dt;
        if self.live.t_acc < 1.0 / 12.0 {
            return;
        }
        self.live.t_acc = 0.0;
        let (pitch, roll) = a.attitude();
        let snap = Snap {
            keas: a.keas,
            mach: a.mach,
            alt_ft: a.alt_ft,
            vs: a.vel.y * 2.0 * FT * 60.0,
            pitch,
            roll,
            hdg: a.heading(),
            brg: extra.brg,
            wpt_nm: extra.wpt_nm,
            wpt_rel: extra.wpt_rel,
            aoa: a.alpha * 57.3,
            cit: a.cit,
            cip: 14.7 * a.sigma * m::pow(1.0 + 0.2 * a.mach * a.mach, 3.5) * 0.85,
            skin_f: a.skin_t * 1.8 + 32.0,
            time: extra.time,
            eng: a.eng,
            sched: extra.sched,
            oil_k: a.dm.map(|d| d.oil),
            hyd_p: a.dm.map(|d| d.hyd_p),
            nz: a.nz,
            nz_max: a.nz_max,
            trim: a.trim,
            recon: extra.recon,
            recon_ok: extra.recon_ok,
            film: extra.film,
            map: extra.map.clone(),
            gs: m::hypot2(a.vel.x, a.vel.z),
            film_remain: extra.film_remain,
        };
        self.live.snap = Some(Arc::new(snap));
        self.live.sight_draws += 1;
        for n in ["atlas", "rsoDisplay", "viewsight", "obc"] {
            self.live.redraws.push(format!("sr71cockpit.{n}"));
        }
    }

    /// Every canvas texture the cockpit's materials name, in creation order (`sr71cockpit.*`).
    pub fn canvas_names(&self) -> Vec<String> {
        self.canvases.iter().map(|c| c.name.clone()).collect()
    }

    /// The named canvas as the JS would have it now: the lamps' legends always the same; the atlas, the RSO display,
    /// the viewsight and the OBC panel as the last 12 Hz redraw left them (blank before the first). `None` for a name
    /// the cockpit does not have.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        let cv = self.canvases.iter().find(|c| c.name == name)?;
        let mut c = Ctx2d::with_measure(cv.width, cv.height, measure.clone());
        let short = name.strip_prefix("sr71cockpit.").unwrap_or(name);
        if let Some(g) = short.strip_prefix("lamp.") {
            let (_, legend) = LAMPS.iter().find(|l| l.0 == g)?;
            c.set_fill_style("#ffffff");
            c.fill_rect(0.0, 0.0, 128.0, 64.0);
            txt(&mut c, legend, 64.0, 32.0, "#111", 15.0);
            return Some(c.into_tape());
        }
        if !matches!(short, "atlas" | "rsoDisplay" | "viewsight" | "obc") {
            return None;
        }
        if let Some(s) = &self.live.snap {
            match short {
                "atlas" => {
                    for sl in self.slots.iter().filter(|sl| sl.drawn) {
                        c.save();
                        c.translate(sl.x, sl.y);
                        c.begin_path();
                        c.rect(0.0, 0.0, sl.w, sl.w);
                        c.clip();
                        dial(&mut c, sl.key, sl.w, s);
                        c.restore();
                    }
                }
                "rsoDisplay" => {
                    c.save();
                    dial(&mut c, "map", 256.0, s);
                    c.restore();
                }
                "viewsight" => {
                    // the line width the JS canvas carries in from the redraw before (the drift lines set none)
                    if self.live.sight_draws > 1 {
                        c.set_line_width(1.5);
                    }
                    draw_viewsight(&mut c, s);
                }
                _ => draw_obc(&mut c, s),
            }
        }
        Some(c.into_tape())
    }
}

fn needle(c: &mut Ctx2d, r: f64, a: f64, len: f64, col: &str, w: Option<f64>) {
    needle_full(c, r, a, len, col, w.unwrap_or(r * 0.07), 0.2, r, r);
}

fn face<'a>(map: &'a dyn Fn(f64) -> f64, v0: f64, v1: f64, major: f64, minor: f64) -> DialFace<'a> {
    DialFace {
        map,
        v0,
        v1,
        minor,
        major,
        bands: &[],
        reds: &[],
        labels: &[],
        lr: None,
        ls: None,
        title: None,
        ty: None,
        ts: None,
    }
}

/// a dial of the atlas (`dial(kind)` with its engine / system bound as `buildSR71Cockpit` binds it)
fn dial(c: &mut Ctx2d, g: &str, w: f64, s: &Snap) {
    let r = w / 2.0;
    let k = usize::from(g.ends_with('R') && g != "hydLR");
    let base = g.trim_end_matches(['L', 'R']);
    let base = if g.starts_with("hyd") {
        "hyd"
    } else if g.len() - base.len() == 1 {
        base
    } else {
        g
    };
    let wf = "#f2f2ea";
    match base {
        "asi" => {
            let mp = |v: f64| lin(100.0, -150.0, 500.0, 150.0, v);
            let mut o = face(&mp, 100.0, 500.0, 50.0, 10.0);
            o.labels = &[(100.0, "1"), (200.0, "2"), (300.0, "3"), (400.0, "4"), (500.0, "5")];
            o.reds = &[450.0];
            o.title = Some("KNOTS|x100");
            o.ty = Some(1.42);
            dial_face(c, w, &o);
            drum(c, w * 0.34, w * 0.62, w * 0.32, w * 0.13, s.mach * 100.0, 3, wf, "#050505");
            txt(c, "MACH", w / 2.0, w * 0.82, "#cfcdc0", w * 0.07);
            needle(c, r, mp(m::max(100.0, s.keas)), w * 0.44, wf, None);
            hub(c, r, 0.09);
        }
        "alt" => {
            let a = s.alt_ft;
            let mp = |v: f64| lin(0.0, 0.0, 1000.0, 360.0, v);
            let labels: Vec<(f64, String)> = (0..10).map(|i| (i as f64 * 100.0, js_num_str(i as f64))).collect();
            let lr: Vec<(f64, &str)> = labels.iter().map(|(v, t)| (*v, t.as_str())).collect();
            let mut o = face(&mp, 0.0, 1000.0, 100.0, 20.0);
            o.labels = &lr;
            o.title = Some("ALT");
            o.ty = Some(1.2);
            dial_face(c, w, &o);
            drum(c, w * 0.27, w * 0.3, w * 0.46, w * 0.14, a / 10.0, 5, wf, "#050505");
            needle(c, r, mp(a % 1000.0), w * 0.44, wf, None);
            hub(c, r, 0.09);
        }
        "ivsi" => {
            let v = m::max(-6.0, m::min(6.0, s.vs / 1000.0));
            let mp = |v2: f64| 270.0 + m::sign(v2) * 170.0 * m::pow(m::min(1.0, v2.abs() / 6.0), 0.7);
            face_bg(c, w, "#0c0d0e");
            for t in [-6.0, -4.0, -2.0, -1.0, 0.0, 1.0, 2.0, 4.0, 6.0] {
                radial(c, r, mp(t), "#ecebe2", w * 0.36, w * 0.46, w * 0.02);
            }
            for t in [0.0, 2.0, 4.0, 6.0] {
                let [x, y] = p2(r, w * 0.28, mp(t));
                txt(c, &js_num_str(t), x, y, "#ecebe2", w * 0.09);
            }
            txt(c, "VERTICAL", w * 0.62, w * 0.42, "#cfcdc0", w * 0.06);
            txt(c, "1000 FPM", w * 0.62, w * 0.58, "#cfcdc0", w * 0.06);
            needle(c, r, mp(v), w * 0.44, wf, None);
            hub(c, r, 0.09);
        }
        "adi" | "sby" => draw_adi(c, w, s),
        "hsi" => draw_hsi(c, w, s),
        "tdi" => {
            c.set_fill_style("#0c0d0e");
            c.fill_rect(0.0, 0.0, w, w);
            c.set_stroke_style("#444");
            c.stroke_rect(1.0, 1.0, w - 2.0, w - 2.0);
            drum(c, w * 0.25, w * 0.1, w * 0.5, w * 0.14, s.keas, 3, wf, "#050505");
            txt(c, "EAS-KNOTS", w / 2.0, w * 0.3, "#cfcdc0", w * 0.06);
            drum(c, w * 0.15, w * 0.38, w * 0.7, w * 0.14, s.alt_ft, 5, wf, "#050505");
            txt(c, "ALTITUDE - FT", w / 2.0, w * 0.58, "#cfcdc0", w * 0.06);
            drum(c, w * 0.28, w * 0.66, w * 0.44, w * 0.14, s.mach * 100.0, 3, wf, "#050505");
            txt(c, "MACH", w / 2.0, w * 0.86, "#cfcdc0", w * 0.06);
            for (x, v) in [(0.06, s.keas / 500.0), (0.94, s.alt_ft / 90000.0)] {
                c.set_fill_style("#e8b01a");
                c.fill_rect(w * x - 3.0, w * (0.95 - 0.85 * m::min(1.0, v)), 6.0, 4.0);
            }
        }
        "aoa" => {
            let mp = |v: f64| lin(-5.0, -130.0, 20.0, 130.0, v);
            let mut o = face(&mp, -5.0, 20.0, 5.0, 1.0);
            o.labels = &[(0.0, "0"), (5.0, "5"), (10.0, "10"), (15.0, "15"), (20.0, "20")];
            o.bands = &[(10.0, 14.0, "#d8b020"), (14.0, 20.0, "#c8281a")];
            o.title = Some("ANGLE OF|ATTACK");
            o.ty = Some(1.3);
            dial_face(c, w, &o);
            needle(c, r, mp(s.aoa), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "cit" | "cip" | "temp" => {
            let (lo, hi, v0, v1, major, minor, val): (f64, f64, f64, f64, f64, f64, f64) = match base {
                "cit" => (-50.0, 500.0, 0.0, 500.0, 100.0, 25.0, s.cit),
                "cip" => (0.0, 30.0, 0.0, 30.0, 5.0, 1.0, s.cip),
                _ => (0.0, 1000.0, 0.0, 1000.0, 200.0, 50.0, s.skin_f),
            };
            let mp = |v: f64| lin(lo, -140.0, hi, 140.0, v);
            let mut o = face(&mp, v0, v1, major, minor);
            match base {
                "cit" => {
                    o.labels = &[(0.0, "0"), (100.0, "1"), (200.0, "2"), (300.0, "3"), (400.0, "4"), (500.0, "5")];
                    o.reds = &[427.0];
                    o.title = Some("COMP INLET|TEMP \u{b0}C");
                }
                "cip" => {
                    o.labels = &[(0.0, "0"), (10.0, "10"), (20.0, "20"), (30.0, "30")];
                    o.title = Some("CIP|PSIA");
                }
                _ => {
                    o.labels = &[(0.0, "0"), (400.0, "4"), (800.0, "8")];
                    o.title = Some("SKIN|\u{b0}F x100");
                }
            }
            o.ty = Some(1.32);
            dial_face(c, w, &o);
            needle(c, r, mp(val), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "clock" => {
            let mp = |v: f64| lin(0.0, 0.0, 60.0, 360.0, v);
            let mut o = face(&mp, 0.0, 60.0, 5.0, 1.0);
            o.labels = &[(0.0, "12"), (15.0, "3"), (30.0, "6"), (45.0, "9")];
            dial_face(c, w, &o);
            let t = s.time;
            needle(c, r, (t / 3600.0 % 12.0) * 30.0, w * 0.28, wf, None);
            needle(c, r, (t / 60.0 % 60.0) * 6.0, w * 0.4, wf, None);
            needle(c, r, (t % 60.0) * 6.0, w * 0.44, "#e8b01a", Some(w * 0.02));
            hub(c, r, 0.09);
        }
        "rpm" => {
            let mp = |v: f64| lin(0.0, -150.0, 110.0, 150.0, v);
            let mut o = face(&mp, 0.0, 110.0, 10.0, 5.0);
            o.labels = &[(0.0, "0"), (50.0, "5"), (100.0, "10")];
            o.bands = &[(100.0, 106.0, "#2a9a3a")];
            o.title = Some("RPM|%");
            o.ty = Some(1.32);
            dial_face(c, w, &o);
            needle(c, r, mp(s.eng[k].n * 100.0), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "egt" => {
            let mp = |v: f64| lin(200.0, -140.0, 1000.0, 140.0, v);
            let mut o = face(&mp, 200.0, 1000.0, 200.0, 50.0);
            o.labels = &[(200.0, "2"), (600.0, "6"), (1000.0, "10")];
            o.bands = &[(800.0, 860.0, "#2a9a3a")];
            o.reds = &[950.0];
            o.title = Some("EGT|\u{b0}C x100");
            o.ty = Some(1.32);
            dial_face(c, w, &o);
            needle(c, r, mp(s.eng[k].egt), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "noz" => {
            let mp = |v: f64| lin(0.0, -120.0, 100.0, 120.0, v);
            let mut o = face(&mp, 0.0, 100.0, 25.0, 5.0);
            o.labels = &[(0.0, "CL"), (100.0, "OP")];
            o.title = Some("NOZZLE");
            o.ty = Some(1.3);
            dial_face(c, w, &o);
            needle(c, r, mp(s.eng[k].nozzle * 100.0), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "ff" => {
            let mp = |v: f64| lin(0.0, -150.0, 30.0, 150.0, v);
            let mut o = face(&mp, 0.0, 30.0, 5.0, 1.0);
            o.labels = &[(0.0, "0"), (10.0, "10"), (20.0, "20"), (30.0, "30")];
            o.title = Some("FUEL FLOW|PPH x1000");
            o.ty = Some(1.32);
            dial_face(c, w, &o);
            drum(c, w * 0.3, w * 0.62, w * 0.4, w * 0.13, s.eng[k].ff / 100.0, 3, wf, "#050505");
            needle(c, r, mp(s.eng[k].ff / 1000.0), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "oil" => {
            let mp = |v: f64| lin(0.0, -140.0, 100.0, 140.0, v);
            let mut o = face(&mp, 0.0, 100.0, 20.0, 10.0);
            o.labels = &[(0.0, "0"), (50.0, "50"), (100.0, "100")];
            o.title = Some("OIL PRESS");
            o.ty = Some(1.3);
            dial_face(c, w, &o);
            let n = s.eng[k].n;
            let p = (if n > 0.3 { 40.0 + 25.0 * n } else { 60.0 * n })
                * (match s.oil_k {
                    Some(o) => o[k],
                    None => 1.0,
                });
            needle(c, r, mp(p), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "hyd" => {
            // sys 'LR' (gauge 37) or 'AB' (38): the pointers read sr71damage.js's pressures (L, R, A, B)
            let mp = |v: f64| lin(0.0, -140.0, 4000.0, 140.0, v);
            let mut o = face(&mp, 0.0, 4000.0, 1000.0, 500.0);
            o.labels = &[(0.0, "0"), (2000.0, "2"), (4000.0, "4")];
            o.title = Some("HYD|PSI x1000");
            o.ty = Some(1.3);
            dial_face(c, w, &o);
            let p = if s.eng[0].n > 0.3 || s.eng[1].n > 0.3 { 3200.0 } else { 0.0 };
            let (i0, i1) = if g == "hydAB" { (2, 3) } else { (0, 1) };
            let (p1, p2_) = match s.hyd_p {
                Some(h) => (h[i0], h[i1]),
                None => (p, p * 0.98),
            };
            needle(c, r, mp(p1), w * 0.38, wf, None);
            needle(c, r, mp(p2_), w * 0.3, "#e8b01a", None);
            hub(c, r, 0.09);
        }
        "spike" => {
            let mp = |v: f64| lin(0.0, -130.0, 26.0, 130.0, v);
            let title = format!("{} SPIKE|INCHES", if k > 0 { "R" } else { "L" });
            let mut o = face(&mp, 0.0, 26.0, 2.0, 1.0);
            o.labels = &[(0.0, "F"), (10.0, "10"), (20.0, "20"), (26.0, "A")];
            o.title = Some(&title);
            o.ty = Some(1.3);
            dial_face(c, w, &o);
            txt(c, if k > 0 { "R" } else { "L" }, w / 2.0, w * 0.62, wf, w * 0.14);
            needle(c, r, mp(s.eng[k].spike * 26.0), w * 0.42, wf, None);
            needle(c, r, mp(s.sched * 26.0), w * 0.34, "#e8b01a", Some(w * 0.03));
            hub(c, r, 0.09);
        }
        "byp" => {
            let mp = |v: f64| lin(0.0, -130.0, 1.0, 130.0, v);
            let title = format!("{} FWD|BYPASS", if k > 0 { "R" } else { "L" });
            let mut o = face(&mp, 0.0, 1.0, 0.25, 0.125);
            o.labels = &[(0.0, "CL"), (1.0, "OP")];
            o.title = Some(&title);
            o.ty = Some(1.3);
            dial_face(c, w, &o);
            needle(c, r, mp(s.eng[k].bypass), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "acc" => {
            let mp = |v: f64| lin(-2.0, -140.0, 4.0, 140.0, v);
            let mut o = face(&mp, -2.0, 4.0, 1.0, 0.5);
            o.labels = &[(-2.0, "-2"), (0.0, "0"), (2.0, "2"), (4.0, "4")];
            o.reds = &[3.0];
            o.title = Some("G");
            o.ty = Some(1.3);
            dial_face(c, w, &o);
            needle(c, r, mp(s.nz_max), w * 0.36, "#e8b01a", None);
            needle(c, r, mp(s.nz), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "trimP" | "trimY" => {
            let key = if base == "trimP" { "pitch" } else { "yaw" };
            let mp = |v: f64| lin(-1.0, -120.0, 1.0, 120.0, v);
            let title = format!("{}|TRIM", key.to_uppercase());
            let mut o = face(&mp, -1.0, 1.0, 0.5, 0.25);
            o.title = Some(&title);
            o.ty = Some(1.3);
            dial_face(c, w, &o);
            needle(c, r, mp(if key == "pitch" { s.trim / 0.6 } else { 0.0 }), w * 0.42, wf, None);
            hub(c, r, 0.09);
        }
        "map" => draw_map(c, w, s),
        _ => {}
    }
}

/// the ADI and the standby attitude indicator
fn draw_adi(c: &mut Ctx2d, w: f64, s: &Snap) {
    let r = w / 2.0;
    c.clear_rect(0.0, 0.0, w, w);
    c.save();
    c.begin_path();
    c.arc(r, r, r * 0.96, 0.0, TAU);
    c.clip();
    c.translate(r, r);
    c.rotate(-s.roll);
    let k = r * 0.022;
    let py = s.pitch * 57.3 * k;
    c.set_fill_style("#f0ede3");
    c.fill_rect(-w, -w * 2.0 + py, w * 2.0, w * 2.0);
    c.set_fill_style("#26262a");
    c.fill_rect(-w, py, w * 2.0, w * 2.0);
    c.set_stroke_style("#26262a");
    c.set_fill_style("#26262a");
    c.set_line_width(2.0);
    let mut p = -60;
    while p <= 60 {
        if p != 0 {
            let pf = p as f64;
            let y = py - pf * k;
            let ww = if p % 10 != 0 { r * 0.14 } else { r * 0.28 };
            let col = if p > 0 { "#26262a" } else { "#f0ede3" };
            c.set_stroke_style(col);
            c.begin_path();
            c.move_to(-ww, y);
            c.line_to(ww, y);
            c.stroke();
            if p % 10 == 0 {
                // `c.fillStyle = c.strokeStyle`
                c.set_fill_style(col);
                c.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(r * 0.09))));
                c.set_text_align("left");
                c.fill_text(&js_num_str(pf.abs()), ww + 3.0, y + 4.0);
            }
        }
        p += 5;
    }
    c.set_stroke_style("#f0ede3");
    c.set_line_width(3.0);
    c.begin_path();
    c.move_to(-w, py);
    c.line_to(w, py);
    c.stroke();
    c.restore();
    c.set_stroke_style("#e8b01a");
    c.set_line_width(w * 0.025);
    c.begin_path();
    c.move_to(r * 0.35, r);
    c.line_to(r * 0.8, r);
    c.line_to(r * 0.86, r * 1.08);
    c.move_to(r * 1.65, r);
    c.line_to(r * 1.2, r);
    c.line_to(r * 1.14, r * 1.08);
    c.stroke();
    c.set_fill_style("#e8b01a");
    c.begin_path();
    c.arc(r, r, r * 0.04, 0.0, TAU);
    c.fill();
    for a in [-60.0, -45.0, -30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0, 45.0, 60.0] {
        radial(c, r, a, "#ecebe2", r * 0.86, r * 0.97, 2.0);
    }
    c.save();
    c.translate(r, r);
    c.rotate(-s.roll);
    c.set_fill_style("#ecebe2");
    c.begin_path();
    c.move_to(0.0, -r * 0.84);
    c.line_to(-r * 0.06, -r * 0.74);
    c.line_to(r * 0.06, -r * 0.74);
    c.fill();
    c.restore();
    c.set_stroke_style("#555");
    c.set_line_width(3.0);
    c.begin_path();
    c.arc(r, r, r * 0.97, 0.0, TAU);
    c.stroke();
}

/// the HSI: compass card (heading up), the course arrow, the lubber line, the miles drum
fn draw_hsi(c: &mut Ctx2d, w: f64, s: &Snap) {
    let r = w / 2.0;
    face_bg(c, w, "#0c0d0e");
    c.save();
    c.translate(r, r);
    c.rotate(-s.hdg);
    let mut d = 0;
    while d < 360 {
        let df = d as f64;
        let a = df * D2R;
        let r0 = r * (if d % 10 != 0 { 0.86 } else { 0.8 });
        c.set_stroke_style("#ecebe2");
        c.set_line_width(if d % 30 != 0 { 1.5 } else { 3.0 });
        c.begin_path();
        c.move_to(m::sin(a) * r0, -m::cos(a) * r0);
        c.line_to(m::sin(a) * r * 0.93, -m::cos(a) * r * 0.93);
        c.stroke();
        if d % 30 == 0 {
            c.save();
            c.rotate(a);
            let lab = match d {
                0 => "N".to_string(),
                90 => "E".to_string(),
                180 => "S".to_string(),
                270 => "W".to_string(),
                _ => js_num_str(df / 10.0),
            };
            txt(c, &lab, 0.0, -r * 0.68, "#ecebe2", r * 0.11);
            c.restore();
        }
        d += 5;
    }
    c.rotate(s.brg);
    c.set_stroke_style("#e8b01a");
    c.set_line_width(4.0);
    c.begin_path();
    c.move_to(0.0, r * 0.6);
    c.line_to(0.0, -r * 0.55);
    c.stroke();
    c.set_fill_style("#e8b01a");
    c.begin_path();
    c.move_to(0.0, -r * 0.66);
    c.line_to(-r * 0.07, -r * 0.52);
    c.line_to(r * 0.07, -r * 0.52);
    c.fill();
    c.restore();
    c.set_fill_style("#ecebe2");
    c.begin_path();
    c.move_to(r, r * 0.04);
    c.line_to(r - 6.0, r * 0.14);
    c.line_to(r + 6.0, r * 0.14);
    c.fill();
    c.set_stroke_style("#ecebe2");
    c.set_line_width(2.0);
    c.begin_path();
    c.move_to(r - r * 0.12, r);
    c.line_to(r + r * 0.12, r);
    c.move_to(r, r - r * 0.1);
    c.line_to(r, r + r * 0.14);
    c.stroke();
    drum(c, w * 0.06, w * 0.04, w * 0.2, w * 0.09, s.wpt_nm, 3, "#f2f2ea", "#050505");
    txt(c, "MILES", w * 0.16, w * 0.17, "#cfcdc0", w * 0.045);
}

/// the Nav Map Display (item 41) and the RSO's display: the moving map, heading up
fn draw_map(c: &mut Ctx2d, w: f64, s: &Snap) {
    c.set_fill_style("#0c120e");
    c.fill_rect(0.0, 0.0, w, w);
    let Some(mp) = &s.map else {
        txt(c, "NAV MAP", w / 2.0, w / 2.0, "#6a9a72", w * 0.07);
        return;
    };
    let r = mp.range;
    let k = w * 0.45 / r;
    let (cx, cy, h) = (w / 2.0, w * 0.6, s.hdg);
    let sx = |x: f64, z: f64| {
        let (dx, dz) = (x - mp.x, z - mp.z);
        let (ca, sa) = (m::cos(-h), m::sin(-h));
        [cx + (dx * ca - dz * sa) * k, cy + (dx * sa + dz * ca) * k]
    };
    c.save();
    c.begin_path();
    c.rect(0.0, 0.0, w, w);
    c.clip();
    c.set_stroke_style("#1f3a28");
    c.set_line_width(1.0);
    for rr in [0.5, 1.0] {
        c.begin_path();
        c.arc(cx, cy, r * rr * k, 0.0, TAU);
        c.stroke();
    }
    let b = mp.bound;
    c.set_stroke_style("#d8b84a");
    c.set_line_width(1.5);
    c.begin_path();
    for (i, [x, z]) in [[-b, -b], [b, -b], [b, b], [-b, b]].into_iter().enumerate() {
        let [xx, yy] = sx(x, z);
        if i > 0 {
            c.line_to(xx, yy);
        } else {
            c.move_to(xx, yy);
        }
    }
    c.close_path();
    c.stroke();
    for st in &mp.strips {
        let [x0, z0, x1, z1, sw] = *st;
        let (dx, dz) = (x1 - x0, z1 - z0);
        let l0 = m::hypot2(dx, dz);
        let l = if l0 != 0.0 && !l0.is_nan() { l0 } else { 1.0 };
        let nx = -dz / l * sw;
        let nz = dx / l * sw;
        c.set_fill_style("rgba(80,220,255,.22)");
        c.begin_path();
        for (i, [x, z]) in
            [[x0 + nx, z0 + nz], [x1 + nx, z1 + nz], [x1 - nx, z1 - nz], [x0 - nx, z0 - nz]].into_iter().enumerate()
        {
            let [xx, yy] = sx(x, z);
            if i > 0 {
                c.line_to(xx, yy);
            } else {
                c.move_to(xx, yy);
            }
        }
        c.fill();
    }
    c.set_line_width(1.5);
    for i in 1..mp.trail.len() {
        let (p, q) = (mp.trail[i - 1], mp.trail[i]);
        let [x0, y0] = sx(p.0, p.1);
        let [x1, y1] = sx(q.0, q.1);
        c.set_stroke_style(if q.2 { "#7fe8ff" } else { "#7f9a84" });
        c.begin_path();
        c.move_to(x0, y0);
        c.line_to(x1, y1);
        c.stroke();
    }
    for mk in &mp.marks {
        let [x, y] = sx(mk[0], mk[1]);
        c.set_fill_style("#ff7050");
        c.begin_path();
        c.move_to(x, y - 4.0);
        c.line_to(x + 4.0, y);
        c.line_to(x, y + 4.0);
        c.line_to(x - 4.0, y);
        c.fill();
    }
    if mp.ok {
        let ww = mp.swath * k;
        c.set_fill_style("rgba(127,232,255,.25)");
        c.fill_rect(cx - ww, cy - w * 0.08, 2.0 * ww, w * 0.08);
        c.set_stroke_style("#7fe8ff");
        c.begin_path();
        c.move_to(cx - ww, cy);
        c.line_to(cx + ww, cy);
        c.stroke();
    }
    if let Some(rel) = s.wpt_rel {
        let [x, y] = sx(mp.x + rel[0], mp.z + rel[1]);
        c.set_stroke_style("#e8d070");
        c.begin_path();
        c.arc(x, y, 6.0, 0.0, TAU);
        c.stroke();
    }
    c.restore();
    c.set_fill_style("#e8e8d8");
    c.begin_path();
    c.move_to(cx, cy - 9.0);
    c.line_to(cx - 6.0, cy + 7.0);
    c.line_to(cx + 6.0, cy + 7.0);
    c.fill();
    txt(c, &format!("{} KM", to_fixed(r * 2.0 / 1000.0, 0)), w * 0.13, w * 0.06, "#8fbf98", w * 0.05);
    let hd = js_num_str(m::round(((-h * 57.3) % 360.0 + 360.0) % 360.0));
    let hd = format!("{}{hd}", "0".repeat(3usize.saturating_sub(hd.len())));
    txt(c, &format!("HDG {hd}"), w * 0.84, w * 0.06, "#8fbf98", w * 0.05);
    let cam = if s.recon {
        format!("{}FILM {}", if s.recon_ok { "CAMERAS RUN  " } else { "CAMERAS STBY  " }, js_num_str(s.film))
    } else {
        "CAMERAS OFF".to_string()
    };
    txt(c, &cam, w / 2.0, w * 0.95, if s.recon_ok { "#7fe8ff" } else { "#6a9a72" }, w * 0.05);
}

/// `drawViewsight(s)`: the ground straight below, drift lines, the camera's strip edges
fn draw_viewsight(c: &mut Ctx2d, s: &Snap) {
    let w = 256.0;
    c.set_fill_style("#0b1a10");
    c.fill_rect(0.0, 0.0, w, w);
    let t = s.time * s.gs * 0.002;
    c.set_stroke_style("rgba(120,200,140,.25)");
    for i in -6..=6 {
        let y = ((i as f64 * 40.0 + t * 60.0) % 480.0 + 480.0) % 480.0 - 240.0 + w / 2.0;
        c.begin_path();
        c.move_to(0.0, y);
        c.line_to(w, y + 10.0);
        c.stroke();
    }
    c.set_stroke_style("#8fe0a0");
    c.set_line_width(1.5);
    c.begin_path();
    c.move_to(w / 2.0, 20.0);
    c.line_to(w / 2.0, w - 20.0);
    c.move_to(30.0, w / 2.0);
    c.line_to(w - 30.0, w / 2.0);
    c.stroke();
    if s.recon {
        c.set_stroke_style(if s.recon_ok { "#7fe8ff" } else { "#55707a" });
        c.set_line_dash(&[6.0, 6.0]);
        c.begin_path();
        c.move_to(48.0, 0.0);
        c.line_to(48.0, w);
        c.move_to(w - 48.0, 0.0);
        c.line_to(w - 48.0, w);
        c.stroke();
        c.set_line_dash(&[]);
    }
    let t = if s.recon_ok {
        "OBC RUN"
    } else if s.recon {
        "OBC STBY"
    } else {
        "OBC OFF"
    };
    txt(c, t, w / 2.0, w - 30.0, if s.recon_ok { "#7fe8ff" } else { "#6a9a72" }, 14.0);
}

/// `drawOBC(o)`: the NOSE OBC control panel (fig. 4-29)
fn draw_obc(c: &mut Ctx2d, s: &Snap) {
    let (on, run, remain) = (s.recon, s.recon_ok, s.film_remain);
    let (w, h) = (512.0, 160.0);
    c.set_fill_style("#141517");
    c.fill_rect(0.0, 0.0, w, h);
    c.set_stroke_style("#555");
    c.stroke_rect(2.0, 2.0, w - 4.0, h - 4.0);
    txt(c, "NOSE OBC", 22.0, h / 2.0, "#d6d4c8", 12.0);
    c.save();
    c.translate(22.0, h / 2.0);
    c.rotate(-PI / 2.0);
    c.restore();
    txt(c, "FILM REMAIN", 120.0, 26.0, "#d6d4c8", 14.0);
    drum(c, 70.0, 38.0, 100.0, 30.0, remain, 4, "#f2f2ea", "#050505");
    #[allow(clippy::too_many_arguments)]
    fn lamp(c: &mut Ctx2d, x: f64, y: f64, top: &str, bot: &str, on_top: bool, on_bot: bool, ct: &str, cb: &str) {
        c.set_fill_style("#0a0a0a");
        c.fill_rect(x - 34.0, y - 26.0, 68.0, 52.0);
        c.set_stroke_style("#777");
        c.stroke_rect(x - 34.0, y - 26.0, 68.0, 52.0);
        c.set_fill_style(if on_top { ct } else { "#262626" });
        c.fill_rect(x - 30.0, y - 22.0, 60.0, 22.0);
        c.set_fill_style(if on_bot { cb } else { "#262626" });
        c.fill_rect(x - 30.0, y + 2.0, 60.0, 20.0);
        txt(c, top, x, y - 11.0, if on_top { "#101010" } else { "#8a8a80" }, 12.0);
        txt(c, bot, x, y + 12.0, if on_bot { "#101010" } else { "#8a8a80" }, 11.0);
    }
    txt(c, "POWER", 260.0, 18.0, "#d6d4c8", 14.0);
    lamp(c, 260.0, 56.0, "OBC", "ON  FAIL", on, on, "#e8e8e0", "#4ce06a");
    txt(c, "OPERATE", 370.0, 18.0, "#d6d4c8", 14.0);
    lamp(c, 370.0, 56.0, "OPR", "SRT STP", run, on && !run, "#e8e8e0", "#e8b030");
    txt(c, "MODE", 370.0, 92.0, "#d6d4c8", 13.0);
    lamp(c, 370.0, 126.0, "", "10  55", false, on, "#e8e8e0", "#e8e8e0");
    lamp(c, 150.0, 126.0, "SELF", "TEST", false, false, "#e8e8e0", "#e8e8e0");
    lamp(c, 260.0, 126.0, "FILM", "DRIVE", run, run, "#f0f0e8", "#f0f0e8");
}
