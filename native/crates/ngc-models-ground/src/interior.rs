//! `game/js/units/wheeled/interior.js`: the driver's place of a wheeled vehicle (`buildInterior(spec, model)`): the
//! instrument panel (a canvas plane: the dials are the renderer's to draw), its housing, the steering column and wheel
//! with the horn button and the driver's gloved hands at ten to two, his arms, the pedals, the gear lever and the other
//! levers, the parking brake; `update(look)` moves them (wheel turned by the steer, pedals pressed, the gear lever in
//! its gate, the arms re-aimed from the shoulders to the hands).

use crate::interiordraw::{self as idraw, CivSpec, Panel};
use crate::modelkit::{self as mk, CanvasTex, Look, MatOpts, add, build, builder, mat, pal};
use crate::{pos, rot};
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Vector3};
use ngc_geo::primitives::{CylinderParams, cylinder_geometry_with, plane_geometry, torus_geometry};
use ngc_geo::wheelkit::{box_, cyl_y, cyl_z, rod, sphere};
use ngc_geo::{Material, MaterialKind, Model};
use ngc_ground::wheeled::spec::Spec;
use std::f64::consts::PI;

/// A panel definition (`PANELS[id]`, or the civilian binnacle placed for the car): size (m), canvas size (px), centre
/// in the model frame, tilt (rad, top away), background colour.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelDef {
    pub w: f64,
    pub h: f64,
    pub px: [u32; 2],
    pub at: [f64; 3],
    pub tilt: f64,
    pub bg: &'static str,
}

/// `LAYOUT[id].wheel`: centre, radius, column tilt, spokes, the column's foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelDef {
    pub c: [f64; 3],
    pub r: f64,
    pub tilt: f64,
    pub spokes: usize,
    pub col: [f64; 3],
}

/// `LAYOUT[id].pedals`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PedalDef {
    pub x: [f64; 3],
    pub y: f64,
    pub z: f64,
    pub len: f64,
}

/// A lever (`LAYOUT[id].levers[]`): id ('fwd' | 'range' | 'park'), base, length, its positions ([dx, dz] at the knob:
/// fwd and park `on` / `off`, range `H` / `N` / `L`), knob colour.
#[derive(Clone, Debug, PartialEq)]
pub struct LeverDef {
    pub id: &'static str,
    pub base: [f64; 3],
    pub len: f64,
    pub on: Option<[f64; 2]>,
    pub off: Option<[f64; 2]>,
    pub h: Option<[f64; 2]>,
    pub n: Option<[f64; 2]>,
    pub l: Option<[f64; 2]>,
    pub knob: u32,
}

/// The parking brake: a T-handle under the dash (`tee`) or a lever (`lever`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkDef {
    pub tee: bool,
    pub at: [f64; 3],
}

/// `LAYOUT[id]` (or the one derived from the driver's seat).
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub panel_at: Option<[f64; 3]>,
    pub panel_tilt: Option<f64>,
    pub panel_w: Option<f64>,
    pub wheel: WheelDef,
    pub pedals: PedalDef,
    pub floor: f64,
    pub shifter_base: [f64; 3],
    pub shifter_len: f64,
    /// the gate: gear key ('R', '0'..'5') -> [dx, dz]
    pub gate: Vec<(&'static str, [f64; 2])>,
    pub levers: Vec<LeverDef>,
    pub park: Option<ParkDef>,
}

const GATE_CAR: [(&str, [f64; 2]); 6] = [
    ("R", [0.05, 0.05]),
    ("1", [-0.05, -0.05]),
    ("2", [-0.05, 0.05]),
    ("3", [0.0, -0.05]),
    ("4", [0.0, 0.05]),
    ("0", [0.0, 0.0]),
];

fn wheel(c: [f64; 3], r: f64, tilt: f64, spokes: usize, col: [f64; 3]) -> WheelDef {
    WheelDef { c, r, tilt, spokes, col }
}

fn range_lever(base: [f64; 3], len: f64, d: f64, knob: u32) -> LeverDef {
    LeverDef {
        id: "range",
        base,
        len,
        on: None,
        off: None,
        h: Some([0.0, -d]),
        n: Some([0.0, 0.0]),
        l: Some([0.0, d]),
        knob,
    }
}

/// `LAYOUT[id]`
pub fn layout(id: &str) -> Option<Layout> {
    Some(match id {
        "m151" => Layout {
            panel_at: None,
            panel_tilt: None,
            panel_w: None,
            wheel: wheel([-0.36, 1.04, -0.21], 0.205, 0.62, 3, [-0.36, 0.86, -0.42]),
            pedals: PedalDef { x: [-0.53, -0.40, -0.25], y: 0.56, z: -0.58, len: 0.2 },
            floor: 0.445,
            shifter_base: [-0.11, 0.5, -0.20],
            shifter_len: 0.46,
            gate: vec![
                ("1", [-0.05, -0.05]),
                ("2", [-0.05, 0.05]),
                ("3", [0.0, -0.05]),
                ("4", [0.0, 0.05]),
                ("R", [0.05, -0.05]),
                ("0", [0.0, 0.0]),
            ],
            levers: vec![LeverDef {
                id: "fwd",
                base: [-0.02, 0.47, -0.16],
                len: 0.26,
                on: Some([0.0, -0.05]),
                off: Some([0.0, 0.05]),
                h: None,
                n: None,
                l: None,
                knob: 0x9a2a1a,
            }],
            park: Some(ParkDef { tee: true, at: [-0.66, 0.79, -0.37] }),
        },
        "m35" => Layout {
            panel_at: None,
            panel_tilt: None,
            panel_w: None,
            wheel: wheel([-0.48, 1.92, -1.18], 0.255, 1.0, 3, [-0.48, 1.45, -1.5]),
            pedals: PedalDef { x: [-0.66, -0.50, -0.30], y: 1.33, z: -1.4, len: 0.22 },
            floor: 1.17,
            shifter_base: [-0.12, 1.2, -1.25],
            shifter_len: 0.72,
            gate: vec![
                ("R", [-0.06, -0.06]),
                ("1", [-0.06, 0.06]),
                ("2", [0.0, -0.06]),
                ("3", [0.0, 0.06]),
                ("4", [0.06, -0.06]),
                ("5", [0.06, 0.06]),
                ("0", [0.0, 0.0]),
            ],
            levers: vec![
                range_lever([0.02, 1.2, -1.18], 0.6, 0.07, 0x1a1a1a),
                LeverDef {
                    id: "park",
                    base: [0.16, 1.2, -1.15],
                    len: 0.62,
                    on: Some([0.0, 0.08]),
                    off: Some([0.0, -0.06]),
                    h: None,
                    n: None,
                    l: None,
                    knob: 0x1a1a1a,
                },
            ],
            park: None,
        },
        "landrover" => Layout {
            panel_at: Some([0.42, 1.215, -0.495]),
            panel_tilt: Some(0.2),
            panel_w: None,
            wheel: wheel([0.42, 1.33, -0.25], 0.215, 0.78, 3, [0.42, 1.05, -0.65]),
            pedals: PedalDef { x: [0.27, 0.42, 0.56], y: 0.82, z: -0.58, len: 0.2 },
            floor: 0.76,
            shifter_base: [0.06, 0.78, -0.33],
            shifter_len: 0.55,
            gate: vec![
                ("R", [-0.06, -0.06]),
                ("1", [-0.06, 0.06]),
                ("2", [0.0, -0.06]),
                ("3", [0.0, 0.06]),
                ("4", [0.06, -0.06]),
                ("0", [0.0, 0.0]),
            ],
            levers: vec![range_lever([-0.06, 0.78, -0.30], 0.42, 0.05, 0xd8c020)],
            park: Some(ParkDef { tee: false, at: [-0.14, 0.78, -0.25] }),
        },
        "hilux" => Layout {
            panel_at: Some([0.38, 1.0, -0.492]),
            panel_tilt: Some(0.25),
            panel_w: None,
            wheel: wheel([0.38, 1.10, -0.30], 0.19, 0.55, 2, [0.38, 0.95, -0.58]),
            pedals: PedalDef { x: [0.24, 0.37, 0.50], y: 0.72, z: -0.66, len: 0.17 },
            floor: 0.64,
            shifter_base: [0.02, 0.66, -0.28],
            shifter_len: 0.45,
            gate: GATE_CAR.to_vec(),
            levers: vec![range_lever([-0.08, 0.66, -0.25], 0.32, 0.05, 0x1a1a1a)],
            park: Some(ParkDef { tee: true, at: [0.62, 0.86, -0.50] }),
        },
        "beetle" => Layout {
            panel_at: Some([-0.28, 1.04, -0.552]),
            panel_tilt: Some(0.15),
            panel_w: Some(0.30),
            wheel: wheel([-0.33, 1.0, -0.32], 0.2, 0.42, 2, [-0.33, 0.85, -0.75]),
            pedals: PedalDef { x: [-0.44, -0.33, -0.21], y: 0.44, z: -0.98, len: 0.16 },
            floor: 0.36,
            shifter_base: [0.0, 0.40, -0.42],
            shifter_len: 0.42,
            gate: GATE_CAR.to_vec(),
            levers: vec![],
            park: Some(ParkDef { tee: false, at: [0.0, 0.42, -0.2] }),
        },
        "lada" => Layout {
            panel_at: Some([-0.35, 0.88, -0.472]),
            panel_tilt: Some(0.25),
            panel_w: None,
            wheel: wheel([-0.35, 0.93, -0.27], 0.19, 0.55, 2, [-0.35, 0.80, -0.55]),
            pedals: PedalDef { x: [-0.47, -0.35, -0.22], y: 0.45, z: -0.75, len: 0.16 },
            floor: 0.36,
            shifter_base: [0.0, 0.42, -0.32],
            shifter_len: 0.4,
            gate: GATE_CAR.to_vec(),
            levers: vec![],
            park: Some(ParkDef { tee: false, at: [0.0, 0.42, -0.10] }),
        },
        _ => return None,
    })
}

/// The layout a vehicle without one of its own gets, derived from the driver's seat.
fn derived_layout(id: &str, at: [f64; 3]) -> Layout {
    let dx = at[0];
    let k = if dx < 0.0 { 1.0 } else { -1.0 };
    Layout {
        panel_at: None,
        panel_tilt: None,
        panel_w: None,
        wheel: wheel(
            [dx, at[1] + 0.40, at[2] - 0.40],
            0.19,
            0.45,
            if id == "beetle" { 2 } else { 3 },
            [dx, at[1] + 0.22, at[2] - 0.78],
        ),
        pedals: PedalDef { x: [dx - 0.16, dx - 0.03, dx + 0.12], y: at[1] - 0.02, z: at[2] - 0.82, len: 0.17 },
        floor: at[1] - 0.25,
        shifter_base: [dx + 0.32 * k, at[1] - 0.18, at[2] - 0.38],
        shifter_len: 0.42,
        gate: GATE_CAR.to_vec(),
        levers: vec![],
        park: Some(ParkDef { tee: false, at: [dx + 0.36 * k, at[1] - 0.1, at[2] - 0.05] }),
    }
}

/// `PANELS[id]` for the military vehicles (None: a car's binnacle).
pub fn panel(id: &str) -> Option<PanelDef> {
    match id {
        "m151" => {
            Some(PanelDef { w: 1.40, h: 0.22, px: [1104, 240], at: [0.0, 0.875, -0.405], tilt: 0.22, bg: "#3d4229" })
        }
        "m35" => {
            Some(PanelDef { w: 1.42, h: 0.28, px: [1280, 252], at: [-0.22, 1.56, -1.74], tilt: 0.35, bg: "#3d4229" })
        }
        _ => None,
    }
}

/// A lever as built: the pivot (tilts to the gate position), its length, its definition.
#[derive(Clone, Debug)]
pub struct Lever {
    pub def: LeverDef,
    pub piv: ObjId,
}

/// What `buildInterior` returns.
#[derive(Clone, Debug)]
pub struct Interior {
    pub group: ObjId,
    pub civ: bool,
    pub spec_id: &'static str,
    pub turns: f64,
    pub eye: [f64; 3],
    pub layout: Layout,
    pub panel_def: PanelDef,
    /// the instrument panel (a plane carrying `canvas`)
    pub panel: ObjId,
    pub canvas: CanvasTex,
    pub wheel_pivot: ObjId,
    pub wheel_g: ObjId,
    pub horn_btn: ObjId,
    pub hands: [ObjId; 2],
    /// (upper arm, forearm) left then right
    pub arms: [(ObjId, ObjId); 2],
    /// the pedal pivots: clutch, brake, accelerator
    pub pedals: Vec<ObjId>,
    /// each pedal's arm (its box's height is the pedal length: cabin.js puts the feet at its end)
    pub pedal_arms: Vec<ObjId>,
    pub shifter: ObjId,
    pub levers: Vec<Lever>,
    pub park_g: Option<ObjId>,
    /// the material keys of the gloves and sleeves (own copies: `setDriver` recolours them)
    pub glove: String,
    pub sleeve: String,
    /// which panel drawing (`PANELS.m151` | `.m35` | `.civ` with the car's spec)
    pub panel_kind: Panel,
    /// the look the panel was last drawn from (the build's first drawing: fuel 1, temp 20, battery 1, the rest 0)
    pub panel_look: Look,
    /// `tDraw`: seconds to the next redraw while inside
    pub t_draw: f64,
}

/// `buildInterior(spec, model)`: adds the group `interior` to the model's root.
pub fn build_interior(spec: &Spec, md: &mut Model) -> Interior {
    let root = md.root;
    let g = md.add_group(root, "interior");
    let pdef = panel(spec.id);
    let civ = pdef.is_none();
    let drv = spec.seats.iter().find(|s| s.role == "driver").expect("a driver's seat");
    let (dx, at, eye) = (drv.at[0], drv.at, drv.eye);
    let l0 = layout(spec.id).unwrap_or_else(|| derived_layout(spec.id, at));
    let nvc = MatOpts::NO_VC;
    let blk = mat(md, pal::BLACK, &nvc);
    let steel_d = mat(md, pal::STEEL_DARK, &nvc);
    let od = mat(md, if civ { 0x2a2826 } else { pal::OD }, &nvc);
    let rubber = mat(md, 0x151514, &nvc);
    let mut b = builder(None);
    // ---- instrument panel canvas
    let pd = match pdef {
        Some(p) => p,
        None => {
            let w = l0.panel_w.unwrap_or(0.42);
            PanelDef {
                w,
                h: w * 0.16 / 0.42,
                px: [672, 256],
                at: l0.panel_at.unwrap_or([dx, at[1] + 0.47, at[2] - 0.62]),
                tilt: l0.panel_tilt.unwrap_or(0.25),
                bg: "#141412",
            }
        }
    };
    let canvas = CanvasTex {
        key: format!("interior.{}", spec.id),
        width: pd.px[0],
        height: pd.px[1],
        recipe: format!(
            "interior.js PANELS.{}: background {}, the live gauges (drawn ~12 Hz from the look)",
            if civ { "civ" } else { spec.id },
            pd.bg
        ),
        draw: crate::canvas::Draw::Live,
    };
    let panel_m = md.add_material(Material {
        kind: MaterialKind::Lambert,
        map: Some(canvas.key.clone()),
        emissive: Color::from_hex(0xffffff as f64),
        emissive_map: Some(canvas.key.clone()),
        emissive_intensity: 0.18,
        ..Material::default()
    });
    let panel = md.add_mesh(g, "panel", plane_geometry(pd.w, pd.h, 1.0, 1.0), &panel_m);
    pos(md, panel, pd.at[0], pd.at[1], pd.at[2]);
    rot(md, panel, |e| e.x = -pd.tilt);
    // the panel's housing
    let tm = Matrix4::make_rotation_x(-pd.tilt);
    if civ {
        let mut a = box_(pd.w + 0.03, pd.h + 0.03, 0.012, 0.0, 0.0, -0.008, 0.0, 0.0, 0.0);
        a.apply_matrix4(&tm);
        a.translate(pd.at[0], pd.at[1], pd.at[2]);
        add(md, &mut b, a, &od);
        let mut c = box_(pd.w + 0.04, 0.012, 0.07, 0.0, pd.h / 2.0 + 0.012, 0.03, 0.0, 0.0, 0.0);
        c.apply_matrix4(&tm);
        c.translate(pd.at[0], pd.at[1], pd.at[2]);
        add(md, &mut b, c, &od);
    } else {
        let mut a = box_(pd.w + 0.03, pd.h + 0.03, 0.02, 0.0, 0.0, -0.012, 0.0, 0.0, 0.0);
        a.apply_matrix4(&tm);
        a.translate(pd.at[0], pd.at[1], pd.at[2]);
        add(md, &mut b, a, &od);
    }
    // ---- steering column + wheel
    let w0 = l0.wheel;
    let wc = Vector3::new(w0.c[0], w0.c[1], w0.c[2]);
    let col_a = Vector3::new(w0.col[0], w0.col[1], w0.col[2]);
    add(md, &mut b, rod(col_a, wc.lerp(col_a, 0.08), 0.05, 8.0), &steel_d);
    let wheel_pivot = md.add_group(g, "");
    md.graph[wheel_pivot].position = wc;
    rot(md, wheel_pivot, |e| e.x = w0.tilt);
    let wheel_g = md.add_group(wheel_pivot, "");
    {
        let mut t = torus_geometry(w0.r, 0.014, 6.0, 28.0, 2.0 * PI);
        t.rotate_x(PI / 2.0);
        md.add_mesh(wheel_g, "", t, &blk);
    }
    md.add_mesh(wheel_g, "", cyl_y(0.04, 0.05, 0.0, -0.01, 0.0, 10.0, 0.04), &blk);
    for k in 0..w0.spokes {
        let a = if w0.spokes == 2 { [0.28, PI - 0.28][k] } else { [PI / 2.0, PI - 0.15, 0.15][k] };
        let ng = ngc_core::jsmath::cos(a) * w0.r;
        let ns = ngc_core::jsmath::sin(a) * w0.r;
        md.add_mesh(wheel_g, "", rod(Vector3::new(0.0, -0.01, 0.0), Vector3::new(ng, 0.0, ns), 0.016, 0.0), &blk);
    }
    let horn_m = mat(md, if civ { 0x8a2a1a } else { 0x2a2a28 }, &nvc);
    let horn_btn = md.add_mesh(wheel_g, "", cyl_y(0.03, 0.02, 0.0, 0.02, 0.0, 10.0, 0.03), &horn_m);
    // gloved hands at ten to two: own copies of the materials (setDriver recolours them)
    let glove = {
        let mut m = mk::mat_material(if civ { 0x7a5a40 } else { 0x3a3626 }, &nvc);
        m.key = format!("{}#glove", m.key);
        md.add_material(m)
    };
    let sleeve = {
        let mut m = mk::mat_material(if civ { 0x3a4a6a } else { 0x4a5232 }, &nvc);
        m.key = format!("{}#sleeve", m.key);
        md.add_material(m)
    };
    let hands = [-1.0, 1.0].map(|s: f64| {
        let h = md.add_group(wheel_g, "");
        let a = -PI / 2.0 + s * 1.05;
        pos(md, h, ngc_core::jsmath::cos(a) * w0.r, 0.01, ngc_core::jsmath::sin(a) * w0.r);
        let mut sg = sphere(0.045, 0.0, 0.0, 0.0, 8.0, 6.0);
        sg.scale(1.0, 0.75, 1.3);
        md.add_mesh(h, "", sg, &glove);
        h
    });
    let seg = |md: &mut Model, r0: f64, r1: f64| {
        let mut c = cylinder_geometry_with(CylinderParams {
            radius_top: r1,
            radius_bottom: r0,
            height: 1.0,
            radial_segments: 7.0,
            ..Default::default()
        });
        c.rotate_x(PI / 2.0);
        md.add_mesh(g, "", c, &sleeve)
    };
    let arms = [0, 1].map(|_| {
        let up = seg(md, 0.045, 0.038);
        let fore = seg(md, 0.036, 0.03);
        (up, fore)
    });
    // ---- pedals: clutch, brake, accelerator
    let p0 = l0.pedals;
    let mut pedals = Vec::new();
    let mut pedal_arms = Vec::new();
    for (i, &x) in p0.x.iter().enumerate() {
        let piv = md.add_group(g, "");
        pos(md, piv, x, p0.y + p0.len * 0.8, p0.z);
        let arm = md.add_mesh(piv, "", box_(0.025, p0.len, 0.025, 0.0, -p0.len / 2.0, 0.0, 0.0, 0.0, 0.0), &steel_d);
        let (pw, ph) = if i == 2 { (0.07, 0.13) } else { (0.08, 0.07) };
        md.add_mesh(piv, "", box_(pw, ph, 0.02, 0.0, -p0.len, 0.01, 0.0, 0.0, 0.0), &rubber);
        pedals.push(piv);
        pedal_arms.push(arm);
    }
    // ---- gear lever and the other levers
    let lever =
        |md: &mut Model, b: &mut ngc_geo::wheelkit::Builder, base: [f64; 3], len: f64, knob: u32, knob_r: f64| {
            let piv = md.add_group(g, "");
            pos(md, piv, base[0], base[1], base[2]);
            md.add_mesh(piv, "", cyl_y(0.011, len, 0.0, len / 2.0, 0.0, 6.0, 0.011), &steel_d);
            let km = mat(md, knob, &nvc);
            md.add_mesh(piv, "", sphere(knob_r, 0.0, len, 0.0, 10.0, 8.0), &km);
            add(md, b, cyl_y(0.05, 0.04, base[0], base[1] + 0.01, base[2], 10.0, 0.05), &rubber);
            piv
        };
    let shifter = lever(md, &mut b, l0.shifter_base, l0.shifter_len, 0x161616, 0.028);
    let levers: Vec<Lever> = l0
        .levers
        .iter()
        .map(|l| Lever { def: l.clone(), piv: lever(md, &mut b, l.base, l.len, l.knob, 0.024) })
        .collect();
    let mut park_g = None;
    if let Some(p) = l0.park {
        if p.tee {
            let pg = md.add_group(g, "");
            pos(md, pg, p.at[0], p.at[1], p.at[2]);
            md.add_mesh(pg, "", cyl_z(0.008, 0.16, 0.0, 0.0, 0.08, 6.0, 0.008), &steel_d);
            md.add_mesh(pg, "", box_(0.1, 0.022, 0.022, 0.0, 0.0, 0.16, 0.0, 0.0, 0.0), &blk);
            park_g = Some(pg);
        } else {
            let pg = lever(md, &mut b, p.at, 0.22, 0x1a1a1a, 0.02);
            rot(md, pg, |e| e.x = 0.9);
            park_g = Some(pg);
        }
    }
    build(md, &mut b, g, "interiorStatic");
    Interior {
        group: g,
        civ,
        spec_id: spec.id,
        turns: spec.steer_turns,
        eye,
        layout: l0,
        panel_def: pd,
        panel,
        canvas,
        wheel_pivot,
        wheel_g,
        horn_btn,
        hands,
        arms,
        pedals,
        pedal_arms,
        shifter,
        levers,
        park_g,
        glove,
        sleeve,
        panel_kind: if civ {
            Panel::Civ(CivSpec { id: spec.id, vmax: spec.published.vmax, aircooled: spec.engine.aircooled })
        } else if spec.id == "m35" {
            Panel::M35
        } else {
            Panel::M151
        },
        panel_look: Look { fuel: 1.0, temp: 20.0, battery: 1.0, range: 'H', ..Look::default() },
        t_draw: 0.0,
    }
}

impl Interior {
    /// `setDriver(on, colours)`: the hands and arms shown only when somebody drives; the glove and sleeve colours.
    pub fn set_driver(&self, md: &mut Model, on: bool, colours: Option<(u32, u32)>) {
        for h in self.hands {
            md.graph[h].visible = on;
        }
        for (up, fore) in self.arms {
            md.graph[up].visible = on;
            md.graph[fore].visible = on;
        }
        if let Some((gl, sl)) = colours {
            md.material_mut(&self.glove).unwrap().color = Color::from_hex(gl as f64);
            md.material_mut(&self.sleeve).unwrap().color = Color::from_hex(sl as f64);
        }
    }

    /// `update(look, dt, inside)`: wheel (steer -1..1 = half the lock-to-lock turns either way), horn button, pedals,
    /// gear lever in its gate, the other levers, the parking brake, the arms from the shoulders to the hands. (The
    /// gauge faces are redrawn ~12 Hz while `inside`: the renderer's, from the same look.)
    pub fn update(&self, md: &mut Model, look: &Look) {
        let turns = if self.turns != 0.0 && !self.turns.is_nan() { self.turns } else { 3.5 };
        rot(md, self.wheel_g, |e| e.y = -look.steer * turns * PI);
        md.graph[self.horn_btn].position.y = if look.horn { 0.005 } else { 0.02 };
        rot(md, self.pedals[0], |e| e.x = -look.clutch * 0.55);
        rot(md, self.pedals[1], |e| e.x = -look.brake * 0.45);
        rot(md, self.pedals[2], |e| e.x = -look.throttle * 0.4);
        let gk = if look.gear < 0 { "R".to_string() } else { look.gear.to_string() };
        let gate_of = |k: &str| {
            self.layout
                .gate
                .iter()
                .find(|(g, _)| *g == k)
                .or_else(|| self.layout.gate.iter().find(|(g, _)| *g == "0"))
                .unwrap()
                .1
        };
        let [gx, gz] = gate_of(&gk);
        let sl = self.layout.shifter_len;
        md.graph[self.shifter].set_rotation(Euler::new(gz / sl * 3.0, 0.0, -gx / sl * 3.0, Order::XYZ));
        for l in &self.levers {
            let d = &l.def;
            let p = match d.id {
                "fwd" => {
                    if look.fwd {
                        d.on.unwrap()
                    } else {
                        d.off.unwrap()
                    }
                }
                "range" => match look.range {
                    'N' => d.n,
                    'L' => d.l,
                    _ => d.h,
                }
                .or(d.h)
                .unwrap(),
                "park" => {
                    if look.handbrake != 0.0 && !look.handbrake.is_nan() {
                        d.on.unwrap()
                    } else {
                        d.off.unwrap()
                    }
                }
                _ => [0.0, 0.0],
            };
            let order = md.graph[l.piv].rotation().order;
            md.graph[l.piv].set_rotation(Euler::new(p[1] / d.len * 3.0, 0.0, -p[0] / d.len * 3.0, order));
        }
        let hb = look.handbrake != 0.0 && !look.handbrake.is_nan();
        if let (Some(pg), Some(p)) = (self.park_g, self.layout.park) {
            if p.tee {
                md.graph[pg].position.z = p.at[2] + if hb { 0.12 } else { 0.0 };
            } else {
                rot(md, pg, |e| e.x = if hb { 0.2 } else { 0.9 });
            }
        }
        // arms from the shoulders to the hands
        md.graph.update_matrix_world(self.group, true);
        let eye = self.eye;
        for k in 0..2 {
            let s = if k == 1 { 1.0 } else { -1.0 };
            let a = Vector3::new(eye[0] + s * 0.19, eye[1] - 0.32, eye[2] + 0.06);
            let bw = md.graph.get_world_position(self.hands[k]);
            let b = md.graph.world_to_local(self.group, bw);
            let mut el = a.lerp(b, 0.55);
            el.y -= 0.14;
            el.x += s * 0.1;
            el.z += 0.04;
            self.limb(md, self.arms[k].0, a, el);
            self.limb(md, self.arms[k].1, el, b);
        }
    }

    /// `limb(m, a, b)`: a segment from a to b (the interior frame), aimed with lookAt at b in the world.
    /// `update(look, dt, inside)` whole: [`Interior::update`], then the gauge faces (`tDraw -= dt`; while `inside`
    /// and due, every 1/12 s, the panel is redrawn from this look). Returns true when it was: the program then
    /// draws [`Interior::canvas_names`] again.
    pub fn update_live(&mut self, md: &mut Model, look: &Look, dt: f64, inside: bool) -> bool {
        self.update(md, look);
        self.t_draw -= dt;
        if inside && self.t_draw <= 0.0 {
            self.t_draw = 1.0 / 12.0;
            self.panel_look = look.clone();
            return true;
        }
        false
    }

    /// The panel's one canvas texture (`interior.<id>`).
    pub fn canvas_names(&self) -> Vec<String> {
        vec![self.canvas.key.clone()]
    }

    /// The background canvas (not a texture: the panel draws it under its gauges): the panel colour, the paint wear
    /// (`rnd` is its `Math.random`), the plates.
    pub fn draw_background(&self, measure: &ngc_canvas::Measure, rnd: &mut dyn FnMut() -> f64) -> ngc_canvas::Tape {
        let [w, h] = self.panel_def.px;
        let mut x = ngc_canvas::Ctx2d::with_measure(w, h, measure.clone());
        idraw::draw_background(&mut x, self.panel_kind, self.panel_def.bg, rnd);
        x.into_tape()
    }

    /// The panel as it was last drawn: `ctx.drawImage(bgc, 0, 0)` with `bg` (from [`Interior::draw_background`]),
    /// then the gauges from `look`.
    pub fn draw_panel(
        &self,
        measure: &ngc_canvas::Measure,
        bg: &std::sync::Arc<ngc_canvas::Tape>,
        look: &Look,
    ) -> ngc_canvas::Tape {
        let [w, h] = self.panel_def.px;
        let mut x = ngc_canvas::Ctx2d::with_measure(w, h, measure.clone());
        x.draw_image(bg, 0.0, 0.0);
        idraw::draw_live(&mut x, self.panel_kind, look);
        x.into_tape()
    }

    /// The named canvas now (the panel from the look of its last redraw), the background's wear from `rnd`.
    pub fn draw_canvas_with(
        &self,
        name: &str,
        measure: &ngc_canvas::Measure,
        rnd: &mut dyn FnMut() -> f64,
    ) -> Option<ngc_canvas::Tape> {
        if name != self.canvas.key {
            return None;
        }
        let bg = std::sync::Arc::new(self.draw_background(measure, rnd));
        Some(self.draw_panel(measure, &bg, &self.panel_look))
    }

    /// [`Interior::draw_canvas_with`] with a fixed generator for the wear (Mulberry32 seeded 1980).
    pub fn draw_canvas(&self, name: &str, measure: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
        let mut g = ngc_core::rng::Mulberry32::new(1980);
        self.draw_canvas_with(name, measure, &mut || g.next_f64())
    }

    fn limb(&self, md: &mut Model, m: ObjId, a: Vector3, b: Vector3) {
        md.graph[m].position = a.add(b).multiply_scalar(0.5);
        md.graph[m].scale = Vector3::new(1.0, 1.0, a.distance_to(b));
        let sh = md.graph.local_to_world(self.group, b);
        md.graph.look_at(m, sh);
    }
}
