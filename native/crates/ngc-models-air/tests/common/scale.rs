//! Goal 0 of the models-audit-air brief: one scale for men, machines and buildings. The Marine is the ruler; every row
//! is a real figure with its source against the same figure measured on the built model (`ngc_models_air::measure`),
//! or, where a part is not a model this workspace builds (the JS interiors), read from the code that sizes it (the
//! row says so). Shared by `tests/scale.rs` (pins the table) and `examples/scale.rs` (prints it).
#![allow(dead_code)]

use ngc_core::three::Vector3;
use ngc_infantry::{crewfig, humanfig::HumanFigures, soldiermodel};
use ngc_models_air::measure::{Axis, Bounds, Row, Soup};
use ngc_models_air::{
    ch46model, hueycabin, hueyhifi, hueymodel, hueyrefit, jetcockpit, jetmodel, tomcatcockpit, tomcatmodel,
};
use serde_json::json;

const IN: f64 = 0.0254;
fn ft(f: f64, i: f64) -> f64 {
    (f * 12.0 + i) * IN
}

/// ANSUR 1988 men (Gordon et al. 1989, NATICK/TR-89/044; data file ansurMen.csv, n = 1774, PSU OpenLab; US
/// government work, public domain): means computed from the file, mm.
pub mod ansur {
    pub const STATURE: f64 = 1.7558;
    pub const SITTING_HT: f64 = 0.9139;
    pub const EYE_HT_SITTING: f64 = 0.7920;
    pub const BIDELTOID: f64 = 0.4918;
    pub const ACROMION_HT: f64 = 1.4425;
    /// standing eye height = stature - (sitting height - eye height sitting): the vertex-to-eye distance is the same
    pub const EYE_HT: f64 = STATURE - (SITTING_HT - EYE_HT_SITTING);
}
/// Allowances for the 1980 Marine's kit (estimates, not survey figures): combat boot sole and heel, the M1 helmet's
/// crown over the scalp (suspension standoff + liner + shell + cover), utility jacket sleeves over the deltoids.
pub const BOOT: f64 = 0.030;
pub const M1_CROWN: f64 = 0.035;
pub const SLEEVES: f64 = 0.010;
pub const SPH4_CROWN: f64 = 0.030;

const S_ANSUR: &str = "ANSUR 1988 men, mean (NATICK/TR-89/044, PD)";

pub struct Marine {
    pub height_kit: f64,
    pub height_bare: f64,
    pub eye: f64,
    pub bideltoid: f64,
    pub acromion: f64,
}

fn marine_soup(o: serde_json::Value, figures: &mut HumanFigures) -> (Soup, soldiermodel::Skeleton) {
    let mut sk = soldiermodel::build_marine(&o, figures);
    soldiermodel::pose_skeleton(&mut sk, &soldiermodel::make_pose(&json!({})), 0.0, None, figures);
    sk.update_matrices();
    let soup = Soup::of(&mut sk.model, &|p: &str| p.contains("person"));
    (soup, sk)
}

/// The hero Marine (`detail: 'high'`, the player's own body and close looks), standing at rest.
pub fn marine() -> Marine {
    let mut figures = HumanFigures::new();
    let (kit, sk) = marine_soup(json!({"weapon":null,"detail":"high"}), &mut figures);
    let b = kit.bounds();
    let head = sk.model.graph[sk.bone("head")].matrix_world;
    // humanfig.js EYE: the globe's centre in the head frame
    let eye = Vector3::new(0.0, 0.098, -0.0738).apply_matrix4(&head);
    let ac = Vector3::from_matrix_position(&sk.model.graph[sk.bone("upperArmL")].matrix_world);
    let (bare, _) = marine_soup(json!({"weapon":null,"detail":"high","helmet":false,"vest":false}), &mut figures);
    let bb = bare.bounds();
    let mut wide: f64 = 0.0;
    let mut y = 1.20;
    while y <= 1.50 {
        let s = bare.slab(Axis::Y, y - 0.005, y + 0.005);
        wide = wide.max(s.max.x - s.min.x);
        y += 0.01;
    }
    Marine {
        height_kit: b.max.y - b.min.y,
        height_bare: bb.max.y - bb.min.y,
        eye: eye.y - b.min.y,
        bideltoid: wide,
        acromion: ac.y - b.min.y,
    }
}

fn first_hit(soup: &Soup, o: Vector3, d: Vector3) -> f64 {
    soup.ray(o, d).map(|h| h.0).unwrap_or(f64::NAN)
}

fn row(rows: &mut Vec<Row>, group: &'static str, what: &str, real: f64, source: &'static str, model: f64) {
    rows.push(Row { group, what: what.to_string(), real, source, model });
}

/// Every row of the goal-0 table.
pub fn rows() -> Vec<Row> {
    let mut r = vec![];
    // ------------------------------------------------------------------------------------------- the Marine
    let mn = marine();
    row(
        &mut r,
        "Marine",
        "standing height in boots and M1 helmet",
        ansur::STATURE + BOOT + M1_CROWN,
        "ANSUR 88 stature 1755.8 mm + boot 30 + M1 crown 35 (allowances estimated)",
        mn.height_kit,
    );
    row(
        &mut r,
        "Marine",
        "height in boots, bareheaded",
        ansur::STATURE + BOOT,
        "ANSUR 88 stature + boot 30 mm",
        mn.height_bare,
    );
    row(
        &mut r,
        "Marine",
        "eye height standing, in boots",
        ansur::EYE_HT + BOOT,
        "ANSUR 88: stature - (sitting ht - eye ht sitting) + boot",
        mn.eye,
    );
    row(&mut r, "Marine", "bideltoid breadth (no vest), sleeves", ansur::BIDELTOID + SLEEVES, S_ANSUR, mn.bideltoid);
    row(
        &mut r,
        "Marine",
        "shoulder joint height (rig) vs acromion height - 4 cm",
        ansur::ACROMION_HT + BOOT - 0.04,
        "ANSUR 88 acromion ht 1442.5 mm; the joint centre ~4 cm under the acromion",
        mn.acromion,
    );

    // ------------------------------------------------------------------------------------------- the UH-1H
    huey_rows(&mut r, false);
    huey_rows(&mut r, true);

    // ------------------------------------------------------------------------------------------- the F/A-18A
    let mut j = jetmodel::build_jet_mesh(1, None);
    let js = Soup::of(&mut j.model, &|_| true);
    let jg = -2.05; // fa18trace.js frame: the drawing's wheel contact (JET.GEAR)
    let jb = js.bounds();
    let s_n = "NATOPS A1-F18AC-NFM-000 para 1.1.2 (USN)";
    row(&mut r, "F/A-18A", "height to the top of the fins", ft(15.0, 3.0), s_n, jb.max.y - jg);
    let canopy = js.filter(&|p: &str| p.contains("canopy")).bounds();
    row(&mut r, "F/A-18A", "height to the top of the closed canopy", ft(10.0, 6.0), s_n, canopy.max.y - jg);
    row(&mut r, "F/A-18A", "length", ft(56.0, 0.0), s_n, jb.max.z - jb.min.z);
    row(&mut r, "F/A-18A", "span with wingtip missiles", ft(40.0, 5.0), s_n, jb.max.x - jb.min.x);
    let seat = js.filter(&|p: &str| p.ends_with("seatPan")).bounds();
    let je = jetcockpit::jeye();
    row(
        &mut r,
        "F/A-18A",
        "design eye above the seat pan",
        ansur::EYE_HT_SITTING,
        "ANSUR 88 eye height sitting (on the cushion)",
        je.y - seat.max.y,
    );

    // ------------------------------------------------------------------------------------------- the F-14A
    let mut t = tomcatmodel::build_tomcat_model(201);
    let ts = Soup::of(&mut t.model, &|p: &str| !p.contains("pitot") && !p.contains("strobe"));
    let tg = -2.37; // f14trace.js frame: the static ground line
    let tb = ts.bounds();
    let s_t = "NATOPS 01-F14AAA-1 (1972) fig. 1-1 (USN, PD)";
    row(&mut r, "F-14A", "height (fin tips)", ft(16.0, 0.0), s_t, tb.max.y - tg);
    row(&mut r, "F-14A", "length (no pitot)", ft(61.0, 11.9), s_t, tb.max.z - tb.min.z);
    row(&mut r, "F-14A", "span, 20 deg sweep", ft(64.0, 1.5), s_t, tb.max.x - tb.min.x);
    let tyres = ts.filter(&|p: &str| p.contains("mainGear") && p.ends_with("tyre")).bounds();
    row(&mut r, "F-14A", "main gear track (tyre centres)", ft(16.0, 5.0), s_t, tyres.max.x - tyres.min.x - 0.28);
    let tseat = ts.filter(&|p: &str| p.ends_with("seatBack")).bounds();
    let te = tomcatcockpit::teye();
    let tsill = ts.filter(&|p: &str| p.ends_with("canopySill")).bounds();
    let _ = tseat;
    row(
        &mut r,
        "F-14A",
        "canopy sill above the ground",
        tsill.max.y - tg,
        "(model only: no open figure gives it; listed for the picture test)",
        tsill.max.y - tg,
    );
    let _ = te;

    // ------------------------------------------------------------------------------------------- the CH-46E
    let mut seed = 0.5f64;
    let mut rnd = move || {
        seed = (seed * 9301.0 + 49297.0) % 233280.0 / 233280.0;
        seed
    };
    let mut c = ch46model::build_ch46_mesh(&Default::default(), &mut rnd);
    let cs = Soup::of(&mut c.model, &|p: &str| !p.contains("rotor") && !p.contains("gunner") && !p.contains("doorGun"));
    let cf_dn = first_hit(&cs, Vector3::new(0.0, 0.5, 0.0), Vector3::new(0.0, -1.0, 0.0));
    let cfloor = 0.5 - cf_dn;
    let cu = first_hit(&cs, Vector3::new(0.0, cfloor + 0.05, 0.0), Vector3::new(0.0, 1.0, 0.0));
    row(
        &mut r,
        "CH-46E",
        "cabin height (floor to ceiling, mid cabin)",
        ft(6.0, 0.0),
        "Jane's All the World's Aircraft 1980-81 (c), number only: 6 ft 0 in",
        cu + 0.05,
    );
    let cwl = first_hit(&cs, Vector3::new(0.0, cfloor + 0.9, 0.0), Vector3::new(-1.0, 0.0, 0.0));
    let cwr = first_hit(&cs, Vector3::new(0.0, cfloor + 0.9, 0.0), Vector3::new(1.0, 0.0, 0.0));
    row(
        &mut r,
        "CH-46E",
        "cabin width (mid cabin, 0.9 m up)",
        ft(6.0, 0.0),
        "Jane's 1980-81 (c), number only: 6 ft 0 in",
        cwl + cwr,
    );
    row(
        &mut r,
        "CH-46E",
        "cabin floor above the ground (mid cabin)",
        cfloor - ch46model::ch46m::GROUND,
        "(model only: no open figure; listed)",
        cfloor - ch46model::ch46m::GROUND,
    );

    // ------------------------------------------------------------------------------------------- armour, trucks
    let mut tank = ngc_models_ground::tankmodel::build_m60a3_mesh(1.0, 0.0);
    let tks = Soup::of(&mut tank.model, &|p: &str| !p.contains("ntenna") && !p.contains("whip"));
    let tk = tks.bounds();
    let cup = tks.filter(&|p: &str| p.contains("cupola")).bounds();
    row(
        &mut r,
        "M60A3",
        "height over the cupola",
        3.281,
        "MS52223 (TACOM 1985, PD): 129-3/16 in",
        cup.max.y - tk.min.y.max(-0.0),
    );
    let mut apc = ngc_models_ground::m113model::build_m113_mesh(1.0, 0.0, false, ("", ""));
    let aps = Soup::of(&mut apc.model, &|p: &str| !p.contains("ntenna") && !p.contains("whip"));
    row(
        &mut r,
        "M113A2",
        "height over the M2HB",
        98.3 * IN,
        "TM 55-2350-224-14 fig. 1-4 (HQDA 1993, PD): 98.3 in",
        aps.filter(&|p: &str| p.contains("m2hb")).bounds().max.y,
    );
    let hull = aps.filter(&|p: &str| p.ends_with("hullShell")).bounds();
    row(
        &mut r,
        "M113A2",
        "hull roof height",
        74.0 * IN,
        "TM 55-2350-224-14 fig. 1-4 roof line (74 in as drawn)",
        hull.max.y,
    );

    // ------------------------------------------------------------------------------------------- the built world
    // The village shells (ngc-models-world `house` / `cottage`, arch on: the game's look) measured on their geometry by
    // rays into the front wall, the exact port and its native scale refit (`arch::with_scale_refit`); their floors
    // stand at rooms.js / ngc-world `rooms::LIFT` over the shell's y 0.
    const LIFT: f64 = ngc_world::rooms::LIFT;
    const S_DOOR: &str = "BS 4787 (1972) standard door leaf 6 ft 6 in = 1981 mm (c, number only)";
    for native in [false, true] {
        let grp: &'static str = if native { "Houses native" } else { "Houses" };
        let h = shell("house", native);
        row(&mut r, grp, "house front door: clear height over the floor", 1.981, S_DOOR, h.door_hi - LIFT);
        row(
            &mut r,
            grp,
            "house front door: clear width",
            0.838,
            "BS 4787 external leaf 2 ft 9 in = 838 mm (c, number only)",
            h.door_w,
        );
        row(
            &mut r,
            grp,
            "window sill over the floor (ground floor)",
            0.85,
            "UK domestic practice 0.8-0.9 m; Building Regulations guard height 0.8 m (c, numbers only)",
            h.sill - LIFT,
        );
        let c = shell("cottage", native);
        row(&mut r, grp, "cottage door: clear height over the floor", 1.981, S_DOOR, c.door_hi - LIFT);
        row(
            &mut r,
            grp,
            "cottage window sill over the floor",
            0.85,
            "UK domestic practice 0.8-0.9 m (c, numbers only)",
            c.sill - LIFT,
        );
    }
    row(
        &mut r,
        "Houses",
        "storey (floor to floor)",
        2.75,
        "UK 1919-1939 house: 2.4-2.7 m ceiling + ~0.2 m floor (Tudor Walters 8 ft ceilings)",
        2.8,
    );
    let rise = 2.8 - LIFT;
    let n = (rise / 0.19).round();
    row(
        &mut r,
        "Houses",
        "stair riser (house, ground to first floor)",
        0.19,
        "Building Regulations 1976 H1: private stair rise <= 220 mm; typical 190 mm (c, numbers only)",
        rise / n,
    );
    row(
        &mut r,
        "Ship",
        "island port door (watertight): clear height",
        66.0 * IN,
        "USN standard watertight door 26 x 66 in clear (NAVSEA standard size, number only)",
        1.9,
    );
    row(
        &mut r,
        "Ship",
        "island port door (watertight): clear width",
        26.0 * IN,
        "USN standard watertight door 26 x 66 in",
        0.9,
    );
    row(
        &mut r,
        "Ship",
        "flight deck length (Midway CV-41, 1980) at the game's hull scale",
        298.4,
        "USN CV-41 979 ft overall (PD); the game's deck 126 m = x 0.43 (look-carrier: deliberate)",
        126.0,
    );
    row(
        &mut r,
        "Roads",
        "tarmac (A road) carriageway width",
        7.3,
        "UK DMRB TD 9 standard single carriageway 7.3 m (c, number only)",
        2.0 * 3.3,
    );
    row(
        &mut r,
        "Roads",
        "lane (minor road) carriageway width",
        5.5,
        "UK minor two-way road 5.5 m (DMRB / Design Bulletin 32, c, number only)",
        2.0 * 2.6,
    );
    row(
        &mut r,
        "Pads",
        "helipad diameter against the UH-1H rotor + 2 x 1.2 m",
        hueymodel::HUEY.r * 2.0 + 2.4,
        "(game rule: rotor diameter plus a 1.2 m margin each side; no 1980 doctrine figure for a painted pad)",
        2.0 * 8.5,
    );
    r
}

/// The UH-1H pilot's design eye (hueycockpit.js HUEY_EYE).
pub fn hueyhifi_eye_y() -> f64 {
    ngc_models_air::hueycockpit::HUEY_EYE[1]
}

pub fn bounds_str(b: &Bounds) -> String {
    format!("x {:.3}..{:.3} y {:.3}..{:.3} z {:.3}..{:.3}", b.min.x, b.max.x, b.min.y, b.max.y, b.min.z, b.max.z)
}

/// The UH-1H rows, of the exact port or of its native refit (`hueyrefit`).
fn huey_rows(r: &mut Vec<Row>, native: bool) {
    let grp: &'static str = if native { "UH-1H native" } else { "UH-1H" };
    let mut figures = HumanFigures::new();
    let mut h = if native {
        hueyrefit::build_huey_hifi_native(&hueymodel::HUEY)
    } else {
        hueyhifi::build_huey_hifi(&hueymodel::HUEY)
    };
    let slots: Vec<(ngc_core::three::ObjId, u32)> =
        h.parts.crew.iter().filter(|c| c.role == "heloPilot").map(|c| (c.obj, c.seed)).collect();
    for (slot, seed) in &slots {
        crewfig::attach_helo_pilot(&mut h.model, *slot, *seed, &mut figures);
    }
    let all = Soup::of(&mut h.model, &|_| true);
    let g = hueymodel::HUEY.ground;
    let airframe = all.filter(&|p: &str| {
        !p.contains("cargoDoor")
            && !p.contains("doorGun")
            && !p.contains("m60")
            && !p.contains("rotorHub")
            && !p.contains("pilot")
    });
    let fus = all.filter(&|p: &str| p.ends_with("/fuselage"));
    let belly = fus.in_box(Vector3::new(-2.0, -3.0, -3.0), Vector3::new(2.0, 3.0, 0.8));
    row(
        r,
        grp,
        "fuselage belly above the ground",
        0.44,
        "TM 55-1520-210-10 fig. 2-2 as drawn (0.43-0.45 m at 100.5 px/m; its label 1 ft 3.48 in = 0.393 m disagrees)",
        belly.min.y - g,
    );
    let skids = all.in_box(Vector3::new(-2.0, g, -2.5), Vector3::new(2.0, g + 0.12, 1.0));
    row(
        r,
        grp,
        "width over the skids",
        ft(8.0, 6.6),
        "TM 55-1520-210-10 fig. 2-2 (8 ft 6.6 in)",
        skids.max.x - skids.min.x,
    );
    // the cabin's ceiling: the first thing over the floor, both sides of the centre line (the doghouse deck over the
    // middle, the lining over the shoulders), where the troops sit and stand
    let floor_y = hueycabin::CABIN.floor;
    let mut ceil = f64::INFINITY;
    for (x, z) in [(0.0, -0.8), (0.3, -1.0), (-0.3, -0.6), (0.3, 0.2), (0.0, 0.5)] {
        let y = first_hit(&airframe, Vector3::new(x, -1.0, z), Vector3::new(0.0, 1.0, 0.0)) - 1.0;
        if y > 0.0 {
            ceil = ceil.min(y);
        }
    }
    row(
        r,
        grp,
        "cabin interior height (floor to ceiling)",
        52.0 * IN,
        "TM 55-1520-210-10 fig. 6-8: 49 in door + 3 in to the ceiling (scaled 7.45 px/in, both axes checked)",
        ceil - floor_y,
    );
    let wl = first_hit(&airframe, Vector3::new(0.0, -1.0, -0.8), Vector3::new(-1.0, 0.0, 0.0));
    let wr = first_hit(&airframe, Vector3::new(0.0, -1.0, -0.8), Vector3::new(1.0, 0.0, 0.0));
    row(
        r,
        grp,
        "cargo floor width (wall to wall at the floor)",
        96.0 * IN,
        "TM 55-1520-210-10 fig. 6-8 (96 in)",
        wl + wr,
    );
    // the cargo door opening is cut in the skin by its alpha (hueyhifi.js holeSDF, the DOORWAY box with 0.04 m
    // corners): measured from those constants, the skin's geometry runs on under it
    let (dhz, top) = if native {
        (hueyrefit::DOOR_HZ, hueyrefit::HEADER_Y)
    } else {
        (hueyhifi::DOORWAY_HZ, hueyhifi::DOORWAY_Y + hueyhifi::DOORWAY_HY)
    };
    row(r, grp, "cargo door opening width (sliding door)", 74.0 * IN, "TM 55-1520-210-10 fig. 6-8 (74 in)", 2.0 * dhz);
    row(
        r,
        grp,
        "cargo door opening height (floor to header)",
        49.0 * IN,
        "TM 55-1520-210-10 fig. 6-8: the 49 in arrow runs floor to door header",
        top - floor_y,
    );
    row(
        r,
        grp,
        "cabin floor above the belly (at the door)",
        13.7 * IN,
        "TM 55-1520-210-10 fig. 6-8 scaled (13.7 in)",
        floor_y - belly.min.y,
    );
    row(
        r,
        grp,
        "cabin floor above the ground",
        0.44 + 13.7 * IN,
        "fig. 2-2 belly as drawn (0.44 m) + fig. 6-8 floor-to-belly (13.7 in)",
        floor_y - g,
    );
    let pil = all.filter(&|p: &str| p.ends_with("/pilot"));
    let pilot = pil.bounds();
    if !pilot.is_empty() {
        let seat = pil.in_box(Vector3::new(0.3, -3.0, -1.8), Vector3::new(0.7, 3.0, -1.3));
        row(
            r,
            grp,
            "pilot seated height, seat to SPH-4 top",
            ansur::SITTING_HT + SPH4_CROWN,
            "ANSUR 88 sitting height 913.9 mm + SPH-4 crown 30 mm (estimate)",
            seat.max.y - seat.min.y,
        );
        row(
            r,
            grp,
            "design eye above the pilot's seat (figure's lowest point)",
            ansur::EYE_HT_SITTING,
            "ANSUR 88 eye height sitting 792.0 mm",
            hueyhifi_eye_y() - seat.min.y,
        );
    }
}

/// A village shell's front, measured: the door's opening (bottom, top, width) and a ground-floor window's sill.
pub struct Shell {
    pub door_lo: f64,
    pub door_hi: f64,
    pub door_w: f64,
    pub sill: f64,
}

/// Build a house or a cottage as the chunk builder does (arch on), the port or its refit, and measure its front by
/// rays along -z: a point of the front is open where the ray goes more than 0.05 m behind the wall face (a reveal).
pub fn shell(kind: &'static str, native: bool) -> Shell {
    use ngc_models_world::{Rng, arch, models as md};
    use ngc_world::layout::{Item, P};
    let (w, d) = if kind == "house" { (8.04, 6.8) } else { (7.0, 5.2) };
    let mut it = Item::new(kind, 0.0, 0.0).n("drop", 0.5).n("w", w).n("d", d).n("floors", 2.0);
    for (k, v) in [("wall", 15261896.0), ("roof", 4936027.0), ("door", 15263968.0), ("seed", 223006844.0)] {
        it = it.n(k, v);
    }
    it.set("roofType", P::S("gable"));
    let mut g = ngc_geo::worldkit::Geo::new();
    g.trim = Some(Box::new(ngc_geo::worldkit::Geo::new()));
    arch::set_arch(true);
    let build = |g: &mut ngc_geo::worldkit::Geo| {
        let mut r = Rng::new(1.0);
        if kind == "house" {
            md::house(g, &mut r, &it);
        } else {
            md::cottage(g, &mut r, &it);
        }
    };
    if native {
        arch::with_scale_refit(|| build(&mut g));
    } else {
        build(&mut g);
    }
    arch::set_arch(false);
    let mut soup = Soup::default();
    soup.names.push(kind.to_string());
    for geo in [&g, g.trim.as_deref().unwrap()] {
        for t in geo.p.chunks(9) {
            let p = |k: usize| Vector3::new(t[k], t[k + 1], t[k + 2]);
            soup.tris.push(ngc_models_air::measure::Tri { p: [p(0), p(3), p(6)], obj: 0 });
        }
    }
    let zf = d / 2.0;
    let open = |x: f64, y: f64| {
        soup.ray(Vector3::new(x, y, zf + 2.0), Vector3::new(0.0, 0.0, -1.0)).is_none_or(|h| h.1.z < zf - 0.05)
    };
    let dx = ngc_world::rooms::door_u(&it);
    let span = |f: &dyn Fn(f64) -> bool, a: f64, b: f64| {
        let (mut lo, mut hi) = (f64::NAN, f64::NAN);
        let mut v = a;
        while v <= b {
            if f(v) {
                if lo.is_nan() {
                    lo = v;
                }
                hi = v;
            } else if !lo.is_nan() {
                break; // the first open run only
            }
            v += 0.002;
        }
        (lo, hi + 0.002)
    };
    let (door_lo, door_hi) = span(&|y| open(dx, y), 0.0, 3.0);
    let (x0, x1) = span(&|x| open(x, 1.6), dx - 0.8, dx + 0.8);
    // the first ground-floor window clear of the door
    let win = (0..40)
        .map(|k| -w / 2.0 + 0.3 + k as f64 * 0.2)
        .find(|&x| (x - dx).abs() > 1.4 && open(x, 1.5))
        .unwrap_or(f64::NAN);
    let (sill, _) = span(&|y| open(win, y), 0.3, 2.6);
    Shell { door_lo, door_hi, door_w: x1 - x0, sill }
}
