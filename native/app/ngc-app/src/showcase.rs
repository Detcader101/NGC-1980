//! `--show <unit>`: one model stood still where it can be looked at from any side (the roster brief, roster1.md:
//! "a model nobody has looked at is not done"). Native, no JS source: the JS game has its dev pages
//! (game/dev/<unit>.html) for this.
//!
//! `ngc1980.exe --show ah1t --free --cam x,y,z,tx,ty,tz --shot <png> --frames 600` stands the named model on HOME
//! ISLAND's pad (the war's first pad, where the Huey starts; she is not there in a `--free` run) through
//! `model.rs`'s [`spawn_model`], nose to the Huey's spawn heading turned by `--show-yaw <deg>` (0 by default). The
//! Marine of people.rs stands beside the pad already (x -1490, z 1530) as the scale. Units are listed in [`UNITS`]:
//! a name, a build, the model frame's ground height (the model's y where its skids, wheels or tracks meet the
//! ground) and where it stands. `--show list` prints the names.
//!
//! Shared by the roster's two jobs (A air, B ground and sea): B adds its rows to [`UNITS`]; a boat stands on the
//! water ([`Place::Water`]).
//!
//! main.rs carries three lines for it, each marked `// showcase`: `mod showcase;`, the plugin, and `"--show"` taken
//! (with its value and `--show-yaw`'s) as known arguments so that a `--shot` run does not stop on them.

use crate::canvas::Draw2d;
use crate::model::{Spawned, spawn_model};
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use ngc_geo::Model;

/// Where a unit stands.
#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// On HOME ISLAND's pad (the war's first pad), on the ground the program answers there.
    Pad,
    /// On the sea at this world (x, z), its waterline at y 0 (a boat: beside the ALBATROSS). Job B's first boat uses it.
    Water([f64; 2]),
}

/// One unit the showcase can stand: (name, build, the model frame's ground or waterline y, where). The build gets
/// the program's 2D drawing (canvas.rs) for the model's markings: `draw.textures(names, draw_canvas)`.
pub struct Unit {
    pub name: &'static str,
    pub build: fn(&Draw2d) -> Model,
    pub ground: f64,
    pub place: Place,
}

fn ch46(_: &Draw2d) -> Model {
    use ngc_models_air::ch46model::{Ch46Opts, build_ch46_mesh};
    let mut dice = ngc_core::rng::Mulberry32::new(0x46_22_3a);
    build_ch46_mesh(&Ch46Opts::default(), &mut || dice.next_f64()).model
}

/// The AH-1T SeaCobra (roster job A: ngc-models-air ah1tmodel.rs), parked: rotor stopped, turret stowed.
fn ah1t(draw: &Draw2d) -> Model {
    let mut a = ngc_models_air::ah1tmodel::build_ah1t();
    let pics = draw.textures(&a.canvas_names(), |n, m| a.draw_canvas(n, m));
    a.model.textures.extend(pics);
    a.model
}

/// The units, by the name `--show` takes.
pub const UNITS: &[Unit] = &[
    Unit { name: "ch46", build: ch46, ground: ngc_models_air::ch46model::ch46m::GROUND, place: Place::Pad },
    Unit { name: "ah1t", build: ah1t, ground: ngc_models_air::ah1tmodel::ah1t::GROUND, place: Place::Pad },
    // ---- roster job B (ground and sea: ngc/native-roster-ground) ----
    Unit { name: "lvtp7", build: lvtp7, ground: 0.0, place: Place::Pad },
    Unit { name: "lvtp7-open", build: lvtp7_open, ground: 0.0, place: Place::Pad },
    // the PBR Mk II on the water 55 m off the ALBATROSS's side (she lies at x -1140, z 2220), at her waterline
    Unit {
        name: "pbr",
        build: pbr,
        ground: ngc_models_naval::pbrmodel::pb::WATERLINE,
        place: Place::Water([-1140.0, 2275.0]),
    },
    // ---- end of job B ----
    // ---- roster job C (air, second wave: ngc/native-roster-air2) ----
    Unit { name: "ch53d", build: ch53d, ground: ngc_models_air::ch53dmodel::ch53d::GROUND, place: Place::Pad },
    Unit {
        name: "ch53d-open",
        build: ch53d_open,
        ground: ngc_models_air::ch53dmodel::ch53d::GROUND,
        place: Place::Pad,
    },
    // ---- end of job C ----
    // ---- roster job D (ground and sea, second wave: ngc/native-roster-ground2) ----
    // the LVTP-7 with only her ramp down (hatches shut): the troop compartment lit from the stern
    Unit { name: "lvtp7-ramp", build: lvtp7_ramp, ground: 0.0, place: Place::Pad },
    // the LCM-8 (the ported model, ngc-models-naval lcm8.rs; its places as data: lcm8stations.rs) on the water 70 m off
    // the ALBATROSS, her frame's y 0 the waterline; `lcm8-ramp`: the bow ramp down
    Unit { name: "lcm8", build: lcm8, ground: 0.0, place: Place::Water([-1140.0, 2290.0]) },
    Unit { name: "lcm8-ramp", build: lcm8_ramp, ground: 0.0, place: Place::Water([-1140.0, 2290.0]) },
    // the BTR-60PB (ngc-models-ground btr60model.rs, native): buttoned up, visors up; `btr60-open`: hatches open, the
    // turret turned, the guns raised, the front wheels steered
    Unit { name: "btr60", build: btr60, ground: 0.0, place: Place::Pad },
    Unit { name: "btr60-open", build: btr60_open, ground: 0.0, place: Place::Pad },
    // ---- end of job D ----
    // ---- sr71cockpit1 (the Blackbird's cockpits: ngc/native-sr71cockpit1) ----
    // the SR-71A parked, canopies open, crew out: `sr71` with the native cockpit built from photographs
    // (ngc-models-air sr71pit.rs), `sr71-port` with the exact port's (its flat picture planes) for comparison
    Unit { name: "sr71", build: sr71_native, ground: ngc_models_air::sr71model::Sr71M::GROUND_Y, place: Place::Pad },
    Unit { name: "sr71-port", build: sr71_port, ground: ngc_models_air::sr71model::Sr71M::GROUND_Y, place: Place::Pad },
    // ---- end of sr71cockpit1 ----
    // ---- edge1 (edge-case sheets: ngc/native-edge1): the machines the player sits in, built as their hosts build
    // them, every articulated part set from `--show-pose` (see `Pose`); ground NAN = the model's lowest point ----
    Unit { name: "uh1h", build: uh1h, ground: f64::NAN, place: Place::Pad },
    Unit { name: "f14a", build: f14a, ground: f64::NAN, place: Place::Pad },
    Unit { name: "fa18a", build: fa18a, ground: f64::NAN, place: Place::Pad },
    Unit { name: "m151", build: m151, ground: f64::NAN, place: Place::Pad },
    Unit { name: "m60a3", build: m60a3, ground: f64::NAN, place: Place::Pad },
    // the second wave: the roster's units with every part from `--show-pose` (the rows above keep their fixed poses)
    Unit { name: "kc130", build: kc130, ground: f64::NAN, place: Place::Pad },
    Unit { name: "m35", build: m35, ground: f64::NAN, place: Place::Pad },
    Unit { name: "m113", build: m113, ground: f64::NAN, place: Place::Pad },
    Unit { name: "ah1t-pose", build: ah1t_pose, ground: f64::NAN, place: Place::Pad },
    Unit { name: "ch46-pose", build: ch46_pose, ground: f64::NAN, place: Place::Pad },
    Unit { name: "ch53d-pose", build: ch53d_pose, ground: f64::NAN, place: Place::Pad },
    Unit { name: "sr71-pose", build: sr71_pose, ground: f64::NAN, place: Place::Pad },
    Unit { name: "lvtp7-pose", build: lvtp7_pose, ground: 0.0, place: Place::Pad },
    Unit { name: "btr60-pose", build: btr60_pose, ground: 0.0, place: Place::Pad },
    Unit { name: "lcm8-pose", build: lcm8_pose, ground: 0.0, place: Place::Water([-1140.0, 2290.0]) },
    Unit {
        name: "pbr-pose",
        build: pbr,
        ground: ngc_models_naval::pbrmodel::pb::WATERLINE,
        place: Place::Water([-1140.0, 2275.0]),
    },
    // ---- end of edge1 ----
];

// ---- edge1 (edge-case sheets: ngc/native-edge1, native-briefs/edge1.md) ----

/// `--show-pose k=v,k=v,...`: the stood unit's articulated parts, handed to the model's own look structure in its
/// own units (radians, metres, 0..1 fractions as the model reads them). `1` / `0` for a switch. A key the unit's
/// build never read is logged after the build ("not used"): that is a state the tool cannot set on that unit.
/// Keys every unit takes (read in [`init`]): `lod=<i>` shows level `i` of every THREE.LOD (the program draws a
/// machine's nearest level only), `burnt=1` chars the whole model (the ground kit's `char_model`).
pub struct Pose {
    vals: Vec<(String, f64)>,
    used: std::sync::Mutex<std::collections::HashSet<String>>,
}

impl Pose {
    pub fn get(&self, k: &str) -> Option<f64> {
        self.used.lock().expect("pose").insert(k.to_string());
        self.vals.iter().find(|(n, _)| n == k).map(|(_, v)| *v)
    }
    pub fn or(&self, k: &str, d: f64) -> f64 {
        self.get(k).unwrap_or(d)
    }
    pub fn on(&self, k: &str) -> bool {
        self.or(k, 0.0) != 0.0
    }
    /// The keys given that nothing read.
    pub fn unused(&self) -> Vec<String> {
        let used = self.used.lock().expect("pose");
        self.vals.iter().filter(|(n, _)| !used.contains(n)).map(|(n, _)| n.clone()).collect()
    }
}

/// The poses from the command line (parsed once): `--show-pose a=1,b=2;c=3` gives two copies of the unit, one a pose
/// (`;` between copies; an empty pose between two `;` is the unit as built).
fn poses() -> &'static Vec<Pose> {
    static P: std::sync::OnceLock<Vec<Pose>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        let raw = args.iter().position(|a| a == "--show-pose").and_then(|i| args.get(i + 1)).cloned();
        raw.unwrap_or_default()
            .split(';')
            .map(|one| {
                let vals = one
                    .split(',')
                    .filter_map(|kv| {
                        let (k, v) = kv.split_once('=').unwrap_or((kv, "1"));
                        let v = match v.trim() {
                            "true" | "on" | "yes" => 1.0,
                            "false" | "off" | "no" => 0.0,
                            "-" | "" if k.trim().is_empty() || k.trim() == "-" => return None,
                            s => s.parse().ok()?,
                        };
                        (!k.trim().is_empty() && k.trim() != "-").then(|| (k.trim().to_string(), v))
                    })
                    .collect();
                Pose { vals, used: Default::default() }
            })
            .collect()
    })
}

/// Which copy [`init`] is building (the pose [`pose`] answers with).
static COPY: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The pose of the copy being built.
pub fn pose() -> &'static Pose {
    let all = poses();
    &all[COPY.load(std::sync::atomic::Ordering::Relaxed).min(all.len() - 1)]
}

/// A world direction from an azimuth (rad, from the nose, positive to the right) and an elevation (rad).
fn dir(az: f64, el: f64) -> ngc_core::three::Vector3 {
    ngc_core::three::Vector3::new(az.sin() * el.cos(), el.sin(), -az.cos() * el.cos())
}

/// A cockpit model's faces drawn and its materials marked as lit through the canopy, then grafted into `md`.
fn graft_pit(md: &mut Model, mut pit: Model, faces: Vec<ngc_geo::model::Texture>, prefix: &str) {
    // the hosts show a cockpit's group only from inside (`cockpit.group.visible = inCockpit`): it is built hidden
    let pr = pit.root;
    pit.graph[pr].visible = true;
    for m in &mut pit.materials {
        m.patches.push(crate::look::INTERIOR.to_string());
    }
    // seen from inside, the body round the cockpit is part of the interior for the look, as huey.rs marks it (and
    // the occlusion bake gives it the interior's short reach: the grafted cockpit is not shut in by the shell)
    for m in &mut md.materials {
        if !m.patches.iter().any(|p| p == crate::look::INTERIOR) {
            m.patches.push(crate::look::INTERIOR.to_string());
        }
    }
    let root = md.root;
    ngc_models_air::sr71pit::graft(md, root, &pit, prefix);
    md.textures.extend(faces);
}

/// The UH-1H as huey.rs builds her (the native refit, her crew in their places) and animates her. Keys (HueyLook):
/// `nr` rotor speed 0..1, `tx` / `ty` tip-path tilt (rad), `coll` 0..1, `cone` (rad), `rotor_hp` (<= 0 broken),
/// `tail_lost`, `ped`, `door` (cargo doors, 1 open), `aim_az` / `aim_el` (the door gun, rad), `firing`, `rockets`
/// (left), `light`, `run`, `n1`, `t` (the clock, s); `crew=0` without her crew; `classic=1` the classic model; `lod_d`
/// (m) the distance the LOD bands are chosen for; `inside=1` the shell hidden and the cockpit grafted in (the seat's
/// view).
fn uh1h(draw: &Draw2d) -> Model {
    use ngc_models_air::hueycockpit::{PanelState, build_huey_cockpit};
    use ngc_models_air::hueyhifi::HueyLook;
    use ngc_models_air::hueymodel::{HueyMesh, build_huey_mesh};
    let p = pose();
    let mut mesh = build_huey_mesh(p.on("classic"));
    if crate::model::native_models()
        && let HueyMesh::HiFi(h) = &mut mesh
    {
        ngc_models_air::hueyrefit::refit_huey(h);
    }
    if p.or("crew", 1.0) != 0.0
        && let HueyMesh::HiFi(h) = &mut mesh
    {
        let mut figures = ngc_infantry::humanfig::HumanFigures::new();
        let places: Vec<_> = h.parts.crew.iter().map(|s| (s.obj, s.seed)).collect();
        for (obj, seed) in places {
            ngc_infantry::crewfig::attach_helo_pilot(&mut h.model, obj, seed, &mut figures);
        }
    }
    let aim = (p.get("aim_az").is_some() || p.get("aim_el").is_some())
        .then(|| dir(p.or("aim_az", std::f64::consts::FRAC_PI_2), p.or("aim_el", 0.0)));
    let look = HueyLook {
        nr: p.or("nr", 0.0),
        tx: p.or("tx", 0.0),
        ty: p.or("ty", 0.0),
        coll: p.or("coll", 0.0),
        cone: p.get("cone"),
        rotor_hp: p.get("rotor_hp"),
        tail_lost: p.on("tail_lost"),
        ped: p.or("ped", 0.0),
        cargo_door: p.get("door"),
        aim,
        firing: p.on("firing"),
        rockets: p.get("rockets"),
        light: p.on("light"),
        run: p.on("run"),
        n1: p.or("n1", 0.0),
    };
    let inside = p.on("inside");
    let t = p.or("t", 0.0);
    mesh.animate(&look, 1.0 / 60.0, t, inside);
    if let HueyMesh::HiFi(h) = &mut mesh {
        // (the first animate spends the build's nearest distance; the probe then counts)
        let root = h.model.root;
        h.model.graph.update_matrix_world(root, false);
        h.probe(ngc_core::three::Vector3::new(0.0, 0.0, p.or("lod_d", 0.0)));
        h.animate(&look, 1.0 / 60.0, t, inside);
        for o in h.parts.shell.clone() {
            h.model.graph[o].visible = !inside;
        }
    }
    let mut model = mesh.model().clone();
    if inside {
        let mut pit = build_huey_cockpit();
        for part in pit.figure_parts.clone() {
            match part.kind {
                "sleeve" => {
                    if let Some(material) = &part.material {
                        ngc_infantry::crewfig::attach_huey_sleeve(&mut pit.model, part.obj, material);
                    }
                }
                "glove" => ngc_infantry::crewfig::attach_huey_glove(
                    &mut pit.model,
                    part.obj,
                    part.side,
                    part.grip_r,
                    part.trigger,
                ),
                _ => {}
            }
        }
        for i in 0..4 {
            pit.update(1.0 / 60.0, &PanelState::default(), i as f64 * 16.7);
        }
        let mut faces = Vec::new();
        for cv in pit.canvases.clone() {
            if let Some(tape) = pit.draw_canvas(&cv.name, &draw.measure) {
                faces.push(draw.texture(&cv.name, &tape, cv.srgb, cv.name.ends_with(".drum")));
            }
        }
        graft_pit(&mut model, pit.model, faces, "pit/");
    }
    model
}

/// The F-14A as tomcat.rs builds her (modex 200, her markings drawn). Keys (TomcatLook): `sweep` (deg, 20..68, 75
/// oversweep), `gear` 0 up..1 down, `canopy` 0..1, `hook`, `flap`, `lef`, `brake`, `stab`, `ail`, `rud`, `steer`,
/// `bar` (launch bar), `n` / `nozzle` / `ab` (both engines), `lights`, `ground` (on the ground, default 1), `modex`,
/// `t`; `inside=1` the cockpits grafted in.
fn f14a(draw: &Draw2d) -> Model {
    use ngc_models_air::tomcatcockpit::build_tomcat_cockpit;
    use ngc_models_air::tomcatmodel::{TomcatLook, build_tomcat_model};
    let p = pose();
    let mut a = build_tomcat_model(p.or("modex", 200.0) as u32);
    let pics = draw.textures(&a.canvas_names(), |n, m| a.draw_canvas(n, m));
    a.model.textures.extend(pics);
    let on_ground = p.or("ground", 1.0) != 0.0;
    let (n, nozzle, ab) = (p.or("n", 0.0), p.or("nozzle", 0.6), p.or("ab", 0.0));
    let look = TomcatLook {
        stab: p.or("stab", 0.0),
        ail: p.or("ail", 0.0),
        rud: p.or("rud", 0.0),
        flap: p.or("flap", 0.0),
        lef: p.or("lef", 0.0),
        brake: p.or("brake", 0.0),
        sweep: p.or("sweep", 20.0),
        on_ground,
        wow: on_ground.then_some([1.0, 1.0, 1.0]),
        vane: p.or("vane", 0.0),
        canopy: p.or("canopy", 0.0),
        gear: p.or("gear", 1.0),
        steer: p.or("steer", 0.0),
        launch_bar: p.on("bar"),
        hook: p.or("hook", 0.0),
        n: [n, n],
        nozzle: [nozzle, nozzle],
        ab: [ab, ab],
        lights: p.or("lights", 1.0) != 0.0,
        ..Default::default()
    };
    let inside = p.on("inside");
    a.animate(&look, 1.0 / 60.0, p.or("t", 0.0), inside);
    if inside {
        // tomcat.rs: the exterior's crew stand-ins (helmets, glareshield, RIO panel, seat backs) are not drawn from a seat
        const NAMES: [&str; 7] = ["helmet", "visor", "torso", "seatBack", "headbox", "glareshield", "rioPanel"];
        for o in a.model.graph.subtree(a.model.root) {
            if NAMES.contains(&a.model.graph[o].name.as_str()) {
                a.model.graph[o].visible = false;
            }
        }
    }
    let mut model = a.model;
    if inside {
        let mut pit = build_tomcat_cockpit();
        let mut faces = Vec::new();
        for name in pit.canvas_names() {
            if let Some(tape) = pit.draw_canvas(&name, &draw.measure) {
                faces.push(draw.texture(&name, &tape, true, false));
            }
        }
        graft_pit(&mut model, std::mem::take(&mut pit.model), faces, "pit/");
    }
    model
}

/// The F/A-18A as jet.rs builds her. Keys (JetLook): `gear`, `canopy`, `hook`, `flap`, `lef`, `brake`, `stab`,
/// `stab_diff`, `ail`, `rud`, `steer`, `bar`, `n` / `nozzle` / `ab`, `lights`, `ground` (default 1), `stores=0` (none
/// on the rails), `t`; `inside=1` the cockpit grafted in.
fn fa18a(draw: &Draw2d) -> Model {
    use ngc_models_air::jetcockpit::build_jet_cockpit;
    use ngc_models_air::jetmodel::{JetLook, build_jet_mesh};
    let p = pose();
    let mut jet = build_jet_mesh(1, None);
    let pics = draw.textures(&jet.canvas_names(), |n, m| jet.draw_canvas(n, m));
    jet.model.textures.extend(pics);
    let on_ground = p.or("ground", 1.0) != 0.0;
    let (n, nozzle, ab) = (p.or("n", 0.0), p.or("nozzle", 1.0), p.or("ab", 0.0));
    let stores = p.get("stores").map(|v| {
        let s = v != 0.0;
        ([s, s], [s; 4])
    });
    let look = JetLook {
        stab: p.or("stab", 0.0),
        stab_diff: p.or("stab_diff", 0.0),
        ail: p.or("ail", 0.0),
        rud: p.or("rud", 0.0),
        flap: p.or("flap", 0.0),
        lef: p.or("lef", 0.0),
        brake: p.or("brake", 0.0),
        canopy: p.or("canopy", 0.0),
        gear: p.or("gear", 1.0),
        wow: on_ground.then_some([1.0, 1.0, 1.0]),
        steer: p.or("steer", 0.0),
        launch_bar: p.on("bar"),
        hook: p.or("hook", 0.0),
        n: [n, n],
        nozzle: [nozzle, nozzle],
        ab: [ab, ab],
        lights: p.on("lights"),
        stores,
    };
    let inside = p.on("inside");
    jet.animate(&look, 1.0 / 60.0, p.or("t", 0.0), inside);
    let mut model = jet.model;
    if inside {
        let mut pit = build_jet_cockpit();
        let mut faces = Vec::new();
        for name in pit.canvas_names() {
            if let Some(tape) = pit.draw_canvas(&name, &draw.measure) {
                faces.push(draw.texture(&name, &tape, true, false));
            }
        }
        graft_pit(&mut model, std::mem::take(&mut pit.model), faces, "pit/");
    }
    model
}

/// The M151A2 as drive.rs builds her (the driver's place, the markings, the panel's first face). Keys: `screen=1`
/// windscreen folded, `top=1` the canvas top, `mount=0` no M60 mount, `driver=1` the driver's hands and arms, `bump`
/// (m, every wheel's travel) or `dy0`..`dy3`, `steer` (rad, the front wheels), `flat0`..`flat3`, `camber`, `spin`.
fn m151(draw: &Draw2d) -> Model {
    use ngc_models_ground::interior::build_interior;
    use ngc_models_ground::m151model::build_m151_mesh;
    use ngc_models_ground::modelkit::{Look, WheelLook};
    let p = pose();
    let mut t = build_m151_mesh(|o| {
        if p.on("screen") {
            o.screen = "down".into();
        }
        if p.on("top") {
            o.top = "canvas".into();
        }
        if p.get("mount") == Some(0.0) {
            o.mount = "none".into();
        }
    });
    let interior = build_interior(&ngc_ground::wheeled::spec::m151(), &mut t.model);
    let canvases = t.canvases.clone();
    let names = ngc_models_ground::canvas::names(&canvases);
    let marks = draw.textures(&names, |n, ms| ngc_models_ground::canvas::draw_seeded(&canvases, n, ms));
    t.model.textures.extend(marks);
    let mut g = ngc_core::rng::Mulberry32::new(1980);
    let bg = std::sync::Arc::new(interior.draw_background(&draw.measure, &mut || g.next_f64()));
    let face = interior.draw_panel(&draw.measure, &bg, &interior.panel_look);
    t.model.textures.push(draw.texture(&interior.canvas.key, &face, true, false));
    interior.set_driver(&mut t.model, p.on("driver"), Some((0x3a3626, 0x4a5232)));
    let bump = p.or("bump", 0.0);
    let wheels = t
        .wheels
        .iter()
        .enumerate()
        .map(|(i, w)| WheelLook {
            dy: p.or(&format!("dy{i}"), bump),
            steer: if w.front { p.or("steer", 0.0) } else { 0.0 },
            spin: p.or("spin", 0.0),
            camber: p.or("camber", 0.0),
            flat: p.or(&format!("flat{i}"), 0.0),
        })
        .collect();
    t.animate(&Look { wheels, lights: p.on("lights"), ..Default::default() });
    t.model
}

/// The M60A3 as tanks.rs builds her (her stencils drawn). Keys (TankLook): `az` / `el` (turret, gun: rad), `recoil`
/// (m), `cup_az`, `mg_el`, `hatch_driver` / `hatch_loader` / `hatch_cupola` 0..1, `tts` (the sight's doors, default
/// 1 open), `light` (the searchlight), `bump` (m, every road wheel) or `bump_l` / `bump_r`, `track` (m, the tracks'
/// position), `thrown_l` / `thrown_r`, `inside` (the shell hidden, the interior mounted as tanks.rs mounts it).
fn m60a3(draw: &Draw2d) -> Model {
    use ngc_models_ground::tankmodel::{TankLook, build_m60a3_mesh};
    let p = pose();
    let mut t = build_m60a3_mesh(3.7, 1.0);
    let bump = p.or("bump", 0.0);
    let travel =
        [vec![p.or("bump_l", bump); t.gear[0].wheels.len()], vec![p.or("bump_r", bump); t.gear[1].wheels.len()]];
    let tp = p.or("track", 0.0);
    let inside = p.on("inside");
    if inside {
        t.set_inside(true);
    }
    t.animate(&TankLook {
        travel: Some(travel),
        track_pos: Some([tp, tp]),
        thrown: [p.on("thrown_l"), p.on("thrown_r")],
        az: p.or("az", 0.0),
        el: p.or("el", 0.0),
        recoil: p.or("recoil", 0.0),
        cup_az: p.or("cup_az", 0.0),
        mg_el: p.or("mg_el", 0.0),
        hatch_driver: p.or("hatch_driver", 0.0),
        hatch_loader: p.or("hatch_loader", 0.0),
        hatch_cupola: p.or("hatch_cupola", 0.0),
        tts: p.get("tts"),
        light: p.or("light", 0.0),
        inside,
    });
    if inside {
        // tanks.rs: the interior's pieces under the hull, the turret and the cupola, its faces drawn, its stations shown
        let mut i = ngc_models_ground::tankinterior::build_tank_interior();
        let faces = draw.textures(&i.canvas_names(), |n, ms| i.draw_canvas(n, ms));
        let root = i.model.root;
        // shown as tanks.rs shows them from a seat: the group and every station, lit as an interior
        i.model.graph[root].visible = true;
        for o in [i.driver, i.gunner, i.commander] {
            i.model.graph[o].visible = true;
        }
        for m in &mut i.model.materials {
            m.patches.push(crate::look::INTERIOR.to_string());
        }
        for (piece, parent) in [(root, t.hull), (i.gunner, t.turret), (i.commander, t.cupola)] {
            i.model.root = piece;
            ngc_models_air::sr71pit::graft(&mut t.model, parent, &i.model, "in/");
        }
        t.model.textures.extend(faces);
    }
    with_marks(t.model, &t.canvases, draw)
}

/// Two numbers `k=a:b` are not in the pose syntax: a pair is two keys, `<k>_az` / `<k>_el` etc.
fn pair(p: &Pose, a: &str, b: &str) -> Option<(f64, f64)> {
    (p.get(a).is_some() || p.get(b).is_some()).then(|| (p.or(a, 0.0), p.or(b, 0.0)))
}

/// The KC-130R as flightline.rs builds her (her crew's heads fitted, her markings). Keys (C130Look): `flap`, `ail`,
/// `ele`, `rud`, `gear`, `steer`, `ramp`, `door` (both paratroop doors), `n` (the four engines' speed: the
/// propellers turn), `t`.
fn kc130(draw: &Draw2d) -> Model {
    use ngc_models_air::c130model::{C130Look, CREW_HEADS, build_c130_mesh};
    let p = pose();
    let mut h = build_c130_mesh(&CREW_HEADS);
    let pics = draw.textures(&h.canvas_names(), |n, m| h.draw_canvas(n, m));
    h.model.textures.extend(pics);
    let n = p.get("n");
    let look = C130Look {
        eng: n.map(|n| [(n, None); 4]),
        flap: p.or("flap", 0.0),
        ail: p.or("ail", 0.0),
        ele: p.or("ele", 0.0),
        rud: p.or("rud", 0.0),
        gear: p.or("gear", 1.0),
        steer: p.or("steer", 0.0),
        ramp: p.or("ramp", 0.0),
        door: p.get("door").map(|d| [d, d]),
        ..Default::default()
    };
    h.animate(&look, 1.0 / 60.0, p.or("t", 0.0), false);
    h.model
}

/// A wheeled kit look from the pose: `bump` / `dy<i>`, `steer` on the wheels `front` says, `flat<i>`.
fn wheels_look(p: &Pose, front: &[bool]) -> ngc_models_ground::modelkit::Look {
    use ngc_models_ground::modelkit::{Look, WheelLook};
    let bump = p.or("bump", 0.0);
    let wheels = front
        .iter()
        .enumerate()
        .map(|(i, &f)| WheelLook {
            dy: p.or(&format!("dy{i}"), bump),
            steer: if f { p.or("steer", 0.0) } else { 0.0 },
            spin: p.or("spin", 0.0),
            camber: p.or("camber", 0.0),
            flat: p.or(&format!("flat{i}"), 0.0),
        })
        .collect();
    Look { wheels, lights: p.on("lights"), ..Default::default() }
}

/// The M35A2 as drive.rs builds her (the ring mount, the bows, the seats down; the driver's place; the markings).
/// Keys: `cover=1` the canvas cover on, `bows=0` none, `ring=0`, `screen=1` folded, `bump` / `dy<i>`, `steer`
/// (the front axle's wheels: the first two), `flat<i>`, `driver=1`.
fn m35(draw: &Draw2d) -> Model {
    use ngc_models_ground::interior::build_interior;
    use ngc_models_ground::m35model::build_m35_mesh;
    let p = pose();
    let mut t = build_m35_mesh(|o| {
        o.ring = p.or("ring", 1.0) != 0.0;
        o.cover = if p.on("cover") {
            "on".into()
        } else if p.or("bows", 1.0) != 0.0 {
            "bows".into()
        } else {
            "none".into()
        };
        o.seats = "down".into();
        if p.on("screen") {
            o.screen = Some("down".into());
        }
    });
    let interior = build_interior(&ngc_ground::wheeled::spec::m35(), &mut t.model);
    let canvases = t.canvases.clone();
    let names = ngc_models_ground::canvas::names(&canvases);
    let marks = draw.textures(&names, |n, ms| ngc_models_ground::canvas::draw_seeded(&canvases, n, ms));
    t.model.textures.extend(marks);
    let mut g = ngc_core::rng::Mulberry32::new(1980);
    let bg = std::sync::Arc::new(interior.draw_background(&draw.measure, &mut || g.next_f64()));
    let face = interior.draw_panel(&draw.measure, &bg, &interior.panel_look);
    t.model.textures.push(draw.texture(&interior.canvas.key, &face, true, false));
    interior.set_driver(&mut t.model, p.on("driver"), Some((0x3a3626, 0x4a5232)));
    let front: Vec<bool> = (0..t.wheels.len()).map(|i| i < 2).collect();
    t.animate(&wheels_look(p, &front));
    t.model
}

/// The M113A2 as tanks.rs builds her. Keys (ApcLook): `mg_az` / `mg_el`, `ramp` 0..1, `vane` (the trim vane),
/// `hatch_driver` / `hatch_cupola` / `hatch_cargo`, `bump` / `bump_l` / `bump_r`, `track`, `thrown_l` / `thrown_r`.
fn m113(draw: &Draw2d) -> Model {
    use ngc_models_ground::m113model::{ApcLook, build_m113_mesh};
    let p = pose();
    let mut a = build_m113_mesh(8.3, 1.0, false, ("2-41IN", "C-12"));
    let bump = p.or("bump", 0.0);
    let travel =
        [vec![p.or("bump_l", bump); a.gear[0].wheels.len()], vec![p.or("bump_r", bump); a.gear[1].wheels.len()]];
    let tp = p.or("track", 0.0);
    a.animate(&ApcLook {
        travel: Some(travel),
        track_pos: Some([tp, tp]),
        thrown: [p.on("thrown_l"), p.on("thrown_r")],
        mg_az: p.or("mg_az", 0.0),
        mg_el: p.or("mg_el", 0.0),
        ramp: p.or("ramp", 0.0),
        vane: p.or("vane", 0.0),
        hatch_driver: p.or("hatch_driver", 0.0),
        hatch_cupola: p.or("hatch_cupola", 0.0),
        hatch_cargo: p.or("hatch_cargo", 0.0),
        inside: false,
    });
    with_marks(a.model, &a.canvases, draw)
}

/// The AH-1T. Keys (Ah1tLook): `nr`, `turret_az` / `turret_el` (rad), `run`, `t`.
fn ah1t_pose(draw: &Draw2d) -> Model {
    use ngc_models_air::ah1tmodel::{Ah1tLook, build_ah1t};
    let p = pose();
    let mut a = build_ah1t();
    let look = Ah1tLook { nr: p.get("nr"), turret: pair(p, "turret_az", "turret_el"), run: p.on("run") };
    a.animate(&look, 1.0 / 60.0, p.or("t", 0.0));
    let pics = draw.textures(&a.canvas_names(), |n, m| a.draw_canvas(n, m));
    a.model.textures.extend(pics);
    a.model
}

/// The CH-46. Keys (Ch46Look): `nr`, `cone`, `coll`, `f_tx` / `f_ty` and `a_tx` / `a_ty` (the two rotors'
/// tip-path tilts), `ramp`, `run`, `light`, `n1`, `gun_az` / `gun_el`, `firing`, `t`.
fn ch46_pose(_: &Draw2d) -> Model {
    use ngc_models_air::ch46model::{Ch46Look, Ch46Opts, build_ch46_mesh};
    let p = pose();
    let mut dice = ngc_core::rng::Mulberry32::new(0x46_22_3a);
    let mut c = build_ch46_mesh(&Ch46Opts::default(), &mut || dice.next_f64());
    let look = Ch46Look {
        nr: p.get("nr"),
        cone: p.get("cone"),
        coll: p.get("coll"),
        f: pair(p, "f_tx", "f_ty"),
        a: pair(p, "a_tx", "a_ty"),
        ramp: p.get("ramp"),
        run: p.on("run"),
        light: p.on("light"),
        n1: p.get("n1"),
        gun_aim: pair(p, "gun_az", "gun_el").map(|(az, el)| dir(az, el)),
        gun_firing: p.on("firing"),
    };
    c.animate(&look, 1.0 / 60.0, p.or("t", 0.0));
    c.model
}

/// The CH-53D. Keys (Ch53dLook): `nr`, `ramp`, `door`, `run`, `t`.
fn ch53d_pose(draw: &Draw2d) -> Model {
    use ngc_models_air::ch53dmodel::{Ch53dLook, build_ch53d};
    let p = pose();
    let mut a = build_ch53d();
    let look = Ch53dLook { nr: p.get("nr"), ramp: p.or("ramp", 0.0), door: p.or("door", 0.0), run: p.on("run") };
    a.animate(&look, 1.0 / 60.0, p.or("t", 0.0));
    let pics = draw.textures(&a.canvas_names(), |n, m| a.draw_canvas(n, m));
    a.model.textures.extend(pics);
    a.model
}

/// The SR-71A with the native cockpit (as `sr71`). Keys (Sr71Look): `canopy` (default 1), `gear` (default 1),
/// `elev` (both elevons), `roll` (elevons differential), `rud`, `spike` (both: 0 forward .. 1 aft), `steer`,
/// `chute=1` deployed, `lights`, `n` / `egt` (both engines), `ground` (default 1).
fn sr71_pose(draw: &Draw2d) -> Model {
    use ngc_models_air::sr71draw::Sr71Controls;
    use ngc_models_air::sr71model::{Sr71Look, build_sr71_model};
    use ngc_models_air::sr71pit::{build_sr71_pit, graft};
    let p = pose();
    let mut a = build_sr71_model("17972");
    let (elev, roll, spike) = (p.or("elev", 0.0), p.or("roll", 0.0), p.or("spike", 0.0));
    let look = Sr71Look {
        canopy: p.or("canopy", 1.0),
        gear: p.or("gear", 1.0),
        on_ground: p.or("ground", 1.0) != 0.0,
        elev_l: elev + roll,
        elev_r: elev - roll,
        rud: p.or("rud", 0.0),
        spike: [spike, spike],
        steer: p.or("steer", 0.0),
        chute: if p.on("chute") { "deployed".into() } else { String::new() },
        lights: p.on("lights"),
        eng: p.get("n").map(|n| [(n, p.or("egt", 0.0)); 2]),
        ..Default::default()
    };
    a.animate(&look, 1.0 / 60.0, p.or("t", 0.0), true);
    let pics = draw.textures(&a.canvas_names(), |n, m| a.draw_canvas(n, m));
    a.model.textures.extend(pics);
    let root = a.model.root;
    let (st, extra, sys) = sr71_ready();
    let inp = Sr71Controls { throttle: Some([0.0, 0.0]), ..Default::default() };
    let mut pit = build_sr71_pit();
    pit.update(&st, &inp, 0.2, &extra, &sys);
    let pics = draw.textures(&pit.canvas_names(), |n, m| pit.draw_canvas(n, m));
    graft(&mut a.model, root, &pit.model, "pit/");
    a.model.textures.extend(pics);
    a.model
}

/// The LVTP-7. Keys (Lvtp7Look): `ramp`, `door`, `cargo` (both hatches), `turret_az`, `mg_el`, `hatch_driver`,
/// `hatch_cmdr`, `track`.
fn lvtp7_pose(draw: &Draw2d) -> Model {
    use ngc_models_ground::lvtp7model::{Lvtp7Look, build_lvtp7};
    let p = pose();
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    let tp = p.or("track", 0.0);
    v.animate(&Lvtp7Look {
        ramp: p.or("ramp", 0.0),
        door: p.or("door", 0.0),
        cargo: [p.or("cargo", 0.0); 2],
        turret_az: p.or("turret_az", 0.0),
        mg_el: p.or("mg_el", 0.0),
        hatch_driver: p.or("hatch_driver", 0.0),
        hatch_cmdr: p.or("hatch_cmdr", 0.0),
        track_pos: [tp, tp],
    });
    with_marks(v.model, &v.canvases, draw)
}

/// The BTR-60PB. Keys (Btr60Look): `steer`, `roll`, `turret_az`, `gun_el`, `crew_hatch`, `troop_hatch` (both
/// of each), `visors_shut`.
fn btr60_pose(draw: &Draw2d) -> Model {
    use ngc_models_ground::btr60model::{Btr60Look, build_btr60};
    let p = pose();
    let mut v = build_btr60(4.1, 0.6, "245");
    v.animate(&Btr60Look {
        steer: p.or("steer", 0.0),
        roll: p.or("roll", 0.0),
        turret_az: p.or("turret_az", 0.0),
        gun_el: p.or("gun_el", 0.0),
        crew_hatch: [p.or("crew_hatch", 0.0); 2],
        troop_hatch: [p.or("troop_hatch", 0.0); 2],
        visors_shut: p.or("visors_shut", 0.0),
    });
    with_marks(v.model, &v.canvases, draw)
}

/// The LCM-8. Keys (LcmLook): `ramp` (rad, `dims::RAMP_DOWN` down), `anchor`.
fn lcm8_pose(draw: &Draw2d) -> Model {
    use ngc_models_naval::lcm8::{LcmLook, build_lcm8};
    let p = pose();
    let mut c = build_lcm8(None);
    c.animate(&LcmLook { ramp: p.get("ramp"), anchor_out: p.on("anchor") });
    let marks = draw.textures(&c.canvas_names(), |n, ms| c.draw_canvas(n, ms));
    let mut model = c.model;
    model.textures.extend(marks);
    model
}

/// What every unit takes after its build (`lod`, `burnt`), and the model's bounds and levels for the log; returns
/// the model frame's lowest point (the ground for a row whose ground is NAN).
fn edge_after(name: &str, model: &mut Model) -> f64 {
    let p = pose();
    if let Some(i) = p.get("lod") {
        let i = i as usize;
        for (_, levels) in &mut model.lods {
            if i < levels.len() {
                let l = levels.remove(i);
                levels.insert(0, l);
            }
        }
    }
    // RenderKit's ranged levels (`rklod:<near>:<far>`, drawn by the camera's distance): `rk=<i>` draws what the
    // program draws at a distance inside the i-th level (its near distance x 1.2 + 10 m: every range that covers it,
    // the level and the details that reach that far), at every distance, and hides the rest
    if let Some(i) = p.get("rk") {
        let range_of = |p: &str| {
            let mut it = p.strip_prefix("rklod:")?.split(':');
            Some((
                it.next()?.parse::<f64>().ok()?,
                it.next().and_then(|f| f.parse::<f64>().ok()).unwrap_or(f64::INFINITY),
            ))
        };
        let mut nears: Vec<f64> =
            model.materials.iter().flat_map(|m| m.patches.iter().filter_map(|p| range_of(p).map(|r| r.0))).collect();
        nears.sort_by(f64::total_cmp);
        nears.dedup();
        if let Some(&near) = nears.get(i as usize) {
            let d = near * 1.2 + 10.0;
            for m in &mut model.materials {
                for patch in &mut m.patches {
                    if let Some((n, f)) = range_of(patch) {
                        *patch = if n <= d && d < f { "rklod:0:1e9".into() } else { "rklod:1e8:1e9".into() };
                    }
                }
            }
            info!("showcase: rk={i}: what is drawn at {d:.0} m (the ranged levels start at {nears:?} m)");
        }
    }
    if p.on("burnt") {
        let root = model.root;
        ngc_models_ground::modelkit::char_model(model, root, true, &mut Default::default());
    }
    // the bounds of what is solid: a transparent part (a light's beam, a rotor's blur disc, glass) does not stand
    // on the ground
    let mut solid = model.clone();
    let clear: Vec<_> = solid
        .scene
        .meshes
        .iter()
        .filter(|(_, part)| solid.material(&part.material).is_none_or(|m| m.transparent))
        .map(|(o, _)| *o)
        .collect();
    for o in clear {
        solid.graph[o].visible = false;
    }
    let b = ngc_models_air::measure::Soup::of(&mut solid, &|_| true).bounds();
    let levels: Vec<String> = model
        .lods
        .iter()
        .map(|(_, l)| l.iter().map(|(_, d)| format!("{d:.0}")).collect::<Vec<_>>().join("/"))
        .collect();
    info!(
        "showcase: {name} bounds x {:.2}..{:.2}, y {:.2}..{:.2}, z {:.2}..{:.2} (span {:.2}, height {:.2}, length {:.2}); \
         {} THREE.LOD objects (levels from m: {})",
        b.min.x,
        b.max.x,
        b.min.y,
        b.max.y,
        b.min.z,
        b.max.z,
        b.max.x - b.min.x,
        b.max.y - b.min.y,
        b.max.z - b.min.z,
        model.lods.len(),
        if levels.is_empty() { "none".to_string() } else { levels.join(", ") }
    );
    p.get("lift"); // (read by init after this report)
    let unused = p.unused();
    if !unused.is_empty() {
        warn!("showcase: {name}: pose keys not used (states this unit cannot be put in): {}", unused.join(", "));
    }
    if b.is_empty() { 0.0 } else { b.min.y }
}

/// `--show-seq <file>`: one picture a line, all from one run (a run costs its start-up; a view costs a second). A
/// line: `<png> [m|g] x y z tx ty tz [fov_deg [near]]`: world metres, or with `m` the stood model's frame (x right, y
/// up, nose along -z), with `g` the same axes from the ground under the model's origin (y = height above the ground);
/// the fov vertical, 60 by default; the near plane 0.3 m by default (a seat's view of a panel within reach wants less). Each view is held `hold` frames (the first line
/// may be `hold <n>`, default 75: the exposure settles) before its screenshot; the first starts at frame `start`
/// (`start <n>`, default 200: the ground and the model's textures are in). The run's own `--shot` comes after.
#[derive(Resource, Debug, Default)]
pub struct Seq {
    views: Vec<(String, usize, char, [f32; 6], f32, f32)>,
    hold: u32,
    start: u32,
    frame: u32,
}

fn seq_from_args() -> Option<Seq> {
    let args: Vec<String> = std::env::args().collect();
    let file = args.iter().position(|a| a == "--show-seq").and_then(|i| args.get(i + 1))?;
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => {
            error!("showcase: --show-seq {file}: {e}");
            return None;
        }
    };
    let mut seq = Seq { hold: 75, start: 200, ..Default::default() };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let w: Vec<&str> = line.split_whitespace().collect();
        match w[0] {
            "hold" => seq.hold = w.get(1).and_then(|v| v.parse().ok()).unwrap_or(seq.hold),
            "start" => seq.start = w.get(1).and_then(|v| v.parse().ok()).unwrap_or(seq.start),
            path => {
                // `@<i>`: the view is of copy i (the others hidden)
                let (copy, w) = match w.get(1).and_then(|c| c.strip_prefix('@')).and_then(|c| c.parse().ok()) {
                    Some(i) => (i, [&w[..1], &w[2..]].concat()),
                    None => (0, w.clone()),
                };
                let frame = match w.get(1) {
                    Some(&"m") => 'm',
                    Some(&"g") => 'g',
                    _ => 'w',
                };
                let n: Vec<f32> = w[if frame == 'w' { 1 } else { 2 }..].iter().filter_map(|v| v.parse().ok()).collect();
                if n.len() < 6 {
                    error!("showcase: --show-seq: not a view: {line}");
                    continue;
                }
                let cam = [n[0], n[1], n[2], n[3], n[4], n[5]];
                seq.views.push((
                    path.to_string(),
                    copy,
                    frame,
                    cam,
                    n.get(6).copied().unwrap_or(60.0),
                    n.get(7).copied().unwrap_or(0.3),
                ));
            }
        }
    }
    info!("showcase: --show-seq {file}: {} views, {} frames each from frame {}", seq.views.len(), seq.hold, seq.start);
    Some(seq)
}

/// Puts the camera at each view of the sequence in turn and takes its picture.
fn run_seq(
    mut commands: Commands,
    mut seq: ResMut<Seq>,
    place: Option<Res<EdgePlace>>,
    mut shown: Query<&mut Visibility>,
    cam: Single<(&mut Transform, &mut Projection), crate::MainCam>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let f = seq.frame;
    seq.frame += 1;
    if f < seq.start || seq.hold == 0 {
        return;
    }
    let (i, k) = (((f - seq.start) / seq.hold) as usize, (f - seq.start) % seq.hold);
    let Some((path, copy, frame, c, fov, near)) = seq.views.get(i).cloned() else { return };
    let (mut tf, mut proj) = cam.into_inner();
    if k == 0 {
        let (mut eye, mut at) = (Vec3::new(c[0], c[1], c[2]), Vec3::new(c[3], c[4], c[5]));
        if let Some(pl) = &place {
            for (j, (e, ..)) in pl.copies.iter().enumerate() {
                if let Ok(mut v) = shown.get_mut(*e) {
                    *v = if j == copy { Visibility::Inherited } else { Visibility::Hidden };
                }
            }
        }
        if frame != 'w' {
            let Some(pl) = &place else {
                error!("showcase: --show-seq: a model-frame view without a stood model: {path}");
                return;
            };
            let Some(&(_, tf, ground)) = pl.copies.get(copy).or(pl.copies.last()) else { return };
            let lift = if frame == 'g' { Vec3::Y * ground } else { Vec3::ZERO };
            (eye, at) = (tf.transform_point(eye + lift), tf.transform_point(at + lift));
        }
        *tf = Transform::from_translation(eye).looking_at(at, Vec3::Y);
        if let Projection::Perspective(p) = &mut *proj {
            p.fov = fov.to_radians();
            p.near = near;
        }
    }
    if k + 1 == seq.hold {
        info!("showcase: view {} of {}: {path}", i + 1, seq.views.len());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
}

/// Where [`init`] stood the model: its placement and the model frame's ground height (for `--show-seq`'s `m` / `g`).
#[derive(Resource, Clone, Debug)]
pub struct EdgePlace {
    /// every copy: its root entity, its placement, the model frame's ground height
    pub copies: Vec<(Entity, Transform, f32)>,
}

// ---- end of edge1 ----

// ---- roster job C (air, second wave: ngc/native-roster-air2) ----

/// The CH-53D Sea Stallion (ngc-models-air ch53dmodel.rs), parked: rotors stopped, ramp and aft door closed.
fn ch53d(draw: &Draw2d) -> Model {
    ch53d_posed(draw, 0.0)
}

/// The CH-53D with her ramp down on the ground and the aft cargo door raised (the cabin seen from behind).
fn ch53d_open(draw: &Draw2d) -> Model {
    ch53d_posed(draw, 1.0)
}

fn ch53d_posed(draw: &Draw2d, open: f64) -> Model {
    use ngc_models_air::ch53dmodel::{Ch53dLook, build_ch53d};
    let mut a = build_ch53d();
    a.animate(&Ch53dLook { ramp: open, door: open, ..Default::default() }, 0.0, 0.0);
    let pics = draw.textures(&a.canvas_names(), |n, m| a.draw_canvas(n, m));
    a.model.textures.extend(pics);
    a.model
}

// ---- end of job C ----

// ---- roster job B (ground and sea: ngc/native-roster-ground) ----

/// A ground model with its canvases drawn (the vehicle numbers: ngc-models-ground canvas.rs, as tanks.rs draws them).
fn with_marks(mut model: Model, canvases: &[ngc_models_ground::modelkit::CanvasTex], draw: &Draw2d) -> Model {
    use ngc_models_ground::canvas as mkcanvas;
    let names = mkcanvas::names(canvases);
    let marks = draw.textures(&names, |n, ms| mkcanvas::draw_seeded(canvases, n, ms));
    model.textures.extend(marks);
    model
}

/// The LVTP-7 (ngc-models-ground lvtp7model.rs): buttoned up, ramp raised; its frame's y 0 is the ground.
fn lvtp7(draw: &Draw2d) -> Model {
    let v = ngc_models_ground::lvtp7model::build_lvtp7(8.3, 1.0, "D10");
    with_marks(v.model, &v.canvases, draw)
}

/// The LVTP-7 open: ramp down and its door open, cargo hatches open, the hatches up, the turret turned 30 degrees.
fn lvtp7_open(draw: &Draw2d) -> Model {
    use ngc_models_ground::lvtp7model::{Lvtp7Look, build_lvtp7};
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    v.animate(&Lvtp7Look {
        ramp: 1.0,
        door: 1.0,
        cargo: [1.0, 1.0],
        turret_az: 0.52,
        hatch_driver: 1.0,
        hatch_cmdr: 1.0,
        ..Default::default()
    });
    with_marks(v.model, &v.canvases, draw)
}

/// The PBR Mk II (ngc-models-naval pbrmodel.rs): no canvases; its frame's y 0 is the baseline.
fn pbr(_: &Draw2d) -> Model {
    ngc_models_naval::pbrmodel::build_pbr().model
}

// ---- end of job B ----

// ---- roster job D (ground and sea, second wave: ngc/native-roster-ground2) ----

/// The LVTP-7 with her ramp down, everything else shut (lvtp7interior.rs: the troop compartment behind it).
fn lvtp7_ramp(draw: &Draw2d) -> Model {
    use ngc_models_ground::lvtp7model::{Lvtp7Look, build_lvtp7};
    let mut v = build_lvtp7(8.3, 1.0, "D10");
    v.animate(&Lvtp7Look { ramp: 1.0, ..Default::default() });
    with_marks(v.model, &v.canvases, draw)
}

/// The LCM-8 with her hull number drawn (lcm8.rs's canvases).
fn lcm8_with(ramp: Option<f64>, draw: &Draw2d) -> Model {
    use ngc_models_naval::lcm8::{LcmLook, build_lcm8};
    let mut c = build_lcm8(None);
    c.animate(&LcmLook { ramp, anchor_out: false });
    let marks = draw.textures(&c.canvas_names(), |n, ms| c.draw_canvas(n, ms));
    let mut model = c.model;
    model.textures.extend(marks);
    model
}

fn lcm8(draw: &Draw2d) -> Model {
    lcm8_with(None, draw)
}

fn lcm8_ramp(draw: &Draw2d) -> Model {
    lcm8_with(Some(ngc_models_naval::lcm8::dims::RAMP_DOWN), draw)
}

/// The BTR-60PB (ngc-models-ground btr60model.rs): its frame's y 0 is the ground; the tactical number drawn.
fn btr60(draw: &Draw2d) -> Model {
    let v = ngc_models_ground::btr60model::build_btr60(4.1, 0.6, "245");
    with_marks(v.model, &v.canvases, draw)
}

/// The BTR-60PB open: the crew's and the troops' hatches open, the turret turned 40 degrees left, the guns at +12,
/// the front wheels steered 15 degrees left.
fn btr60_open(draw: &Draw2d) -> Model {
    use ngc_models_ground::btr60model::{Btr60Look, build_btr60};
    let mut v = build_btr60(4.1, 0.6, "245");
    v.animate(&Btr60Look {
        steer: 0.26,
        turret_az: 0.70,
        gun_el: 0.21,
        crew_hatch: [1.0, 1.0],
        troop_hatch: [1.0, 1.0],
        ..Default::default()
    });
    with_marks(v.model, &v.canvases, draw)
}

// ---- end of job D ----

// ---- sr71cockpit1 (the Blackbird's cockpits: ngc/native-sr71cockpit1) ----

/// A ready-to-taxi state for the cockpit's dials: engines at idle, 60,000 lb of fuel, gear down, systems on.
fn sr71_ready()
-> (ngc_models_air::sr71draw::Sr71Airframe, ngc_models_air::sr71draw::Sr71Extra, ngc_models_air::sr71pit::Sr71Systems) {
    use ngc_models_air::sr71draw::{Sr71Airframe, Sr71Engine, Sr71Extra};
    let mut a = Sr71Airframe::parked();
    let e =
        Sr71Engine { n: 0.68, egt: 420.0, nozzle: 0.3, ff: 4200.0, spike: 0.0, bypass: 0.2, unstart: 0.0, thr: 0.0 };
    a.eng = [e, e];
    let sys = ngc_models_air::sr71pit::Sr71Systems { fuel_kg: Some(60000.0 / 2.20462), ..Default::default() };
    (a, Sr71Extra { time: 9.0 * 3600.0 + 20.0 * 60.0, ..Default::default() }, sys)
}

/// The SR-71A (sr71model.rs) parked with her canopies open and the crew out, and a cockpit grafted in: the native
/// one (`native`) or the exact port's. Every canvas drawn once, after one update.
fn sr71_with(draw: &Draw2d, native: bool) -> Model {
    use ngc_models_air::sr71draw::Sr71Controls;
    use ngc_models_air::sr71model::{Sr71Look, build_sr71_model};
    use ngc_models_air::sr71pit::{build_sr71_pit, graft};
    let mut a = build_sr71_model("17972");
    a.animate(&Sr71Look { canopy: 1.0, on_ground: true, ..Default::default() }, 0.0, 0.0, true);
    let pics = draw.textures(&a.canvas_names(), |n, m| a.draw_canvas(n, m));
    a.model.textures.extend(pics);
    let root = a.model.root;
    let (st, extra, sys) = sr71_ready();
    let inp = Sr71Controls { throttle: Some([0.0, 0.0]), ..Default::default() };
    if native {
        let mut pit = build_sr71_pit();
        pit.update(&st, &inp, 0.2, &extra, &sys);
        let pics = draw.textures(&pit.canvas_names(), |n, m| pit.draw_canvas(n, m));
        graft(&mut a.model, root, &pit.model, "pit/");
        a.model.textures.extend(pics);
    } else {
        let mut port = ngc_models_air::sr71cockpit::build_sr71_cockpit();
        port.update(&st, &inp, 0.2, &extra);
        let pics = draw.textures(&port.canvas_names(), |n, m| port.draw_canvas(n, m));
        graft(&mut a.model, root, &port.model, "port/");
        a.model.textures.extend(pics);
    }
    a.model
}

fn sr71_native(draw: &Draw2d) -> Model {
    sr71_with(draw, true)
}

fn sr71_port(draw: &Draw2d) -> Model {
    sr71_with(draw, false)
}

// ---- end of sr71cockpit1 ----

/// What `--show` asked for: the unit's name and the extra yaw (degrees).
#[derive(Resource, Clone, Debug)]
pub struct Show {
    pub unit: String,
    pub yaw_deg: f64,
}

/// `--show <unit>` and `--show-yaw <deg>` from the command line (main.rs's parser lets them through).
fn from_args() -> Option<Show> {
    let args: Vec<String> = std::env::args().collect();
    let at = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let unit = at("--show")?;
    let yaw_deg = at("--show-yaw").and_then(|v| v.parse().ok()).unwrap_or(0.0);
    Some(Show { unit, yaw_deg })
}

/// For main.rs's parser: `true` when `k` is one of the showcase's options (its value is taken with it).
pub fn takes(k: &str) -> bool {
    k == "--show" || k == "--show-yaw" || k == "--show-pose" || k == "--show-seq" // edge1: --show-pose, --show-seq
}

/// The model stood by [`init`] (kept for a later animation of the stood model: rotors, turret).
#[allow(dead_code)]
#[derive(Resource)]
pub struct Shown {
    pub name: String,
    pub spawned: Spawned,
}

pub struct ShowcasePlugin;

impl Plugin for ShowcasePlugin {
    fn build(&self, app: &mut App) {
        let Some(show) = from_args() else { return };
        app.insert_resource(show).add_systems(PostStartup, init);
        // edge1: `--show-seq <file>`: several views in one run
        if let Some(seq) = seq_from_args() {
            app.insert_resource(seq).add_systems(Update, run_seq);
        }
    }
}

/// Stands the asked-for unit (after Startup: the ground is the setup's).
fn init(world: &mut World) {
    let show = world.resource::<Show>().clone();
    if show.unit == "list" {
        info!(
            "showcase: units {} (and soldierdraw.rs's marine2, marine2-lineup, marine2-walk)",
            UNITS.iter().map(|u| u.name).collect::<Vec<_>>().join(", ")
        );
        return;
    }
    // ---- soldier2: the new soldier's showcases are stood by soldierdraw.rs
    if crate::soldierdraw::shows(&show.unit) {
        return;
    }
    // ---- end soldier2
    // edge1: `--show a;b;c` with `--show-pose p;q;r`: one copy a pose (and a unit), all on the same spot, the first
    // shown (`--show-seq`'s `@<i>` shows another)
    let names: Vec<String> = show.unit.split(';').map(str::to_string).collect();
    let n = names.len().max(poses().len()).max(1);
    let mut copies = Vec::new();
    let mut first: Option<(String, Spawned)> = None;
    for i in 0..n {
        COPY.store(i, std::sync::atomic::Ordering::Relaxed);
        let name = names.get(i).or(names.last()).cloned().unwrap_or_default();
        let Some(unit) = UNITS.iter().find(|u| u.name == name) else {
            error!(
                "showcase: no unit {:?} (known: {})",
                name,
                UNITS.iter().map(|u| u.name).collect::<Vec<_>>().join(", ")
            );
            return;
        };
        let t = std::time::Instant::now();
        let mut model = (unit.build)(world.resource::<Draw2d>());
        let build_ms = t.elapsed().as_secs_f64() * 1e3;
        // edge1: the keys every unit takes, the bounds in the log, and the lowest point as the ground where it is NAN
        let lowest = edge_after(unit.name, &mut model);
        let unit_ground = if unit.ground.is_nan() { lowest } else { unit.ground };
        // `lift=<m>`: stood that far above the ground (gear up, seen from below)
        let unit_ground = unit_ground - pose().or("lift", 0.0);
        let yaw = crate::hueyworld::SPAWN_YAW + show.yaw_deg.to_radians();
        let (x, y, z) = match unit.place {
            Place::Pad => {
                let ground = world.resource::<crate::huey::Ground>();
                let mut zone = ground.0.lock().expect("ground");
                let pad = zone.pads[0];
                let y = zone.exact(pad.x, pad.z).max(0.0);
                (pad.x, y - unit_ground, pad.z)
            }
            Place::Water([x, z]) => (x, -unit_ground, z),
        };
        let mut state: SystemState<(
            Commands,
            ResMut<Assets<Mesh>>,
            ResMut<Assets<crate::model::ModelMaterial>>,
            ResMut<Assets<Image>>,
        )> = SystemState::new(world);
        let Ok((mut commands, mut meshes, mut materials, mut images)) = state.get_mut(world) else { return };
        let tf = Transform::from_xyz(x as f32, y as f32, z as f32).with_rotation(Quat::from_rotation_y(yaw as f32));
        let spawned = spawn_model(
            &mut commands,
            &mut meshes,
            &mut materials,
            &mut images,
            &model,
            (tf, Name::new(format!("show:{}", unit.name))),
        );
        state.apply(world);
        if i > 0 {
            world.entity_mut(spawned.root).insert(Visibility::Hidden);
        }
        info!(
            "showcase: {} (copy {i}) at x {x:.1}, y {y:.2}, z {z:.1}, yaw {:.1} deg: built in {build_ms:.0} ms, {} mesh parts, {} vertices, {} triangles (all levels)",
            unit.name,
            yaw.to_degrees(),
            spawned.meshes,
            spawned.vertices,
            spawned.triangles
        );
        copies.push((spawned.root, tf, unit_ground as f32));
        if first.is_none() {
            first = Some((unit.name.to_string(), spawned));
        }
    }
    COPY.store(0, std::sync::atomic::Ordering::Relaxed);
    world.insert_resource(EdgePlace { copies }); // edge1
    if let Some((name, spawned)) = first {
        world.insert_resource(Shown { name, spawned });
    }
}
