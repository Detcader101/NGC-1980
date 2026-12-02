//! `game/js/units/air/tomcatmodel.js`: the F-14A Tomcat exterior (F-14A-95-GR BuNo 160382 of VF-84 "Jolly Rogers",
//! September 1980), lofted from the traced NASA drawings (crate::tomcatgeo), as data.
//!
//! [`build_tomcat_model`] returns a [`Tomcat`]: the [`Model`] (every object, mesh and material of the JS, RenderKit
//! surface on and the figure kit on: the game's defaults), the parts the animation moves, the LOD registry (renderkit
//! lod.js) and the canvas textures the decals name. [`Tomcat::animate`] is the JS `animate(A, dt, time, inside)`:
//! swing wings on the real pivots, glove vanes, slats, flaps, spoilers, differential stabilators, rudders,
//! speedbrakes, gear (nose with launch bar and doors, mains folding on a slerp), hook, canopy, TF30 nozzles (the petal
//! ring's vertices move) and afterburner, lights, the missiles on their stations, the cockpit shell.
//!
//! Local frame: +x right, +y up, nose along -z, origin at the sim's CG; ground under the static jet at y -2.37.
//!
//! Not here (the renderer's): the canvas drawings of the markings ([`Tomcat::canvases`]: tail art, modex, stencils,
//! the national insignia), the LOD dissolve shader (`rklod:<near>:<far>` patches, [`Tomcat::lods`]), RenderKit's
//! unit detail shader (`rkud2`). The two crew figures (crewfig.js, another agent's) are empty objects named `torso`
//! at their seats ([`Tomcat::crew`]).

use crate::lod::{self, LodEntry};
use crate::meshkit::{self as k, CanvasTex, v};
use crate::raycast::{Ray, intersect_objects};
use crate::tomcatgeo::{
    self as tg, Airfoil, D2R, G, Glove, TomcatGeo, Z_BOW, Z_GLASS_END, airfoil_geo, canopy_w, nacelle_at, nacelle_geo,
    outward, sill, wing_le, wing_te_out, z_lip,
};
use ngc_core::jsmath as m;
use ngc_core::three::math_utils::{clamp, smoothstep};
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Order, Quaternion, Vector3};
use ngc_geo::airkit::{self, SlabPt};
use ngc_geo::gamemats::{DetailSpec, Opts, Rk};
use ngc_geo::primitives::{
    CylinderParams, SphereParams, circle_geometry, cone_geometry, cylinder_geometry, cylinder_geometry_with,
    plane_geometry, sphere_geometry, sphere_geometry_with,
};
use ngc_geo::{BufferAttribute, BufferGeometry, Model, Side};
use std::f64::consts::PI;

/// tomcatfm.js `TOMCAT.GEAR`: nose, left main, right main contact points
pub const GEAR: [[f64; 3]; 3] = [[0.0, -2.5, -6.0], [-2.5, -2.5, 1.0], [2.5, -2.5, 1.0]];
/// tomcatfm.js `TOMCAT.HOOK_TIP`: the hook tip at the deck
pub const HOOK_TIP: [f64; 3] = [0.0, -2.35, 7.12];

/// tomcatfm.js `STATIONS`: 1A/8A glove shoulder rails (AIM-9), 1B/8B glove pylons, 3-6 the tunnel, the gun.
pub fn station(st: &str) -> [f64; 3] {
    match st {
        "1A" => [-2.56, -0.46, -1.3],
        "8A" => [2.56, -0.46, -1.3],
        "1B" => [-2.3, -0.95, -1.2],
        "8B" => [2.3, -0.95, -1.2],
        "3" => [-0.62, -1.15, -3.2],
        "6" => [0.62, -1.15, -3.2],
        "4" => [-0.62, -1.15, 1.6],
        "5" => [0.62, -1.15, 1.6],
        "gun" => [-0.95, -0.15, -8.4],
        _ => panic!("no station {st}"),
    }
}

/// `TCAT`: the model's reference points for the game.
pub struct Tcat;
impl Tcat {
    pub const L: f64 = G.length;
    pub const EYE: [f64; 3] = [0.0, 0.38, -6.87];
    pub const EYE_RIO: [f64; 3] = [0.0, 0.43, -5.64];
    pub const PIVOT: [f64; 3] = G.pivot;
    pub const HOOK_PIVOT: [f64; 3] = G.hook.pivot;
    pub const HOOK_LEN: f64 = G.hook.len;
    pub const HOOK_UP: f64 = G.hook.up;
    pub const CANOPY_HINGE: [f64; 3] = [0.0, 0.30, -2.95];
    pub const CANOPY_OPEN: f64 = 0.42;
    /// the cockpit interior (tomcatcockpit.js, built in the old frame) moves by this
    pub const COCKPIT_OFFSET: [f64; 3] = [0.0, -0.66, -1.42];
    /// `HOOK_DOWN`: the tip at the sim's hook height (deck level)
    pub fn hook_down() -> f64 {
        m::asin((G.hook.pivot[1] - HOOK_TIP[1]) / G.hook.len)
    }
}

/// The squadron art's centre and size in fin coordinates (`ART`).
const ART_Z: f64 = 6.0;
const ART_H: f64 = 1.30;
const ART_SIZE: f64 = 2.4;
/// `AIRD`: RenderKit surface detail without the generic panel grid
const AIRD: ngc_geo::gamemats::Detail = k::detail(0.08, 0.06, 1.6, 0x8f8a7c, 0x9a9ea0, 0.0, 0.14, 0x34302a);

/// The state `animate(A, dt, time, inside)` reads (`A.surf` flattened; absent fields take the JS defaults).
#[derive(Clone, Debug, PartialEq)]
pub struct TomcatLook {
    pub stab: f64,
    pub ail: f64,
    pub rud: f64,
    pub flap: f64,
    pub lef: f64,
    pub brake: f64,
    /// wing sweep (deg, `?? 20`)
    pub sweep: f64,
    pub on_ground: bool,
    /// weight on wheels, nose / left / right (`A.wow`; None: absent)
    pub wow: Option<[f64; 3]>,
    pub eas: f64,
    pub vane: f64,
    pub canopy: f64,
    /// gear position 0 up .. 1 down (`?? 1`)
    pub gear: f64,
    pub steer: f64,
    pub launch_bar: bool,
    pub hook: f64,
    /// per engine: N (fraction), nozzle (0 closed .. 1 open), afterburner (`A.eng[i]` or `A.n` / `A.nozzle` / `A.ab`)
    pub n: [f64; 2],
    pub nozzle: [f64; 2],
    pub ab: [f64; 2],
    /// `?? true`
    pub lights: bool,
    /// `A.stores`: (weapon, station, on); None: absent
    pub stores: Option<Vec<(String, String, bool)>>,
}

impl Default for TomcatLook {
    fn default() -> Self {
        TomcatLook {
            stab: 0.0,
            ail: 0.0,
            rud: 0.0,
            flap: 0.0,
            lef: 0.0,
            brake: 0.0,
            sweep: 20.0,
            on_ground: false,
            wow: None,
            eas: 0.0,
            vane: 0.0,
            canopy: 0.0,
            gear: 1.0,
            steer: 0.0,
            launch_bar: false,
            hook: 0.0,
            n: [0.0, 0.0],
            nozzle: [0.6, 0.6],
            ab: [0.0, 0.0],
            lights: true,
            stores: None,
        }
    }
}

/// One swing wing: its pivot, slat, flap, the four spoilers, the side.
#[derive(Clone, Debug)]
pub struct WingParts {
    pub pv: ObjId,
    pub slat: ObjId,
    pub flap: ObjId,
    pub spoilers: Vec<ObjId>,
    pub s: f64,
}

/// One main gear leg.
#[derive(Clone, Debug)]
pub struct MainGear {
    pub mg: ObjId,
    pub sl: ObjId,
    pub u: Vector3,
    pub k: f64,
    pub q_up: Quaternion,
    pub door: ObjId,
}

/// One TF30 nozzle and afterburner.
#[derive(Clone, Debug)]
pub struct Engine {
    pub group: ObjId,
    pub petals: ObjId,
    /// per petal vertex: index, unit x, unit y, at the exit (z > 0)
    pub base: Vec<(usize, f64, f64, bool)>,
    /// the burner face's base material (its colour glows with heat)
    pub face_m: String,
    pub fl: ObjId,
    pub outer: ObjId,
    pub core: ObjId,
    /// the shock diamonds' base material
    pub dm: String,
    pub diamonds: Vec<ObjId>,
    pub ph: f64,
}

/// The control surfaces and the fin tips (`surf`).
#[derive(Clone, Debug)]
pub struct Surf {
    pub rud_l: ObjId,
    pub rud_r: ObjId,
    pub stab_l: ObjId,
    pub stab_r: ObjId,
    pub fin_tip_l: Vector3,
    pub fin_tip_r: Vector3,
}

/// A crew figure's place (crewfig.js `crewGeometry(kind, pose, { arms, seed, detail })`: another agent's).
#[derive(Clone, Debug, PartialEq)]
pub struct CrewPlace {
    pub object: ObjId,
    pub kind: &'static str,
    pub pose: &'static str,
    pub arms: &'static str,
    pub seed: u32,
    pub detail: &'static str,
}

/// What `buildTomcatModel` returns, with the state its `animate` keeps.
pub struct Tomcat {
    pub model: Model,
    pub wings: Vec<WingParts>,
    pub surf: Surf,
    pub nose: ObjId,
    pub steer: ObjId,
    pub nose_oleo: ObjId,
    pub launch_bar: ObjId,
    /// the nose-gear door hinges and their side
    pub nose_doors: Vec<(ObjId, f64)>,
    pub mains: Vec<MainGear>,
    pub hook: ObjId,
    pub eng: Vec<Engine>,
    /// `stores`: the missiles by `w@st`, in the JS order
    pub stores: Vec<(String, ObjId)>,
    pub canopy: ObjId,
    pub windscreen: ObjId,
    pub tub: ObjId,
    /// `shell`: canopy, windscreen, tub (hidden from inside)
    pub shell: Vec<ObjId>,
    pub vanes: Vec<(ObjId, f64)>,
    pub lights: ObjId,
    pub strobes: [ObjId; 2],
    pub beacons: [ObjId; 2],
    pub speedbrake_up: ObjId,
    pub speedbrake_low: [ObjId; 2],
    pub far_wings: Vec<(ObjId, f64)>,
    /// `lodLevels`: the skins' levels (`lod[0]`, `lod[1]`, `far`)
    pub lod_levels: [ObjId; 3],
    /// the LOD registry entries this build made: the levels (`createLOD`) first, then every `detail` mesh
    pub lods: Vec<LodEntry>,
    pub crew: Vec<CrewPlace>,
    pub canvases: Vec<CanvasTex>,
    /// `nozzles`: where the exhausts start
    pub nozzles: [Vector3; 2],
    hook_a: f64,
    sweep_now: f64,
}

/// `conform(m, targets, sx, sy, lift = 0.006)`: the decal plane (w x h) subdivided, each vertex cast back along the
/// plane's normal onto the target skins (from 0.4 m out, 0.8 m far), lifted 6 mm; triangles with a vertex that missed
/// are dropped.
fn conform(model: &mut Model, mesh: ObjId, w: f64, h: f64, targets: &[ObjId], sx: f64, sy: f64) {
    let lift = 0.006;
    let mut geo = plane_geometry(w, h, sx, sy);
    let mw = model.graph[mesh].matrix_world;
    let inv = mw.invert();
    let cn = Vector3::new(0.0, 0.0, 1.0).transform_direction(&mw);
    let n = geo.position().count();
    let mut ok = vec![false; n];
    for (i, oki) in ok.iter_mut().enumerate() {
        let mut cv = geo.position().vec3(i).apply_matrix4(&mw);
        let ray = Ray { origin: cv.add_scaled_vector(cn, 0.4), direction: cn.negate() };
        let hits = intersect_objects(model, targets, &ray, 0.0, 0.8);
        *oki = !hits.is_empty();
        if let Some(hit) = hits.first() {
            cv = hit.point.add_scaled_vector(cn, lift);
        }
        cv = cv.apply_matrix4(&inv);
        geo.attribute_mut("position").unwrap().set_xyz(i, cv.x, cv.y, cv.z);
    }
    let ix = geo.index_u32().unwrap();
    let mut keep = Vec::new();
    let mut q = 0;
    while q < ix.len() {
        if ok[ix[q] as usize] && ok[ix[q + 1] as usize] && ok[ix[q + 2] as usize] {
            keep.extend_from_slice(&[ix[q], ix[q + 1], ix[q + 2]]);
        }
        q += 3;
    }
    geo.set_index(keep);
    geo.compute_bounding_sphere();
    model.scene.meshes.get_mut(&mesh).unwrap().geometry = geo;
}

fn v3(a: [f64; 3]) -> Vector3 {
    Vector3::new(a[0], a[1], a[2])
}

fn sp(a: f64, b: f64, thick: f64) -> SlabPt {
    SlabPt { a, b, thick, below: None }
}

fn mo(key: &str) -> Opts<'_> {
    Opts { rk: Rk::Role(key), ..Opts::default() }
}

fn tex_recipes(modex: u32) -> Vec<CanvasTex> {
    let c =
        |key: String, w: u32, h: u32, recipe: &str| CanvasTex { key, width: w, height: h, recipe: recipe.to_string() };
    let mut out = Vec::new();
    for s in ["L", "R"] {
        out.push(c(
            format!("tcatTailAJ{modex}{s}"),
            512,
            512,
            "VF-84 skull and crossbones (#f2f2ee, eyes / nose / teeth #121314) and the AJ tail code (bold sans-serif, \
             0.34 m tall) in fin coordinates (tomcatmodel.js tailArt; mirrored per side so both read from outside), \
             transparent background",
        ));
    }
    out.push(c(
        "starbar".into(),
        256,
        128,
        "meshkit.js drawStarBar: the 1980 national insignia (blue disc, white star, bars with a red stripe)",
    ));
    out.push(c("tcatStnavyW".into(), 256, 64, "NAVY, bold 44px sans-serif, #1b1e22, centred"));
    out.push(c(
        format!("tcatModex{modex}"),
        128,
        64,
        &format!("the modex {modex}, bold 48px sans-serif, #1b1e22, centred (+2 px down)"),
    ));
    out.push(c("tcatStnavy".into(), 256, 64, "NAVY, bold 44px sans-serif, #1b1e22, centred"));
    out.push(c("tcatStrescue".into(), 256, 64, "RESCUE, bold 22px sans-serif, #c8361c, centred"));
    out
}

/// `buildTomcatModel(side = 1, { modex = 201 })` (`side` is unused in the JS too).
pub fn build_tomcat_model(modex: u32) -> Tomcat {
    let tgeo = TomcatGeo::new();
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "tomcat".to_string();
    let p0 = G.pivot;
    let s0 = || Opts { flat_shading: Some(false), ..Opts::default() };
    let aird = || Opts {
        flat_shading: Some(false),
        rk: Rk::Spec { role: None, detail: DetailSpec::Preset(AIRD) },
        ..Opts::default()
    };
    let grey = k::m_mat(&mut md, "grey", 0xa9afb4, &aird());
    let white = k::m_mat(&mut md, "white", 0xa4aaaf, &aird());
    let radome = k::m_mat(&mut md, "radome", 0x9fa5aa, &Opts { flat_shading: Some(false), ..mo("flat") });
    let dark = k::m_mat(&mut md, "dark", 0x25282b, &s0());
    let black = k::m_mat(&mut md, "black", 0x0c0d0e, &Opts { shininess: Some(5.0), ..mo("dark") });
    let metal = k::m_mat(&mut md, "metal", 0x4c5055, &Opts { shininess: Some(50.0), ..Opts::default() });
    let gear = k::m_mat(&mut md, "gear", 0xe2e4e2, &Opts::default());
    let tyre = k::m_mat(&mut md, "tyre", 0x1b1b1b, &Opts { shininess: Some(4.0), ..mo("rubber") });
    let walk = k::m_mat(&mut md, "walk", 0x6d7277, &mo("flat"));
    let fin_m = k::m_mat(&mut md, "fin", 0x16181a, &aird());
    let cap_m = k::m_mat(&mut md, "cap", 0xe8b81a, &s0());
    let glass = k::glass_mat(&mut md, "glass", 0x8fb2c4, 0.24);
    let frame_m = k::m_mat(&mut md, "frame", 0x3a3e42, &Opts::default());
    let _crew_m = k::m_mat(&mut md, "crew", 0x4d5a3c, &mo("fabric"));
    let _helm_m = k::m_mat(&mut md, "helm", 0xeceee8, &Opts::default());
    let _visor_m = k::m_mat(&mut md, "visor", 0x1d2a33, &Opts { shininess: Some(90.0), ..mo("lamp") });
    let seat_m = k::m_mat(&mut md, "seat", 0x2c2f31, &mo("fabric"));
    let duct_m = k::m_mat(&mut md, "duct", 0x1a1c1e, &Opts { side: Some(Side::Back), ..mo("dark") });
    let liner_m = k::m_mat(
        &mut md,
        "liner",
        0x2a2c2e,
        &Opts { side: Some(Side::Double), shininess: Some(30.0), ..Opts::default() },
    );
    let mut detail_parts: Vec<ObjId> = Vec::new(); // `detail`: small parts (the JS keeps the list, unused)
    let lod0 = md.add_group(g, "skinLOD0");
    let lod1 = md.add_group(g, "skinLOD1");
    let far = md.add_group(g, "skinLOD2");
    let gw = [grey.as_str(), white.as_str()];

    // ---- fuselage and nacelles (lofts at two resolutions: lod[1] first, then lod[0])
    let lodded = |md: &mut Model, make: &dyn Fn(usize) -> BufferGeometry, mats: &[&str], name: &str| -> ObjId {
        let g0 = make(0);
        let g1 = make(1);
        k::mesh_any(md, g1, mats, lod1, name);
        k::mesh_any(md, g0, mats, lod0, name)
    };
    let fus = lodded(&mut md, &|l| tgeo.fuselage_geo(l), &[&grey, &white, &radome, &dark], "fuselage");
    let mut nacs = Vec::new();
    for s in [-1.0, 1.0] {
        nacs.push(lodded(&mut md, &|l| nacelle_geo(s, l), &gw, "nacelle"));
        // duct: the same section 6 cm in, from the lip 1.6 m down to the first compressor face
        let mut pts: Vec<f64> = Vec::new();
        let n = 16;
        for z in [0.0, 1.6] {
            for j in 0..=n {
                let ph = PI * 2.0 * j as f64 / n as f64;
                let nn = nacelle_at(-5.25 + z * 0.5);
                let cy = (nn.top + nn.bot) / 2.0;
                let a = nn.a - 0.06;
                let b = (nn.top - nn.bot) / 2.0 - 0.06;
                let sn = m::sin(ph);
                let cs = m::cos(ph);
                let y = cy + b * m::sign(cs) * m::pow(cs.abs(), 0.33);
                pts.extend_from_slice(&[
                    s * (nn.cx + a * m::sign(sn) * m::pow(sn.abs(), 0.33)),
                    y,
                    z_lip(y) + 0.03 + z,
                ]);
            }
        }
        let mut gg = BufferGeometry::new();
        gg.set_attribute("position", BufferAttribute::from_f64(&pts, 3));
        let mut ix: Vec<u32> = Vec::new();
        let n = n as u32;
        for j in 0..n {
            ix.extend_from_slice(&[j, j + 1, n + 1 + j, j + 1, n + 2 + j, n + 1 + j]);
        }
        gg.set_index(ix);
        gg.compute_vertex_normals();
        k::mesh(&mut md, gg, &duct_m, g, "intakeDuct");
        let n0 = nacelle_at(-4.4);
        let mut pg = plane_geometry(2.0 * n0.a - 0.1, n0.top - n0.bot - 0.12, 1.0, 1.0);
        pg.translate(s * n0.cx, (n0.top + n0.bot) / 2.0, -3.62);
        k::mesh(&mut md, pg, &black, g, "compressorFace");
        let ramp = k::m_mat(&mut md, "", 0x5d6268, &Opts::default());
        let bg = airkit::box_g(0.66, 0.03, 1.2, s * nacelle_at(-5.0).cx, tg::LIP_TOP[0] - 0.08, tg::LIP_TOP[1] + 0.68);
        k::mesh(&mut md, bg, &ramp, g, "intakeRamp");
    }

    // ---- gloves
    let glove_geo = |s: f64, nu: usize, nc: usize, split: bool| {
        let tc = |u: f64| Glove::t(u) / (Glove::te(u) - Glove::le(u));
        let map = |u: f64, z: f64, h: f64| [s * u, Glove::Y + h, z];
        let mut a = Airfoil::new(Glove::X0, Glove::X1, &Glove::le, &Glove::te, &tc, &map);
        a.nu = nu;
        a.nc = nc;
        a.cap1 = true;
        a.split = split;
        outward(airfoil_geo(&a))
    };
    let mut vanes = Vec::new();
    for s in [-1.0, 1.0] {
        k::mesh_multi(&mut md, glove_geo(s, 18, 16, true), &gw, g, "glove");
        let vp = md.add_group(g, "vanePivot");
        md.graph[vp].position = v(s * 1.74, Glove::Y, -4.47);
        let vg = airkit::slab(&[sp(0.0, 0.0, 0.05), sp(0.30, 2.45, 0.03), sp(0.0, 2.45, 0.03)], |a, b, w| {
            [s * a, w, b - 0.0]
        });
        detail_parts.push(k::mesh(&mut md, vg, &grey, vp, "gloveVane"));
        vanes.push((vp, s));
        let pc = k::m_mat(&mut md, "", 0x9ea4a9, &s0());
        let mut cg = cylinder_geometry(0.30, 0.34, 0.04, 16.0);
        cg.translate(s * p0[0], Glove::Y + Glove::t(p0[0]) / 2.0 - 0.005, p0[2]);
        detail_parts.push(k::mesh(&mut md, cg, &pc, g, "pivotCap"));
    }
    for s in [-1.0, 1.0] {
        for kk in [0.0, 1.0] {
            let bm = k::m_mat(&mut md, "", 0x8c9297, &s0());
            let bg = airkit::box_g(0.27, 0.006, 0.74, s * (0.89 + kk * 0.30), 0.078, -1.39);
            detail_parts.push(k::mesh(&mut md, bg, &bm, g, "bleedDoor"));
        }
    }
    // ---- the deck between the nacelles and the beaver tail
    let pl2 = |a: f64| {
        if a < 0.62 {
            5.9
        } else if a < 1.2 {
            5.9 - (a - 0.62) * 0.4
        } else {
            5.67 - (a - 1.2) * 1.2
        }
    };
    let deck_geo = |nu: usize, nc: usize| {
        let le = |u: f64| 1.2 + u.abs() * 0.2;
        let te = |u: f64| pl2(u.abs());
        let tc = |u: f64| (0.32 - 0.08 * u.abs() / 1.95) / (pl2(u.abs()) - 1.2 - u.abs() * 0.2);
        let map = |u: f64, z: f64, h: f64| [u, -0.17 + h + 0.05 * (1.0 - (z - 1.2) / 5.0), z];
        let mut a = Airfoil::new(-1.95, 1.95, &le, &te, &tc, &map);
        a.nu = nu;
        a.nc = nc;
        a.cap1 = true;
        outward(airfoil_geo(&a))
    };
    k::mesh(&mut md, deck_geo(20, 14), &grey, g, "deck");
    let beaver_geo = |nu: usize, nc: usize| {
        let le = |_u: f64| 5.3;
        let te = |u: f64| 7.62 - 0.9 * m::pow(u.abs() / 0.55, 2.0);
        let tc = |_u: f64| 0.13;
        let map = |u: f64, z: f64, h: f64| {
            [
                u * (1.0 - 0.45 * m::max(0.0, (z - 6.0) / 1.62)),
                -0.36 + h * (1.0 - 0.5 * m::max(0.0, (z - 6.0) / 1.62)),
                z,
            ]
        };
        let mut a = Airfoil::new(-0.55, 0.55, &le, &te, &tc, &map);
        a.nu = nu;
        a.nc = nc;
        a.cap1 = true;
        outward(airfoil_geo(&a))
    };
    k::mesh(&mut md, beaver_geo(10, 12), &grey, g, "beaverTail");
    let mut fd = airkit::cyl_z(0.05, 0.04, 0.45, 8.0, false);
    fd.translate(0.0, -0.34, 7.75);
    detail_parts.push(k::mesh(&mut md, fd, &metal, g, "fuelDump"));
    let sbg = airkit::slab(
        &[sp(-0.42, 6.05, 0.03), sp(0.42, 6.05, 0.03), sp(0.36, 7.25, 0.03), sp(-0.36, 7.25, 0.03)],
        |a, b, w| [a, -0.26 + w, b],
    );
    let sb_u = k::hinged(&mut md, g, sbg, &[&grey], v(-0.5, -0.26, 6.05), v(0.5, -0.26, 6.05), "speedbrakeUp");
    let mut sb_l = [g; 2];
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let sg = airkit::slab(
            &[sp(0.06, 6.05, 0.03), sp(0.42, 6.05, 0.03), sp(0.36, 7.15, 0.03), sp(0.08, 7.15, 0.03)],
            |a, b, w| [s * a, -0.47 + w, b],
        );
        sb_l[i] = k::hinged(&mut md, g, sg, &[&white], v(-0.6, -0.47, 6.05), v(0.6, -0.47, 6.05), "speedbrakeLow");
    }

    // ---- TF30 nozzles
    let nz = G.nozzle;
    let mut eng = Vec::new();
    for s in [-1.0, 1.0] {
        let e = md.add_group(g, if s < 0.0 { "engineL" } else { "engineR" });
        md.graph[e].position = v(s * nz.x, nz.y, 0.0);
        let sh =
            k::mesh(&mut md, airkit::cyl_z(nz.shroud_r, nz.shroud_r * 0.94, 0.32, 20.0, true), &metal, e, "shroud");
        md.graph[sh].position.z = nz.z0 + 0.16;
        let l = nz.len - 0.32;
        let mut pet = airkit::cyl_z(1.0, 1.0, l, 20.0, true);
        let mut base = Vec::new();
        {
            let pp = pet.attribute_mut("position").unwrap();
            for i in 0..pp.count() {
                let zz = pp.get_z(i);
                base.push((i, pp.get_x(i), pp.get_y(i), zz > 0.0));
                if zz <= 0.0 {
                    let x = pp.get_x(i) * nz.shroud_r * 0.94;
                    pp.set_x(i, x);
                    let y = pp.get_y(i) * nz.shroud_r * 0.94;
                    pp.set_component(i, 1, y);
                }
            }
        }
        let pm = k::m_mat(
            &mut md,
            "",
            0x3e4146,
            &Opts { shininess: Some(60.0), side: Some(Side::Double), ..Opts::default() },
        );
        let petals = k::mesh(&mut md, pet, &pm, e, "petals");
        md.graph[petals].position.z = nz.z0 + 0.32 + l / 2.0;
        md.scene.no_merge.insert(petals);
        let ln = k::mesh(&mut md, airkit::cyl_z(0.5, 0.5, 0.9, 16.0, true), &liner_m, e, "liner");
        md.graph[ln].position.z = nz.z0 + 0.4;
        let face_m = k::b_mat(&mut md, "", 0x000000);
        let face = k::mesh(&mut md, circle_geometry(0.52, 16.0, 0.0, 2.0 * PI), &face_m, e, "burnerFace");
        md.graph[face].position.z = nz.z0 + 0.0;
        let tcm = k::m_mat(&mut md, "", 0x1a1a1a, &Opts::default());
        let tcone = k::mesh(&mut md, airkit::cyl_z(0.17, 0.0, 0.35, 10.0, false), &tcm, e, "tailCone");
        detail_parts.push(tcone);
        md.graph[tcone].position.z = nz.z0 + 0.2;
        let mut cone = cylinder_geometry_with(CylinderParams {
            radius_top: 0.0,
            radius_bottom: 1.0,
            height: 1.0,
            radial_segments: 12.0,
            height_segments: 1.0,
            open_ended: true,
            ..Default::default()
        });
        cone.rotate_x(PI / 2.0);
        cone.translate(0.0, 0.0, 0.5);
        let fl = md.add_group(e, "burner");
        md.scene.no_merge.insert(fl);
        md.graph[fl].position.z = nz.z0 + nz.len + 0.05;
        let om = k::add_m(&mut md, "", 0xff8a3a);
        let outer = k::mesh(&mut md, cone.clone(), &om, fl, "abOuter");
        let cm = k::add_m(&mut md, "", 0x9cc2ff);
        let core = k::mesh(&mut md, cone, &cm, fl, "abCore");
        let dm = k::add_m(&mut md, "", 0xd8e8ff);
        let mut diamonds = Vec::new();
        for _ in 0..4 {
            diamonds.push(k::mesh(&mut md, sphere_geometry(1.0, 8.0, 4.0), &dm, fl, "shockDiamond"));
        }
        eng.push(Engine { group: e, petals, base, face_m, fl, outer, core, dm, diamonds, ph: s * 1.7 });
    }

    // ---- vertical tails with rudders; squadron art outside
    let vt = G.vtail;
    let v_le = |h: f64| vt.root_le + h * ((vt.tip_te - vt.tip_c) - vt.root_le) / vt.h;
    let v_te = |h: f64| vt.root_le + vt.root_tex + h * (vt.tip_te - vt.root_le - vt.root_tex) / vt.h;
    let v_hinge = |h: f64| v_te(h) - (0.95 - 0.25 * h / vt.h);
    let r0 = 0.16;
    let r1 = vt.h - 0.28;
    let mut far_k = Vec::new();
    let mut far_f = Vec::new();
    let mut onto: Vec<(ObjId, f64, f64, Vec<ObjId>, f64, f64)> = Vec::new();
    let (mut rud_l, mut rud_r, mut fin_tip_l, mut fin_tip_r) = (g, g, Vector3::ZERO, Vector3::ZERO);
    for s in [-1.0, 1.0] {
        let ss = if s < 0.0 { "L" } else { "R" };
        let map = |h: f64, z: f64, w: f64| {
            [
                s * (vt.x + h * m::sin(vt.cant) + w * m::cos(vt.cant)),
                vt.y + h * m::cos(vt.cant) - w * m::sin(vt.cant),
                z,
            ]
        };
        let tip_le = |h: f64| v_le(h) + 0.5 * vt.tip_c * m::pow(m::max(0.0, (h - (vt.h - 0.35)) / 0.35), 2.0);
        let fin = |u0: f64, u1: f64, te: &dyn Fn(f64) -> f64, nc: usize, kk: f64| {
            let tc = |_h: f64| vt.tc;
            let mut a = Airfoil::new(u0, u1, &tip_le, te, &tc, &map);
            a.nu = m::max(2.0, m::round((u1 - u0) * kk)) as usize;
            a.nc = nc;
            a.cap1 = true;
            outward(airfoil_geo(&a))
        };
        far_k.push(fin(0.0, vt.h, &v_te, 4, 2.0));
        let merged = airkit::merge(&mut [
            fin(0.0, r0, &v_te, 14, 6.0),
            fin(r0, r1, &v_hinge, 14, 6.0),
            fin(r1, vt.h - 0.30, &v_te, 14, 6.0),
        ]);
        let fin_mesh = k::mesh(&mut md, merged, &fin_m, g, &format!("fin{ss}"));
        k::mesh(&mut md, fin(vt.h - 0.30, vt.h, &v_te, 14, 6.0), &cap_m, g, &format!("finCap{ss}"));
        let rtc = |h: f64| vt.tc * 0.6 * (v_te(h) - v_le(h)) / (v_te(h) - v_hinge(h));
        let mut ra = Airfoil::new(r0, r1, &v_hinge, &v_te, &rtc, &map);
        ra.nu = 8;
        ra.nc = 8;
        ra.cap1 = true;
        let rg = outward(airfoil_geo(&ra));
        let a = v3(map(r0, v_hinge(r0), 0.0));
        let b = v3(map(r1, v_hinge(r1), 0.0));
        let rud = k::hinged(&mut md, g, rg, &[&fin_m], a, b, &format!("rudder{ss}"));
        let art_key = format!("tcatTailAJ{modex}{ss}");
        let art = k::decal(&mut md, Some(&art_key), ART_SIZE, ART_SIZE, g, &format!("tailArt{ss}"), false);
        md.graph[art].position = v3(map(ART_H, ART_Z, 0.12));
        let basis = Matrix4::make_basis(
            v(0.0, 0.0, -s),
            v(s * m::sin(vt.cant), m::cos(vt.cant), 0.0),
            v(s * m::cos(vt.cant), -m::sin(vt.cant), 0.0),
        );
        md.graph[art].set_quaternion(Quaternion::from_rotation_matrix(&basis));
        onto.push((art, ART_SIZE, ART_SIZE, vec![fin_mesh], 24.0, 24.0));
        let tip = v3(map(vt.h, vt.tip_te - 0.1, 0.0));
        if s < 0.0 {
            rud_l = rud;
            fin_tip_l = tip;
        } else {
            rud_r = rud;
            fin_tip_r = tip;
        }
        let ftm = k::m_mat(&mut md, "", 0x9ea4a9, &Opts::default());
        let mut ftg = airkit::cyl_z(0.07, 0.05, 0.55, 8.0, false);
        let [x, y, z] = map(vt.h - 0.06, vt.tip_te + 0.12, 0.0);
        ftg.translate(x, y, z);
        detail_parts.push(k::mesh(&mut md, ftg, &ftm, g, "finTipFairing"));
    }

    // ---- all-moving stabilators
    let ht = G.htail;
    let (mut stab_l, mut stab_r) = (g, g);
    for s in [-1.0, 1.0] {
        let ss = if s < 0.0 { "L" } else { "R" };
        let y = |u: f64| ht.y - u * m::tan(ht.anh);
        let le = |u: f64| {
            ht.root_le + u * ht.tip_lez / ht.span + 0.35 * m::pow(m::max(0.0, (u - (ht.span - 0.45)) / 0.45), 2.0) * 0.8
        };
        let te = |u: f64| ht.root_le + ht.root_c + u * (ht.tip_tez - ht.root_c) / ht.span;
        let tc = |_u: f64| ht.tc;
        let map = |u: f64, z: f64, h: f64| [s * (ht.x + u), y(u) + h, z];
        let mut a = Airfoil::new(0.0, ht.span, &le, &te, &tc, &map);
        a.nu = 14;
        a.nc = 14;
        a.cap1 = true;
        a.split = true;
        let gg = outward(airfoil_geo(&a));
        let ax = |u: f64| v(s * (ht.x + u), y(u), ht.root_le + ht.axis_z + u * m::tan(ht.axis_sweep));
        let (pa, pb) = if s > 0.0 { (ax(0.0), ax(ht.span)) } else { (ax(ht.span), ax(0.0)) };
        let st = k::hinged(&mut md, g, gg.clone(), &gw, pa, pb, &format!("stab{ss}"));
        if s < 0.0 {
            stab_l = st;
        } else {
            stab_r = st;
        }
        let mut a2 = Airfoil::new(0.0, ht.span, &le, &te, &tc, &map);
        a2.nu = 3;
        a2.nc = 4;
        a2.cap1 = true;
        far_f.push(outward(airfoil_geo(&a2)));
    }
    // ---- ventral fins
    for s in [-1.0, 1.0] {
        let vf = G.ventral;
        let d = 0.553;
        let le = |u: f64| vf.z0 + 0.463 * u / d;
        let te = |u: f64| {
            if u < 0.114 { vf.z1 } else { vf.z1 - (u - 0.114) / (d - 0.114) * (vf.z1 - vf.z0 - 0.463) + 0.001 }
        };
        let tc = |_u: f64| 0.06;
        let map = |u: f64, z: f64, h: f64| [h, -u, z];
        let mut a = Airfoil::new(0.0, d - 0.01, &le, &te, &tc, &map);
        a.nu = 6;
        a.nc = 10;
        a.cap1 = true;
        let o = k::mesh(&mut md, outward(airfoil_geo(&a)), &grey, g, "ventral");
        md.graph[o].position = v(s * vf.x, vf.y + 0.05, 0.0);
        md.graph[o].set_rotation(Euler::new(0.0, 0.0, s * vf.cant, Order::XYZ));
        md.graph[o].update_matrix();
        let mut a2 = Airfoil::new(0.0, d - 0.01, &le, &te, &tc, &map);
        a2.nu = 2;
        a2.nc = 4;
        a2.cap1 = true;
        let mut fg = outward(airfoil_geo(&a2));
        fg.apply_matrix4(&md.graph[o].matrix);
        far_f.push(fg);
    }

    // ---- swing wings: the reference wing on the pivot, built at 20 deg
    let wg = G.wing;
    let tip_round = move |x: f64| 0.5 * wg.tip_c * m::pow(m::max(0.0, (x - (wg.semi - 0.5)) / 0.5), 2.2);
    let le_w = move |x: f64| wing_le(x) + tip_round(x);
    let te_w = move |x: f64| wing_te_out(x) - 0.25 * tip_round(x);
    let tcw = move |x: f64| 0.0965 - (x - 2.3) / (wg.semi - 2.3) * 0.0075;
    const X_IN: f64 = 2.30;
    const X_F0: f64 = 3.40;
    const X_F1: f64 = 8.55;
    const X_S1: f64 = 9.35;
    let frac = move |x: f64, f: f64| le_w(x) + f * (te_w(x) - le_w(x));
    let strip = move |s: f64, x0: f64, x1: f64, f0: f64, f1: f64, nu: usize, nc: usize| {
        let cs: Vec<f64> = (0..9).map(|i| f0 + (f1 - f0) * (1.0 - m::cos(PI * i as f64 / 8.0)) / 2.0).collect();
        let map = |u: f64, z: f64, h: f64| [s * u - s * p0[0], h, z - p0[2]];
        let mut a = Airfoil::new(x0, x1, &le_w, &te_w, &tcw, &map);
        a.nu = nu;
        a.nc = nc;
        a.chord_pts = if f0 == 0.0 && f1 == 1.0 { None } else { Some(cs) };
        a.cap1 = true;
        a.split = true;
        outward(airfoil_geo(&a))
    };
    let mut wings = Vec::new();
    for s in [-1.0, 1.0] {
        let pv = md.add_group(g, if s < 0.0 { "wingPivotL" } else { "wingPivotR" });
        md.graph[pv].position = v(s * p0[0], p0[1], p0[2]);
        let mut wing_meshes = Vec::new();
        for a in [
            [X_IN, X_F0, 0.0, 1.0, 4.0],
            [X_F0, X_F1, 0.14, 0.74, 14.0],
            [X_F1, X_S1, 0.14, 1.0, 3.0],
            [X_S1, wg.semi, 0.0, 1.0, 6.0],
        ] {
            let gg = strip(s, a[0], a[1], a[2], a[3], a[4] as usize, 16);
            wing_meshes.push(k::mesh_multi(&mut md, gg, &gw, pv, "wing"));
        }
        let hp = |x: f64, f: f64| v(s * x - s * p0[0], 0.0, frac(x, f) - p0[2]);
        let pair = |a: Vector3, b: Vector3| if s > 0.0 { (a, b) } else { (b, a) };
        let (a, b) = pair(hp(X_F0, 0.14), hp(X_S1, 0.14));
        let slat = k::hinged(&mut md, pv, strip(s, X_F0, X_S1, 0.0, 0.14, 16, 16), &gw, a, b, "slat");
        let (a, b) = pair(hp(X_F0, 0.74), hp(X_F1, 0.74));
        let flap = k::hinged(&mut md, pv, strip(s, X_F0, X_F1, 0.74, 1.0, 14, 16), &gw, a, b, "flap");
        let mut spoilers = Vec::new();
        for kk in 0..4 {
            let x0 = 3.6 + kk as f64 * 1.15;
            let x1 = x0 + 1.05;
            let (f0, f1) = (0.56, 0.73);
            let t = |x: f64, f: f64| {
                tcw(x)
                    * (te_w(x) - le_w(x))
                    * 0.5
                    * 5.0
                    * (0.2969 * f.sqrt() - 0.126 * f - 0.3516 * f * f + 0.2843 * m::pow(f, 3.0)
                        - 0.1036 * m::pow(f, 4.0))
                    + 0.008
            };
            let sg = airkit::slab(
                &[
                    sp(x0, frac(x0, f0), 0.012),
                    sp(x1, frac(x1, f0), 0.012),
                    sp(x1, frac(x1, f1), 0.012),
                    sp(x0, frac(x0, f1), 0.012),
                ],
                |a, b, w| [s * a - s * p0[0], t(a, 0.6) + w, b - p0[2]],
            );
            let spm = k::m_mat(&mut md, "", 0x9ea4a9, &s0());
            let (a, b) = pair(
                v(s * x0 - s * p0[0], t(x0, f0), frac(x0, f0) - p0[2]),
                v(s * x1 - s * p0[0], t(x1, f0), frac(x1, f0) - p0[2]),
            );
            let spo = k::hinged(&mut md, pv, sg, &[&spm], a, b, "spoiler");
            let skin = md.graph[spo].children()[0];
            md.graph[skin].visible = false;
            spoilers.push(spo);
        }
        // 1980: insignia on top of the left wing and under the right; NAVY under the left; nav light at the tip
        let xi = 6.4;
        let zi = (frac(xi, 0.3) + frac(xi, 0.62)) / 2.0 - p0[2];
        let ti = tcw(xi) * (te_w(xi) - le_w(xi)) * 0.5 * 0.98;
        let ins = k::decal(&mut md, Some("starbar"), 1.7, 0.85, pv, "wingStar", false);
        onto.push((ins, 1.7, 0.85, wing_meshes.clone(), 16.0, 8.0));
        md.graph[ins].position = v(s * xi - s * p0[0], if s < 0.0 { ti + 0.012 } else { -ti - 0.012 }, zi);
        md.graph[ins].set_rotation(Euler::new(
            if s < 0.0 { -PI / 2.0 } else { PI / 2.0 },
            0.0,
            if s < 0.0 { 0.0 } else { PI },
            Order::XYZ,
        ));
        if s < 0.0 {
            let nv = k::decal(&mut md, Some("tcatStnavyW"), 2.2, 0.55, pv, "wingNavy", false);
            onto.push((nv, 2.2, 0.55, wing_meshes.clone(), 16.0, 6.0));
            md.graph[nv].position = v(-xi + p0[0], -ti - 0.012, zi);
            md.graph[nv].set_rotation(Euler::new(PI / 2.0, 0.0, PI, Order::XYZ));
        }
        let nm = k::b_mat(&mut md, "", if s < 0.0 { 0xff2a1a } else { 0x2aff5a });
        let nav = k::mesh(&mut md, sphere_geometry(0.06, 8.0, 6.0), &nm, pv, "navLight");
        detail_parts.push(nav);
        md.graph[nav].position = v(s * (wg.semi - 0.08) - s * p0[0], 0.0, frac(wg.semi - 0.08, 0.3) - p0[2]);
        wings.push(WingParts { pv, slat, flap, spoilers, s });
    }

    // ---- windscreen (fixed) and the one-piece canopy (hinged at its aft end)
    let hoop =
        |z: f64, off: f64| -> Vec<[f64; 3]> { tgeo.canopy_hoop(z, off, 16).iter().map(|p| p.to_array()).collect() };
    let ws = md.add_group(g, "windscreen");
    k::mesh(&mut md, tgeo.canopy_geo(-8.40, Z_BOW, 0.0, 24, 0), &glass, ws, "windscreenGlass");
    k::tube(&mut md, &hoop(Z_BOW, 0.012), 0.035, &frame_m, ws, "windscreenBow", 24);
    k::tube(&mut md, &hoop(-8.36, 0.01), 0.022, &frame_m, ws, "windscreenBase", 24);
    let cg = md.add_group(g, "canopy");
    md.graph[cg].position = v3(Tcat::CANOPY_HINGE);
    let cv = md.add_group(cg, "");
    md.graph[cv].position = v3(Tcat::CANOPY_HINGE).negate();
    k::mesh(&mut md, tgeo.canopy_geo(Z_BOW, Z_GLASS_END, 0.0, 28, 0), &glass, cv, "canopyGlass");
    k::mesh(&mut md, tgeo.canopy_geo(Z_GLASS_END, -2.95, 0.0, 20, 0), &grey, cv, "canopyAft");
    k::mesh(&mut md, tgeo.canopy_geo(-2.95, -2.36, 0.0, 16, 0), &grey, g, "canopyFairing");
    k::tube(&mut md, &hoop(Z_BOW + 0.02, 0.016), 0.03, &frame_m, cv, "canopyBow", 24);
    k::tube(&mut md, &hoop(Z_GLASS_END, 0.016), 0.04, &frame_m, cv, "canopyAftBow", 24);
    for s in [-1.0, 1.0] {
        let pts: Vec<[f64; 3]> = (0..9)
            .map(|i| {
                let z = Z_BOW + (Z_GLASS_END - Z_BOW) * i as f64 / 8.0;
                [s * (canopy_w(z) + 0.012), sill(z) - 0.04, z]
            })
            .collect();
        k::tube(&mut md, &pts, 0.03, &frame_m, cv, "canopySill", 16);
    }
    // ---- two crew on GRU-7A seats (the figures are crewfig.js's: their places only)
    let mut crew = Vec::new();
    for [z, y] in [[Tcat::EYE[2], Tcat::EYE[1]], [Tcat::EYE_RIO[2], Tcat::EYE_RIO[1]]] {
        k::mesh(&mut md, airkit::box_g(0.56, 1.0, 0.18, 0.0, y - 0.62, z + 0.42), &seat_m, g, "seatBack");
        k::mesh(&mut md, airkit::box_g(0.5, 0.28, 0.22, 0.0, y + 0.02, z + 0.42), &seat_m, g, "headbox");
        let p = md.graph.create();
        md.graph[p].name = "torso".to_string();
        md.graph[p].set_rotation(Euler::new(0.0, PI, 0.0, Order::XYZ));
        md.graph[p].position = v(0.0, y - 0.84, z + 0.06);
        md.graph.add(g, p);
        crew.push(CrewPlace {
            object: p,
            kind: "jetPilot",
            pose: "seated",
            arms: "controls",
            seed: if z < -6.2 { 2 } else { 5 },
            detail: "near",
        });
    }
    // the cockpit tub seen through the canopy from outside
    let tub = md.add_group(g, "cockpitTub");
    let tub_m = k::m_mat(&mut md, "", 0x2a2d30, &Opts { side: Some(Side::Double), ..mo("flat") });
    for s in [-1.0, 1.0] {
        let mut pg = plane_geometry(4.0, 0.9, 1.0, 1.0);
        pg.rotate_y(PI / 2.0);
        pg.translate(s * 0.55, -0.37, -6.1);
        k::mesh(&mut md, pg, &tub_m, tub, "tubWall");
    }
    let mut pg = plane_geometry(1.2, 4.0, 1.0, 1.0);
    pg.rotate_x(-PI / 2.0);
    pg.translate(0.0, -0.8, -6.1);
    k::mesh(&mut md, pg, &tub_m, tub, "tubFloor");
    for z in [-8.05, -4.15] {
        let mut pg = plane_geometry(1.2, 1.0, 1.0, 1.0);
        pg.translate(0.0, -0.32, z);
        k::mesh(&mut md, pg, &tub_m, tub, "tubBulkhead");
    }
    k::mesh(&mut md, airkit::box_g(0.95, 0.08, 0.5, 0.0, sill(-7.4) + 0.06, -7.35), &dark, g, "glareshield");
    k::mesh(&mut md, airkit::box_g(0.85, 0.32, 0.12, 0.0, Tcat::EYE_RIO[1] - 0.35, -6.0), &dark, g, "rioPanel");

    // ---- markings: modex on the nose, the insignia on the intake, NAVY on the nacelle aft, RESCUE
    let modex_key = format!("tcatModex{modex}");
    let mut fus_decals = Vec::new();
    let mut nac_decals = Vec::new();
    for s in [-1.0, 1.0] {
        let zm = -8.9;
        let d = k::decal(&mut md, Some(&modex_key), 0.66, 0.33, g, "modex", false);
        md.graph[d].position = v(s * (tgeo.fuse_w(zm) + 0.012), -0.42, zm);
        md.graph[d].set_rotation(Euler::new(0.0, s * (PI / 2.0 - 0.08), 0.0, Order::XYZ));
        fus_decals.push((d, 0.66, 0.33));
        let zi = -3.6;
        let nn = nacelle_at(zi);
        let st = k::decal(&mut md, Some("starbar"), 1.25, 0.62, g, "insignia", false);
        md.graph[st].position = v(s * (nn.cx + nn.a + 0.012), -0.45, zi);
        md.graph[st].set_rotation(Euler::new(0.0, s * PI / 2.0, 0.0, Order::XYZ));
        nac_decals.push((st, 1.25, 0.62));
        let zn = 2.5;
        let n2 = nacelle_at(zn);
        let nv = k::decal(&mut md, Some("tcatStnavy"), 2.0, 0.5, g, "navy", false);
        md.graph[nv].position = v(s * (n2.cx + n2.a + 0.012), n2.bot + 0.5, zn);
        md.graph[nv].set_rotation(Euler::new(0.0, s * PI / 2.0, 0.0, Order::XYZ));
        nac_decals.push((nv, 2.0, 0.5));
        let zr = -6.3;
        let rs = k::decal(&mut md, Some("tcatStrescue"), 0.5, 0.12, g, "rescue", false);
        md.graph[rs].position = v(s * (tgeo.fuse_w(zr) + 0.01), sill(zr) - 0.25, zr);
        md.graph[rs].set_rotation(Euler::new(0.0, s * PI / 2.0, 0.0, Order::XYZ));
        fus_decals.push((rs, 0.5, 0.12));
        let wb = airkit::box_g(0.45, 0.004, 1.3, s * 1.45, Glove::Y + Glove::t(1.45) / 2.0 + 0.002, -2.4);
        detail_parts.push(k::mesh(&mut md, wb, &walk, g, "walkway"));
    }
    // probes, antennas
    let mut pt = airkit::cyl_z(0.012, 0.022, 0.42, 6.0, false);
    pt.translate(0.0, -0.92, G.nose - 0.2);
    detail_parts.push(k::mesh(&mut md, pt, &metal, g, "pitot"));
    for s in [-1.0, 1.0] {
        let mut ag = airkit::cyl_z(0.015, 0.015, 0.16, 5.0, false);
        ag.rotate_z(PI / 2.0);
        ag.translate(s * (tgeo.fuse_w(-9.6) + 0.06), -0.75, -9.6);
        detail_parts.push(k::mesh(&mut md, ag, &metal, g, "aoaProbe"));
    }
    let mut gm_ = circle_geometry(0.055, 10.0, 0.0, 2.0 * PI);
    gm_.rotate_y(-PI / 2.0);
    gm_.translate(-(tgeo.fuse_w(-8.2) - 0.01), -0.62, -8.2);
    detail_parts.push(k::mesh(&mut md, gm_, &black, g, "gunMuzzle"));
    for i in 0..5 {
        let b = airkit::box_g(0.012, 0.03, 0.14, -(tgeo.fuse_w(-7.9) + 0.004), -0.48 - i as f64 * 0.045, -7.9);
        detail_parts.push(k::mesh(&mut md, b, &black, g, "gunVent"));
    }
    let pdm = k::m_mat(&mut md, "", 0x9aa0a5, &Opts::default());
    let pdg = airkit::box_g(0.02, 0.14, 0.75, tgeo.fuse_w(-7.6) + 0.004, sill(-7.6) - 0.16, -7.6);
    detail_parts.push(k::mesh(&mut md, pdg, &pdm, g, "probeDoor"));
    let ug = airkit::slab(
        &[sp(0.0, 0.0, 0.02), sp(0.28, 0.12, 0.015), sp(0.32, 0.24, 0.015), sp(0.05, 0.24, 0.02)],
        |a, b, w| [w, b, -1.2 + a],
    );
    let um = k::m_mat(&mut md, "", 0x9aa0a5, &Opts::default());
    let uhf = k::mesh(&mut md, ug, &um, g, "uhfBlade");
    detail_parts.push(uhf);
    md.graph[uhf].position.y = 0.26;
    let tcg = airkit::slab(
        &[sp(0.0, 0.0, 0.02), sp(0.22, -0.16, 0.015), sp(0.26, -0.24, 0.015), sp(0.04, -0.24, 0.02)],
        |a, b, w| [w, b, -3.0 + a],
    );
    let tm = k::m_mat(&mut md, "", 0x9aa0a5, &Opts::default());
    let tacan = k::mesh(&mut md, tcg, &tm, g, "tacanBlade");
    detail_parts.push(tacan);
    md.graph[tacan].position.y = tgeo.fuse_b(-3.0);
    let mut alq = airkit::cyl_z(0.11, 0.11, 0.42, 10.0, false);
    alq.translate(0.0, tgeo.fuse_b(-8.6) - 0.06, -8.6);
    let am = k::m_mat(&mut md, "", 0xc8c4b4, &Opts::default());
    detail_parts.push(k::mesh(&mut md, alq, &am, g, "alq100"));

    // every marking conformed onto the skin it is painted on (in the JS order: the list built so far, then the
    // root's children in order: modex / rescue onto the fuselage, insignia / navy onto the nacelles)
    for o in md.graph[g].children().to_vec() {
        if let Some(&(d, w, h)) = fus_decals.iter().find(|x| x.0 == o) {
            onto.push((d, w, h, vec![fus], 16.0, 8.0));
        } else if let Some(&(d, w, h)) = nac_decals.iter().find(|x| x.0 == o) {
            onto.push((d, w, h, nacs.clone(), 16.0, 8.0));
        }
    }
    md.graph.update_matrix_world(g, true);
    for (d, w, h, targets, sx, sy) in &onto {
        conform(&mut md, *d, *w, *h, targets, *sx, *sy);
    }

    // ---- landing gear
    let np = v(0.0, tgeo.fuse_b(GEAR[0][2]) + 0.05, GEAR[0][2]);
    let nose = md.add_group(g, "noseGear");
    md.graph[nose].position = np;
    let steer = md.add_group(nose, "noseSteer");
    let nwy = GEAR[0][1] + 0.28 - np.y;
    k::rod(&mut md, v(0.0, 0.02, 0.0), v(0.0, nwy + 0.5, 0.0), 0.14, &gear, steer, "noseStrut");
    let n_sl = md.add_group(steer, "noseOleo");
    let slm = k::m_mat(&mut md, "", 0xf0f2f4, &Opts { shininess: Some(80.0), ..Opts::default() });
    k::rod(&mut md, v(0.0, nwy + 0.55, 0.0), v(0.0, nwy, 0.0), 0.1, &slm, n_sl, "noseSlider");
    k::mesh(&mut md, airkit::box_g(0.4, 0.08, 0.08, 0.0, nwy, 0.0), &gear, n_sl, "noseAxle");
    k::wheel(&mut md, 0.28, 0.17, n_sl, -0.19, nwy, 0.0, &tyre, &gear);
    k::wheel(&mut md, 0.28, 0.17, n_sl, 0.19, nwy, 0.0, &tyre, &gear);
    let lbm = k::m_mat(&mut md, "", 0x9aa0a6, &Opts::default());
    let launch_bar =
        k::rod(&mut md, v(0.0, nwy + 0.25, -0.12), v(0.0, -2.5 - np.y + 0.05, -0.95), 0.08, &lbm, n_sl, "launchBar");
    md.scene.no_merge.insert(launch_bar);
    let txm = k::m_mat(&mut md, "", 0xfff6d0, &Opts { emissive: Some(0x444030), ..Opts::default() });
    detail_parts.push(k::mesh(
        &mut md,
        airkit::box_g(0.13, 0.13, 0.05, 0.0, nwy + 0.55, -0.1),
        &txm,
        steer,
        "taxiLight",
    ));
    let mut nose_doors = Vec::new();
    for s in [-1.0, 1.0] {
        let h = md.add_group(g, "");
        md.graph[h].position = v(s * 0.25, np.y, np.z - 0.3);
        k::mesh(&mut md, airkit::box_g(0.03, 0.5, 1.1, 0.0, -0.25, 0.0), &white, h, "noseDoor");
        nose_doors.push((h, s));
    }
    let mut mains = Vec::new();
    for s in [-1.0, 1.0] {
        let p0g = v(s * 2.05, Glove::Y - 0.18, 0.15);
        let w = v(s * 2.5, GEAR[1][1] + 0.48, GEAR[1][2]);
        let mg = md.add_group(g, if s < 0.0 { "mainGearL" } else { "mainGearR" });
        md.graph[mg].position = p0g;
        let a2 = v(s * 2.3, w.y, w.z);
        let u = a2.sub(p0g).normalize();
        let a = a2.sub(p0g);
        let w = w.sub(p0g);
        k::rod(&mut md, Vector3::ZERO, u.multiply_scalar(1.0), 0.17, &gear, mg, "mainStrut");
        k::rod(&mut md, v(-s * 0.35, -0.1, -0.6), u.multiply_scalar(0.8), 0.07, &gear, mg, "mainBrace");
        let sl = md.add_group(mg, "mainOleo");
        let om = k::m_mat(&mut md, "", 0xf0f2f4, &Opts { shininess: Some(80.0), ..Opts::default() });
        k::rod(&mut md, u.multiply_scalar(0.8), a, 0.11, &om, sl, "mainOleo");
        k::mesh(&mut md, airkit::box_g(0.28, 0.08, 0.08, (a.x + w.x) / 2.0, a.y, a.z), &gear, sl, "mainAxle");
        k::wheel(&mut md, 0.47, 0.29, sl, w.x, w.y, w.z, &tyre, &gear);
        let frame = |d: Vector3, ax: Vector3| {
            let aa = ax.add_scaled_vector(d, -ax.dot(d)).normalize();
            Matrix4::make_basis(d, aa, Vector3::cross_vectors(d, aa))
        };
        let t = v(-0.25 * s, -0.10, -1.0).normalize();
        let q_up =
            Quaternion::from_rotation_matrix(&frame(t, v(s, 0.0, 0.0)).multiply(&frame(u, v(s, 0.0, 0.0)).transpose()));
        let door = k::mesh(&mut md, airkit::box_g(0.04, 0.62, 1.7, 0.0, 0.0, 0.0), &white, g, "gearDoor");
        md.graph[door].position = v(s * 1.98, Glove::Y - 0.5, -0.75);
        mains.push(MainGear { mg, sl, u, k: 1.0 / -u.y, q_up, door });
    }

    // ---- tailhook
    let hook = md.add_group(g, "tailhook");
    md.graph[hook].position = v3(G.hook.pivot);
    let hl = G.hook.len;
    let ham = k::m_mat(&mut md, "", 0x60666b, &Opts::default());
    k::mesh(&mut md, airkit::box_g(0.09, 0.09, hl - 0.15, 0.0, 0.0, (hl - 0.15) / 2.0), &ham, hook, "hookArm");
    let hsm = k::m_mat(&mut md, "", 0xe8e8e8, &Opts::default());
    k::mesh(&mut md, airkit::box_g(0.11, 0.13, 0.25, 0.0, -0.02, hl - 0.1), &hsm, hook, "hookShoe");
    for kk in 0..4 {
        let sm = k::m_mat(&mut md, "", if kk % 2 == 1 { 0xe8e8e8 } else { 0x1c1c1c }, &Opts::default());
        k::mesh(&mut md, airkit::box_g(0.1, 0.1, 0.18, 0.0, 0.0, 0.4 + kk as f64 * 0.6), &sm, hook, "hookStripe");
    }

    // ---- lights
    let light_g = md.add_group(g, "lights");
    md.scene.no_merge.insert(light_g);
    let bulb = |md: &mut Model, c: u32, r: f64, p: Vector3, name: &str| {
        let bm = k::b_mat(md, "", c);
        let o = k::mesh(md, sphere_geometry(r, 6.0, 4.0), &bm, light_g, name);
        md.graph[o].position = p;
        o
    };
    bulb(&mut md, 0xffffff, 0.05, v(0.0, -0.34, 7.98), "tailLight");
    let strobes = [
        bulb(&mut md, 0xffffff, 0.07, fin_tip_l.add(v(-0.03, 0.06, 0.0)), "strobeL"),
        bulb(&mut md, 0xffffff, 0.07, fin_tip_r.add(v(0.03, 0.06, 0.0)), "strobeR"),
    ];
    let beacons = [
        bulb(&mut md, 0xff3020, 0.08, v(0.0, 0.33, -1.6), "beacon"),
        bulb(&mut md, 0xff3020, 0.08, v(0.0, tgeo.fuse_b(-1.0) - 0.04, -1.0), "beaconLow"),
    ];
    let form_m = k::b_mat(&mut md, "", 0x8fd060);
    for s in [-1.0, 1.0] {
        k::mesh(
            &mut md,
            airkit::box_g(0.02, 0.05, 0.7, s * (tgeo.fuse_w(-8.0) + 0.01), -0.3, -8.0),
            &form_m,
            light_g,
            "formation",
        );
        let n12 = nacelle_at(1.2);
        k::mesh(
            &mut md,
            airkit::box_g(0.02, 0.05, 0.7, s * (n12.cx + n12.a + 0.01), -0.55, 1.2),
            &form_m,
            light_g,
            "formation",
        );
    }

    // ---- stores: AIM-54A, AIM-7F, AIM-9L on their stations; pylons, rails, Phoenix pallets
    let fins = |span: f64, chord: f64, z: f64| -> Vec<BufferGeometry> {
        (0..2)
            .map(|kk| {
                let mut b = airkit::box_g(span, 0.008, chord, 0.0, 0.0, z);
                b.rotate_z(PI / 4.0 + kk as f64 * PI / 2.0);
                b
            })
            .collect()
    };
    let cone_z = |r: f64, h: f64, seg: f64, z: f64| {
        let mut c = cone_geometry(r, h, seg);
        c.rotate_x(-PI / 2.0);
        c.translate(0.0, 0.0, z);
        c
    };
    let aim54 = {
        let mut v = vec![airkit::cyl_z(0.19, 0.19, 3.6, 12.0, false), cone_z(0.19, 0.6, 12.0, -2.1)];
        v.extend(fins(1.0, 0.6, 1.4));
        v.extend(fins(0.7, 0.9, -0.4));
        airkit::merge(&mut v)
    };
    let aim7 = {
        let mut v = vec![airkit::cyl_z(0.1, 0.1, 3.3, 10.0, false), cone_z(0.1, 0.4, 10.0, -1.85)];
        v.extend(fins(0.85, 0.45, -0.4));
        v.extend(fins(0.78, 0.3, 1.5));
        airkit::merge(&mut v)
    };
    let aim9 = {
        let mut sph = sphere_geometry_with(SphereParams {
            radius: 0.064,
            width_segments: 10.0,
            height_segments: 5.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: PI / 2.0,
        });
        sph.rotate_x(-PI / 2.0);
        sph.translate(0.0, 0.0, -1.375);
        let mut v = vec![airkit::cyl_z(0.064, 0.064, 2.75, 10.0, false), sph];
        v.extend(fins(0.36, 0.16, -1.0));
        v.extend(fins(0.62, 0.3, 1.15));
        airkit::merge(&mut v)
    };
    let m54 = k::m_mat(&mut md, "", 0xe9e9e4, &Opts::default());
    let m7 = k::m_mat(&mut md, "", 0xe9e9e4, &Opts::default());
    let m9 = k::m_mat(&mut md, "", 0xd5d7d2, &Opts::default());
    let band_m = k::m_mat(&mut md, "", 0xc8a040, &Opts::default());
    let mut stores = Vec::new();
    for (w, st) in [
        ("aim9", "1A"),
        ("aim9", "8A"),
        ("aim54", "1B"),
        ("aim54", "8B"),
        ("aim7", "3"),
        ("aim7", "6"),
        ("aim54", "4"),
        ("aim54", "5"),
        ("aim7", "4"),
        ("aim7", "5"),
        ("aim7", "1B"),
        ("aim7", "8B"),
        ("aim54", "3"),
        ("aim54", "6"),
    ] {
        let p = station(st);
        let (geo, mat, r) = match w {
            "aim54" => (aim54.clone(), &m54, 0.192),
            "aim7" => (aim7.clone(), &m7, 0.102),
            _ => (aim9.clone(), &m9, 0.066),
        };
        let name = format!("{w}@{st}");
        let o = k::mesh(&mut md, geo, mat, g, &name);
        md.graph[o].position = v3(p);
        if w != "aim9" {
            md.graph[o].position.y -= if w == "aim54" { 0.12 } else { 0.02 };
        }
        let band = k::mesh(&mut md, airkit::cyl_z(r, r, 0.1, 10.0, false), &band_m, o, "");
        md.graph[band].position.z = -0.9;
        md.graph[o].visible = false;
        stores.push((name, o));
    }
    let s8a = station("8A");
    let s8b = station("8B");
    for s in [-1.0, 1.0] {
        let yb = Glove::Y - Glove::t(2.3) / 2.0;
        let le = |_u: f64| -2.45;
        let te = |_u: f64| 0.05;
        let tc = |_u: f64| 0.06;
        let map = |u: f64, z: f64, h: f64| [s * 2.3 + h, yb - u, z];
        let mut a = Airfoil::new(0.0, yb - (s8b[1] + 0.2), &le, &te, &tc, &map);
        a.nu = 2;
        a.nc = 10;
        a.cap1 = true;
        k::mesh(&mut md, outward(airfoil_geo(&a)), &grey, g, "glovePylon");
        k::mesh(&mut md, airkit::box_g(0.08, 0.1, 2.0, s * s8a[0], s8a[1] + 0.1, s8a[2]), &metal, g, "sidewinderRail");
        let sh = airkit::box_g(
            0.12,
            m::max(0.05, s8a[1] + 0.12 - Glove::Y + 0.1),
            0.6,
            s * s8a[0],
            (s8a[1] + 0.15 + Glove::Y) / 2.0,
            s8a[2],
        );
        k::mesh(&mut md, sh, &grey, g, "shoulderPylon");
    }
    for z in [-3.2, 1.6] {
        for s in [-1.0, 1.0] {
            let b = airkit::box_g(0.3, 0.12, 1.8, s * 0.62, m::max(tgeo.fuse_b(z), -1.05) - 0.04, z);
            k::mesh(&mut md, b, &metal, g, "phoenixPallet");
        }
    }

    // ---- levels (renderkit/lod.js): the far level is 4 draws
    let mut far_wings = Vec::new();
    {
        let mut ff = vec![
            tgeo.fuselage_geo(2),
            nacelle_geo(-1.0, 2),
            nacelle_geo(1.0, 2),
            deck_geo(6, 4),
            beaver_geo(3, 4),
            glove_geo(-1.0, 5, 4, false),
            glove_geo(1.0, 5, 4, false),
        ];
        ff.extend(far_f);
        let mut kk = far_k;
        kk.push(tgeo.canopy_geo(Z_BOW, -2.36, 0.0, 8, 0));
        k::mesh(&mut md, airkit::merge(&mut ff), &grey, far, "farBody");
        k::mesh(&mut md, airkit::merge(&mut kk), &fin_m, far, "farDark");
        for s in [-1.0, 1.0] {
            let o = k::mesh(&mut md, strip(s, X_IN, wg.semi, 0.0, 1.0, 4, 4), &grey, far, "farWing");
            md.graph[o].position = v(s * p0[0], p0[1], p0[2]);
            far_wings.push((o, s));
        }
    }
    let mut lods = vec![lod::create_lod(&mut md, g, &[(lod0, Some(150.0)), (lod1, Some(700.0)), (far, None)])];
    let mut skins = std::collections::HashSet::new();
    for l in [lod0, lod1, far] {
        skins.extend(md.graph.subtree(l));
    }
    for o in md.graph.subtree(g) {
        if md.scene.meshes.contains_key(&o) && !skins.contains(&o) {
            lods.extend(lod::detail(&mut md, o, 700.0, 0.0));
        }
    }
    let _ = detail_parts;

    let zn = nz.z0 + nz.len + 0.1;
    let mut t = Tomcat {
        model: md,
        wings,
        surf: Surf { rud_l, rud_r, stab_l, stab_r, fin_tip_l, fin_tip_r },
        nose,
        steer,
        nose_oleo: n_sl,
        launch_bar,
        nose_doors,
        mains,
        hook,
        eng,
        stores,
        canopy: cg,
        windscreen: ws,
        tub,
        shell: vec![cg, ws, tub],
        vanes,
        lights: light_g,
        strobes,
        beacons,
        speedbrake_up: sb_u,
        speedbrake_low: sb_l,
        far_wings,
        lod_levels: [lod0, lod1, far],
        lods,
        crew,
        canvases: tex_recipes(modex),
        nozzles: [v(-nz.x, nz.y, zn), v(nz.x, nz.y, zn)],
        hook_a: G.hook.up,
        sweep_now: 20.0,
    };
    t.animate(
        &TomcatLook { sweep: 20.0, gear: 1.0, stores: Some(Vec::new()), ..TomcatLook::default() },
        0.0,
        0.0,
        false,
    );
    t
}

fn rot(md: &mut Model, o: ObjId, f: impl FnOnce(&mut Euler)) {
    let mut e = md.graph[o].rotation();
    f(&mut e);
    md.graph[o].set_rotation(e);
}

impl Tomcat {
    /// `animate(A, dt = 0, time = 0, inside = false)`
    pub fn animate(&mut self, a: &TomcatLook, _dt: f64, time: f64, inside: bool) {
        let md = &mut self.model;
        let (stab, ail, rud, sweep) = (a.stab, a.ail, a.rud, a.sweep);
        self.sweep_now = sweep;
        for w in &self.wings {
            rot(md, w.pv, |e| e.y = -w.s * (sweep - 20.0) * D2R);
        }
        for &(o, s) in &self.far_wings {
            rot(md, o, |e| e.y = -s * (sweep - 20.0) * D2R);
        }
        let sd = ail * 0.55; // differential tail for roll
        rot(md, self.surf.stab_r, |e| e.x = -(stab + sd));
        rot(md, self.surf.stab_l, |e| e.x = -(stab - sd));
        rot(md, self.surf.rud_r, |e| e.x = rud);
        rot(md, self.surf.rud_l, |e| e.x = rud);
        let fp = a.flap * 0.6;
        let le = -a.lef * 0.30;
        let spoil_ok = sweep < 57.0;
        for w in &self.wings {
            rot(md, w.flap, |e| e.x = fp);
            rot(md, w.slat, |e| e.x = le);
            let dump = a.on_ground && a.wow.is_some_and(|ww| ww[1] > 0.05) && a.eas < 70.0;
            let up = if spoil_ok { m::max(0.0, w.s * ail) * 1.3 + if dump { 0.9 } else { 0.0 } } else { 0.0 };
            for &sp in &w.spoilers {
                let aa = m::min(1.0, up);
                rot(md, sp, |e| e.x = -aa);
                let skin = md.graph[sp].children()[0];
                md.graph[skin].visible = aa > 0.02;
            }
        }
        for &(vg, s) in &self.vanes {
            let kk = a.vane;
            rot(md, vg, |e| e.y = -s * kk * 0.55);
            md.graph[vg].visible = kk > 0.02;
        }
        let br = a.brake;
        rot(md, self.speedbrake_up, |e| e.x = -br * 0.95);
        rot(md, self.speedbrake_low[0], |e| e.x = br * 0.95);
        rot(md, self.speedbrake_low[1], |e| e.x = br * 0.95);
        for o in [self.speedbrake_up, self.speedbrake_low[0], self.speedbrake_low[1]] {
            let skin = md.graph[o].children()[0];
            md.graph[skin].visible = br > 0.02;
        }
        rot(md, self.canopy, |e| e.x = a.canopy * Tcat::CANOPY_OPEN);
        let gd = clamp(a.gear, 0.0, 1.0);
        let wow = a.wow.unwrap_or([0.0; 3]);
        let up = 1.0 - gd;
        rot(md, self.nose, |e| e.x = up * 1.75);
        rot(md, self.steer, |e| e.y = -a.steer * gd);
        for &(d, door) in &self.nose_doors {
            let o = m::min(1.0, gd * 4.0);
            rot(md, d, |e| e.z = door * (1.0 - o) * PI / 2.0);
            md.graph[d].visible = o > 0.02;
        }
        md.graph[self.nose_oleo].position.y = m::min(0.3, wow[0]);
        md.graph[self.launch_bar].visible = a.launch_bar && gd > 0.98;
        for i in 0..2 {
            let mg = &self.mains[i];
            let c = m::min(0.3, wow[i + 1]) * mg.k;
            md.graph[mg.sl].position = v(-mg.u.x * c, -mg.u.y * c, -mg.u.z * c);
            let q = Quaternion::slerp_quaternions(Quaternion::IDENTITY, mg.q_up, smoothstep(up, 0.0, 1.0));
            md.graph[mg.mg].set_quaternion(q);
            md.graph[mg.door].visible = gd > 0.02;
        }
        self.hook_a = Tcat::HOOK_UP + (Tcat::hook_down() - Tcat::HOOK_UP) * clamp(a.hook, 0.0, 1.0);
        let ha = self.hook_a;
        rot(md, self.hook, |e| e.x = ha);
        let nz = G.nozzle;
        for i in 0..2 {
            let e = &self.eng[i];
            let (n, nzl, ab) = (a.n[i], a.nozzle[i], a.ab[i]);
            let r_exit = nz.exit_r[0] + (0.56 - nz.exit_r[0]) * clamp(nzl, 0.0, 1.0);
            let r_in = nz.shroud_r * 0.94;
            {
                let pa = md.scene.meshes.get_mut(&e.petals).unwrap().geometry.attribute_mut("position").unwrap();
                for &(idx, x, y, top) in &e.base {
                    let r = if top { r_exit } else { r_in };
                    pa.set_component(idx, 0, x * r);
                    pa.set_component(idx, 1, y * r);
                }
            }
            let aa = clamp(ab, 0.0, 1.0);
            let heat = m::pow(m::max(0.0, (n - 0.7) / 0.35), 2.0) * 0.35 + aa * 0.6;
            let kk = r_exit / 0.6;
            let col = Color { r: heat, g: heat * 0.45, b: heat * 0.15 + aa * 0.25 };
            lod::set_base(md, &e.face_m, |mm| mm.color = col);
            md.graph[e.fl].visible = aa > 0.01;
            if aa > 0.01 {
                let fk = 1.0 + 0.07 * m::sin(time * 41.0 + e.ph) + 0.05 * m::sin(time * 67.0 + e.ph * 3.0);
                let l = (0.8 + 5.2 * aa) * fk;
                let brr = if inside { 0.5 } else { 1.0 };
                md.graph[e.outer].scale = v(kk * 1.02 * 0.6, kk * 1.02 * 0.6, l);
                md.graph[e.core].scale = v(kk * 0.36, kk * 0.36, l * 0.62);
                let ok = md.scene.meshes[&e.outer].material.clone();
                md.material_mut(&ok).unwrap().opacity = (0.16 + 0.22 * aa) * brr;
                let ck = md.scene.meshes[&e.core].material.clone();
                md.material_mut(&ck).unwrap().opacity = (0.35 + 0.35 * aa) * brr;
                let op = 0.85 * aa * brr;
                lod::set_base(md, &e.dm, |mm| mm.opacity = op);
                for (d, &dmo) in e.diamonds.iter().enumerate() {
                    let d = d as f64;
                    let z = (0.5 + 0.85 * d) * (0.75 + 0.25 * aa) * fk;
                    md.graph[dmo].visible = z < l * 0.7;
                    md.graph[dmo].position.z = z;
                    let r = kk * 0.6 * (0.62 - 0.08 * d);
                    md.graph[dmo].scale = v(r * 0.5, r * 0.5, 0.3 * (1.0 - 0.15 * d));
                }
            }
        }
        let lit = a.lights;
        md.graph[self.lights].visible = lit;
        if lit {
            let st = time % 1.1 < 0.07;
            md.graph[self.strobes[0]].visible = st;
            md.graph[self.strobes[1]].visible = st;
            let bc = (time + 0.55) % 1.1 < 0.12;
            md.graph[self.beacons[0]].visible = bc;
            md.graph[self.beacons[1]].visible = bc;
        }
        for (_, o) in &self.stores {
            md.graph[*o].visible = false;
        }
        if let Some(list) = &a.stores {
            for (w, st, on) in list {
                let key = format!("{w}@{st}");
                if let Some((_, o)) = self.stores.iter().find(|(k2, _)| *k2 == key) {
                    md.graph[*o].visible = *on;
                }
            }
        }
        for &o in &self.shell {
            md.graph[o].visible = !inside;
        }
        for o in md.graph[self.lights].children().to_vec() {
            if md.graph[o].name == "formation" {
                md.graph[o].visible = !inside;
            }
        }
    }

    /// `wingTipLocal(side)`: where a wingtip is (model frame) at the current sweep (for vapour trails).
    pub fn wing_tip_local(&self, side: f64) -> Vector3 {
        let wg = G.wing;
        let p0 = G.pivot;
        let tip_round = |x: f64| 0.5 * wg.tip_c * m::pow(m::max(0.0, (x - (wg.semi - 0.5)) / 0.5), 2.2);
        let le_w = |x: f64| wing_le(x) + tip_round(x);
        let te_w = |x: f64| wing_te_out(x) - 0.25 * tip_round(x);
        let frac = |x: f64, f: f64| le_w(x) + f * (te_w(x) - le_w(x));
        let t = v(side * (wg.semi - 0.1) - side * p0[0], 0.0, frac(wg.semi - 0.1, 0.4) - p0[2])
            .apply_axis_angle(v(0.0, 1.0, 0.0), -side * (self.sweep_now - 20.0) * D2R);
        v(side * p0[0] + t.x, p0[1], p0[2] + t.z)
    }

    /// `hookTip()`: the hook tip (model frame) at the current hook angle.
    pub fn hook_tip(&self) -> Vector3 {
        let hp = G.hook.pivot;
        v(hp[0], hp[1] - G.hook.len * m::sin(self.hook_a), hp[2] + G.hook.len * m::cos(self.hook_a))
    }

    /// The hook angle `animate` set last (rad about x).
    pub fn hook_angle(&self) -> f64 {
        self.hook_a
    }
}
