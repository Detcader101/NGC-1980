//! `game/js/units/armor/m113model.js`: the M113A2 (and, as `variant 'm741'`, the M741A1 carrier of the M163 VADS):
//! the welded aluminium hull as two smooth lofts, the trim vane, the driver's hatch, the commander's cupola with the
//! M2HB, the cargo hatch, the power ramp, smoke dischargers, and the running gear of tankmodel.js (front sprocket,
//! rear idler, five road wheels, no support rollers); `animate` moves them.
//!
//! Frame: trackfm's hull frame (z aft), origin midway between road wheels 1 and 5.

use crate::armorloft::{lathe_full, loft_geo, merge_indexed, p, paint_verts, pc, rbox, tube};
use crate::mggeo::{self, GunMats};
use crate::modelkit::CanvasTex;
use crate::rot;
use crate::tankmodel::{
    GearDef, GearMats, RunningGear, build_running_gear, camo_color, cyl_y, decal, lm, mat, placed, tr, weathered,
};
use ngc_core::jsmath as m;
use ngc_core::three::{ObjId, Order, Vector3};
use ngc_geo::gamemats::{Opts, Rk};
use ngc_geo::loftkit::{StationParams, TAU, pl, station_list};
use ngc_geo::primitives::torus_geometry;
use ngc_geo::{BufferGeometry, Model};
use std::f64::consts::PI;

/// `APC`: eye points, the ramp and vane hinges, the hull's stations.
pub mod apc {
    pub const DRIVER_EYE: [f64; 3] = [-0.62, 1.62, -1.40];
    pub const COMMANDER_EYE: [f64; 3] = [0.06, 1.75, -0.95];
    pub const TROOP_EYE: [f64; 3] = [0.0, 1.4, 1.9];
    pub const RAMP_HINGE: [f64; 3] = [0.0, 0.55, 2.53];
    pub const RAMP_LEAN: f64 = -0.197;
    pub const VANE_HINGE: [f64; 3] = [0.0, 0.95, -2.32];
    pub const NOSE: f64 = -2.316;
    pub const REAR: f64 = 2.549;
    pub const ROOF: f64 = 1.85;
    pub const ROOF_FRONT: f64 = -1.416;
    pub const ROOF_REAR: f64 = 2.30;
    pub const HW: f64 = 1.283;
}

/// m113.js `TRACK.FRONT.teeth` (not in ngc-ground's track table).
pub const M113_SPROCKET_TEETH: usize = 10;

/// `animate(st)`'s state: travel per side and wheel, track positions, the .50's azimuth and elevation, the ramp and
/// the vane 0..1, hatches 0..1, the inside view, thrown tracks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ApcLook {
    pub travel: Option<[Vec<f64>; 2]>,
    pub track_pos: Option<[f64; 2]>,
    pub thrown: [bool; 2],
    pub mg_az: f64,
    pub mg_el: f64,
    pub ramp: f64,
    pub vane: f64,
    pub hatch_driver: f64,
    pub hatch_cupola: f64,
    pub hatch_cargo: f64,
    pub inside: bool,
}

/// What `buildM113Mesh` returns.
#[derive(Clone, Debug)]
pub struct Apc {
    pub model: Model,
    pub hull: ObjId,
    pub gear: Vec<RunningGear>,
    pub shell: Vec<ObjId>,
    pub glass_in: Vec<ObjId>,
    pub cupola: ObjId,
    pub mg: ObjId,
    pub mg_el: ObjId,
    pub ramp: ObjId,
    pub vane: ObjId,
    pub hatch_driver: ObjId,
    pub hatch_cupola: ObjId,
    pub cargo: ObjId,
    /// the M2HB's muzzle (gun frame)
    pub m2_muzzle: [f64; 3],
    pub heat: Vec<(ObjId, f64)>,
    pub canvases: Vec<CanvasTex>,
}

/// m113model.js `stencil(text, w = 256, h = 64)`: a new canvas per call.
fn stencil(n: &mut usize, text: &str, w: u32, h: u32) -> CanvasTex {
    *n += 1;
    CanvasTex {
        key: format!("m113.stencil{}:{text}", *n),
        width: w,
        height: h,
        recipe: format!("m113model stencil: {text:?} #e4e0cc, bold 44px Courier New, a 2 px bridge cut"),
        draw: crate::canvas::Draw::ApcStencil { text: text.into() },
    }
}

/// `buildM113Mesh({ seed = 8.3, dirt = 1, variant, codes = ['2-41IN', 'C-12'] })`
pub fn build_m113_mesh(seed: f64, dirt: f64, m741: bool, codes: (&str, &str)) -> Apc {
    let ts = ngc_ground::armor::params::m113a2();
    let t = &ts.track;
    let (unit, veh) = codes;
    let mut md = Model::new();
    let root = md.root;
    md.graph[root].name = "M113A2".into();
    let mut cv = Vec::new();
    let mut sn = 0usize;
    let mut heat = Vec::new();
    let paint_m = mat::paint(&mut md);
    let steel = mat::steel(&mut md);
    let bright = mat::bright(&mut md);
    let rubber = mat::rubber(&mut md);
    let glass = mat::glass(&mut md);
    let black = mat::black(&mut md);
    let steel_p = lm(&mut md, Some(0x4c4a3c), &Opts::default(), Rk::Role("armor"));
    let track_steel = lm(&mut md, Some(0x34302a), &Opts::default(), Rk::Role("grimy"));
    let w = weathered(seed, None, dirt);
    let pv = |g: BufferGeometry| paint_verts(g, &w);
    let hull = md.add_group(root, "hull");
    let mut shell = Vec::new();
    let mut glass_in = Vec::new();
    use apc::*;
    let (c, uw, lw, sy, n, r) = (ts.hull.clear, HW, 0.88, 0.80, NOSE, REAR);
    let top_pl = [[n, 0.95], [ROOF_FRONT, ROOF], [ROOF_REAR, ROOF], [r, 0.62]];
    let top_y = |z: f64| {
        let mut s = 0.0;
        for d in [-0.03, -0.015, 0.0, 0.015, 0.03] {
            s += pl(&top_pl, m::min(r, m::max(n, z + d)));
        }
        s / 5.0
    };
    let low_pl = [[n, 0.66], [n + (0.66 - c) / 0.62, c], [2.30, c], [r, 0.50]];
    let zs_a = station_list(&[[n + 0.005, n + 0.5, 0.04], [n + 0.5, 2.2, 0.3], [2.2, r, 0.03]], &[]);
    let (hull_a, _) = loft_geo(
        |z| {
            let (tt, b) = (m::min(top_y(z), sy + 0.1), pl(&low_pl, z));
            StationParams { t: tt, b, w: lw, ym: b + 0.55 * (tt - b), n_t: 12.0, n_b: 20.0, ..Default::default() }
        },
        &zs_a,
        36,
        true,
        None,
    );
    let zb1 = 2.30 + (ROOF - sy) / (ROOF - 0.62) * (r - 2.30) - 0.01;
    let zs_b = station_list(&[[n, ROOF_FRONT + 0.1, 0.03], [ROOF_FRONT + 0.1, 2.2, 0.3], [2.2, zb1, 0.03]], &[]);
    let (hull_b, _) = loft_geo(
        |z| {
            let tt = m::max(sy + 0.003, top_y(z));
            StationParams {
                t: tt,
                b: sy,
                w: uw,
                ym: m::min(sy + 0.03, (sy + tt) / 2.0),
                n_t: 40.0,
                n_b: 30.0,
                ..Default::default()
            }
        },
        &zs_b,
        44,
        true,
        None,
    );
    let mut parts = vec![pv(hull_a), pv(hull_b)];
    for s in [-1.0, 1.0] {
        parts.push(pv(tr(rbox(0.05, 0.1, 4.6, 0.012), s * (uw + 0.02), sy + 0.04, 0.1)));
        parts.push(pv(tr(rbox(0.22, 0.16, 0.12, 0.03), s * 1.0, 1.22, -2.06)));
        let mut hl = lathe_full(&[p(0.0, 0.0), pc(0.055, 0.0), p(0.055, 0.025), p(0.045, 0.032), p(0.0, 0.034)], 14);
        hl.rotate_x(-PI / 2.0);
        hl.translate(s * 0.95, 1.24, -2.12);
        md.add_mesh(hull, "", hl, &glass);
        let red = mat::red(&mut md);
        md.add_mesh(hull, "", tr(rbox(0.12, 0.1, 0.04, 0.01), s * 1.05, 1.62, 2.37), &red);
        let g = [
            [s * 0.86, 1.12, -2.15],
            [s * 0.86, 1.33, -2.04],
            [s * 0.9, 1.37, -2.02],
            [s * 1.12, 1.37, -2.02],
            [s * 1.16, 1.33, -2.04],
            [s * 1.16, 1.12, -2.15],
        ];
        for k in 0..5 {
            parts.push(pv(tube(g[k], g[k + 1], 0.013, 0.013, 8, true)));
        }
        for (x, y, z, z2) in [(s * 0.65, 0.74, -2.33, -2.29), (s * 0.7, 0.62, 2.57, 2.54)] {
            md.add_mesh(
                hull,
                "",
                merge_indexed(vec![
                    placed(torus_geometry(0.05, 0.022, 6.0, 12.0, TAU), x, y, z, 0.0, PI / 2.0, 0.0, Order::XYZ),
                    tr(rbox(0.1, 0.12, 0.06, 0.015), x, y, z2),
                ]),
                &steel_p,
            );
        }
        parts.push(pv(tr(rbox(0.06, 0.05, 1.2, 0.015), s * 1.1, 1.88, 0.4)));
        for z in [-0.1, 0.9] {
            parts.push(pv(tr(rbox(0.1, 0.04, 0.04, 0.008), s * 1.1, 1.87, z)));
        }
    }
    {
        let gr: Vec<BufferGeometry> =
            (0..7).map(|k| tr(rbox(0.55, 0.02, 0.035, 0.006), 0.75, 1.86, -1.33 + k as f64 * 0.1)).collect();
        md.add_mesh(hull, "", merge_indexed(gr), &black);
    }
    parts.push(pv(tr(rbox(0.62, 0.03, 0.78, 0.01), 0.75, 1.852, -1.03)));
    let ex = md.add_mesh(hull, "", rbox(0.42, 0.06, 0.32, 0.02), &black);
    md.graph[ex].position = Vector3::new(0.95, 1.40, -1.88);
    rot(&mut md, ex, |e| e.x = -PI / 4.0);
    heat.push((ex, 1.0));
    // driver's hatch with four periscopes
    let dh = md.add_group(hull, "");
    md.graph[dh].position = Vector3::new(-0.62, 1.86, -1.12);
    parts.push(pv(tr(
        lathe_full(
            &[p(0.29, -0.02), pc(0.36, -0.02), p(0.365, 0.03), pc(0.35, 0.05), pc(0.29, 0.05), p(0.29, -0.02)],
            28,
        ),
        -0.62,
        1.86,
        -1.12,
    )));
    for a in [-0.9, -0.3, 0.3, 0.9] {
        let pe = md.add_mesh(dh, "", rbox(0.13, 0.08, 0.06, 0.012), &glass);
        md.graph[pe].position = Vector3::new(m::sin(a) * 0.3, 0.06, -m::cos(a) * 0.3);
        rot(&mut md, pe, |e| e.y = -a);
        glass_in.push(pe);
    }
    let d_hatch = md.add_group(dh, "");
    md.graph[d_hatch].position = Vector3::new(0.0, 0.05, 0.18);
    md.add_mesh(
        d_hatch,
        "",
        pv(tr(
            lathe_full(&[p(0.0, 0.0), pc(0.28, 0.0), p(0.28, 0.025), p(0.22, 0.045), p(0.0, 0.05)], 24),
            0.0,
            0.0,
            -0.18,
        )),
        &paint_m,
    );
    // cargo hatch
    if !m741 {
        parts.push(pv(tr(rbox(1.7, 0.03, 1.55, 0.012), 0.0, 1.865, 1.45)));
    }
    let cargo = md.add_group(hull, "");
    md.graph[cargo].position = Vector3::new(0.0, 1.88, 2.22);
    md.add_mesh(cargo, "", pv(tr(rbox(1.6, 0.05, 1.45, 0.015), 0.0, 0.0, -0.72)), &paint_m);
    for x in [-0.5, 0.5] {
        md.add_mesh(cargo, "", tube([x - 0.1, 0.03, -1.2], [x + 0.1, 0.03, -1.2], 0.012, 0.012, 6, true), &steel);
    }
    // ramp
    let ramp = md.add_group(hull, "ramp");
    md.graph[ramp].position = Vector3::new(RAMP_HINGE[0], RAMP_HINGE[1], RAMP_HINGE[2]);
    let mut rp = vec![
        pv(tr(rbox(1.86, 1.3, 0.06, 0.02), 0.0, 0.65, 0.0)),
        pv(tr(rbox(0.62, 1.02, 0.03, 0.012), 0.42, 0.72, 0.04)),
    ];
    for x in [-0.75, 0.75] {
        let mut h = lathe_full(&[p(0.0, -0.06), pc(0.05, -0.06), pc(0.05, 0.06), p(0.0, 0.06)], 10);
        h.rotate_z(PI / 2.0);
        h.translate(x, 0.02, 0.0);
        rp.push(pv(h));
    }
    md.add_mesh(ramp, "", merge_indexed(rp), &paint_m);
    md.add_mesh(ramp, "", tr(rbox(0.06, 0.12, 0.03, 0.008), 0.18, 0.75, 0.065), &steel);
    let st = stencil(&mut sn, &format!("{unit}  {veh}"), 512, 64);
    decal(&mut md, &mut cv, ramp, st, 0.9, 0.11, Vector3::new(-0.4, 1.05, 0.04), 0.0, 0.0);
    // trim vane
    let vane = md.add_group(hull, "");
    md.graph[vane].position = Vector3::new(VANE_HINGE[0], VANE_HINGE[1], VANE_HINGE[2]);
    let vane_m = lm(&mut md, Some(0x6a6a46), &Opts::default(), Rk::Role("flat"));
    md.add_mesh(
        vane,
        "",
        paint_verts(tr(rbox(2.2, 0.03, 1.12, 0.012), 0.0, 0.0, 0.56), |ctr, _| {
            camo_color(ctr.x, ctr.y + 5.0, ctr.z - 3.0, seed)
        }),
        &paint_m,
    );
    {
        let mut vg = vec![tr(rbox(2.25, 0.05, 0.05, 0.015), 0.0, 0.02, 1.1)];
        for x in [-0.35, 0.35] {
            vg.push(tube([x, 0.02, 0.35], [x, 0.02, 0.65], 0.012, 0.012, 6, true));
        }
        md.add_mesh(vane, "", merge_indexed(vg), &vane_m);
    }
    // commander's cupola + M2HB
    let pivot = ngc_ground::armor::m113::MG_PIVOT;
    let cup = md.add_group(hull, "");
    md.graph[cup].position = Vector3::new(pivot[0], 1.85, pivot[2]);
    md.add_mesh(
        cup,
        "",
        pv(lathe_full(
            &[
                p(0.36, 0.0),
                pc(0.49, 0.0),
                p(0.49, 0.03),
                p(0.475, 0.22),
                pc(0.45, 0.25),
                p(0.38, 0.27),
                pc(0.36, 0.27),
                p(0.36, 0.0),
            ],
            32,
        )),
        &paint_m,
    );
    {
        let vb: Vec<BufferGeometry> = (0..5)
            .map(|k| {
                let a = (k as f64 - 2.0) * 0.6;
                placed(
                    rbox(0.13, 0.07, 0.03, 0.008),
                    m::sin(a) * 0.475,
                    0.13,
                    -m::cos(a) * 0.475,
                    0.05,
                    -a,
                    0.0,
                    Order::YXZ,
                )
            })
            .collect();
        let vbm = md.add_mesh(cup, "", merge_indexed(vb), &glass);
        glass_in.push(vbm);
    }
    let mg = md.add_group(cup, "");
    md.graph[mg].position = Vector3::new(0.0, 0.42, -0.05);
    let mg_el = md.add_group(mg, "");
    let can = lm(&mut md, Some(0x4a4a32), &Opts { flat_shading: Some(false), ..Opts::default() }, Rk::Role("flat"));
    let m2 =
        mggeo::build_m2hb(&mut md, mg_el, &GunMats { metal: black.clone(), dark: Some(steel.clone()), can: Some(can) });
    md.graph[m2.group].position.z = 0.05;
    md.add_mesh(mg, "", cyl_y(0.03, 0.3, 8.0, 0.0, -0.15, 0.0), &steel_p);
    let c_hatch = md.add_group(cup, "");
    md.graph[c_hatch].position = Vector3::new(0.0, 0.28, 0.3);
    md.add_mesh(
        c_hatch,
        "",
        pv(tr(
            lathe_full(&[p(0.0, 0.0), pc(0.37, 0.0), p(0.37, 0.025), p(0.3, 0.05), p(0.0, 0.056)], 28),
            0.0,
            0.0,
            -0.3,
        )),
        &paint_m,
    );
    // antennas
    for (x, z) in [(-1.05, 1.9), (1.05, -0.9)] {
        let a = md.add_mesh(hull, "", cyl_y(0.011, 2.6, 4.0, 0.0, 1.3, 0.0), &black);
        md.graph[a].position = Vector3::new(x, 1.85, z);
        rot(&mut md, a, |e| e.x = 0.1);
        md.add_mesh(hull, "", cyl_y(0.045, 0.1, 10.0, x, 1.9, z), &steel_p);
    }
    // M243 smoke grenade dischargers
    {
        let mut sm = Vec::new();
        for s in [-1.0, 1.0] {
            for k in 0..4 {
                let mut l = lathe_full(
                    &[
                        p(0.0, -0.1),
                        pc(0.042, -0.1),
                        pc(0.042, 0.09),
                        p(0.047, 0.1),
                        pc(0.032, 0.1),
                        pc(0.032, 0.05),
                        p(0.0, 0.05),
                    ],
                    10,
                );
                l.rotate_x(-PI / 2.0);
                sm.push(placed(
                    l,
                    s * (1.08 - (k % 2) as f64 * 0.09),
                    1.92 + (k / 2) as f64 * 0.09,
                    -1.35,
                    0.5,
                    -s * 0.6,
                    0.0,
                    Order::XYZ,
                ));
            }
        }
        md.add_mesh(hull, "", merge_indexed(sm), &steel_p);
    }
    {
        let tc: Vec<BufferGeometry> = (0..3)
            .map(|k| {
                let mut t = torus_geometry(0.2 - k as f64 * 0.015, 0.02, 6.0, 18.0, TAU);
                t.rotate_x(PI / 2.0);
                t.translate(-0.85, 1.87 + k as f64 * 0.025, 1.3);
                t
            })
            .collect();
        md.add_mesh(hull, "", merge_indexed(tc), &steel);
    }
    let hull_mesh = md.add_mesh(hull, "hullShell", merge_indexed(parts), &paint_m);
    shell.push(hull_mesh);
    let st = stencil(&mut sn, unit, 256, 64);
    decal(&mut md, &mut cv, hull, st, 0.4, 0.1, Vector3::new(-0.6, 0.82, -2.21), PI, 0.55);
    let st = stencil(&mut sn, veh, 256, 64);
    decal(&mut md, &mut cv, hull, st, 0.32, 0.08, Vector3::new(0.6, 0.82, -2.21), PI, 0.55);
    for s in [-1.0, 1.0] {
        let st = stencil(&mut sn, &veh.replacen('-', "", 1), 256, 96);
        decal(&mut md, &mut cv, hull, st, 0.5, 0.19, Vector3::new(s * (uw + 0.004), 1.45, 0.6), s * PI / 2.0, 0.0);
    }
    // ---- running gear: front sprocket, rear idler, 5 road wheels, no support rollers
    let gear_def = |s: f64| GearDef {
        x: s * t.gauge / 2.0,
        wheels: t.wheels.iter().map(|&z| (z, t.wheel_r)).collect(),
        hub_y0: t.wheel_r + t.thick,
        arm_len: 0.38,
        arm_up: 0.12,
        arm_fwd: 1.0,
        housing_in: 0.12,
        rollers: vec![],
        idler: (t.rear.z, t.rear.y, t.rear.r),
        sprocket: (t.front.z, t.front.y, t.front.r, M113_SPROCKET_TEETH),
        front_is_sprocket: true,
        pitch: t.pitch,
        width: t.width,
        thick: t.thick * 0.8,
        pads: true,
        links: t.shoes as usize,
        shocks: vec![0, 1, 4],
        disc_w: 0.09,
        disc_gap: 0.08,
    };
    let gm_ = GearMats {
        steel_p: steel_p.clone(),
        steel: steel.clone(),
        rubber: rubber.clone(),
        track_steel: track_steel.clone(),
        bright: bright.clone(),
    };
    let gear: Vec<RunningGear> =
        [-1.0, 1.0].iter().map(|&s| build_running_gear(&mut md, hull, gear_def(s), &gm_, s)).collect();
    if m741 {
        md.graph.remove(hull, cup);
        md.graph.remove(hull, cargo);
        md.graph[root].name = "M741A1".into();
    }
    let mut api = Apc {
        model: md,
        hull,
        gear,
        shell,
        glass_in,
        cupola: cup,
        mg,
        mg_el,
        ramp,
        vane,
        hatch_driver: d_hatch,
        hatch_cupola: c_hatch,
        cargo,
        m2_muzzle: m2.muzzle,
        heat,
        canvases: cv,
    };
    api.animate(&ApcLook::default());
    api
}

impl Apc {
    /// `setInside(v)`
    pub fn set_inside(&mut self, v: bool) {
        for &g in &self.glass_in {
            self.model.graph[g].visible = !v;
        }
    }

    /// `animate(st)`: running gears, the .50 on its pintle, the ramp (from leaning with the rear face down to the
    /// ground), the vane (folded on the glacis -> standing forward of the bow), the hatches, the glass from inside.
    pub fn animate(&mut self, s: &ApcLook) {
        let md = &mut self.model;
        for i in 0..2 {
            let tv = s.travel.as_ref().map(|t| t[i].clone());
            let tp = s.track_pos.map_or(0.0, |t| t[i]);
            self.gear[i].update(md, tv.as_deref(), tp);
            self.gear[i].set_track(md, !s.thrown[i]);
        }
        rot(md, self.cupola, |e| e.y = s.mg_az);
        rot(md, self.mg_el, |e| e.x = s.mg_el);
        rot(md, self.ramp, |e| e.x = apc::RAMP_LEAN + s.ramp * (1.32 - apc::RAMP_LEAN));
        rot(md, self.vane, |e| e.x = -PI / 4.0 - s.vane * 1.31);
        rot(md, self.hatch_driver, |e| e.x = s.hatch_driver * 1.7);
        rot(md, self.hatch_cupola, |e| e.x = s.hatch_cupola * 2.6);
        rot(md, self.cargo, |e| e.x = s.hatch_cargo * 1.6);
        for &g in &self.glass_in {
            md.graph[g].visible = !s.inside;
        }
    }
}
