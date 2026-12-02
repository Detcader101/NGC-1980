//! infantry/humanfig.js. Figure construction uses the shipped source head-bank asset, not replay answers.
use crate::{
    figgeo::{self, BoneWorld, Channels, FigBuilder},
    meshkit::Kit,
    sdfmesh::{self, Joint, Material as Mat, Options, Scalar, SdfKit, Skin, Surface},
    sdfsimplify::{cut_surface, simplify_surface},
};
use ngc_core::{
    jsmath as m,
    three::{Color, Euler, Matrix4, Quaternion, Vector3},
};
use ngc_geo::BufferGeometry;
use serde_json::{Value, json};
use std::{collections::HashMap, rc::Rc, sync::OnceLock};
#[path = "humanfig/attach.rs"]
mod attach;
#[path = "humanfig/gear.rs"]
mod gear;
#[path = "humanfig/headgear.rs"]
mod headgear;
#[path = "humanfig/marine_geometry.rs"]
mod marine_geometry;
#[path = "humanfig/people.rs"]
mod people;
#[path = "humanfig/person_geometry.rs"]
mod person_geometry;
pub use gear::{helmet_sdf, vest_sdf};
pub const SKIN0: u32 = 0xc79a77;
pub fn data() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("humanfig.data.json")).unwrap())
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn material_record(v: &Value) -> Mat {
    Mat {
        col: Scalar::Number(n(v, "col")),
        erdl: n(v, "erdl"),
        mitch: n(v, "mitch"),
        skin: n(v, "skin"),
        fold: n(v, "fold").into(),
        rough: v["rough"].as_f64().unwrap_or(0.9).into(),
        metal: n(v, "metal"),
        paint: n(v, "paint"),
    }
}
pub fn material(name: &str) -> Mat {
    material_record(&data()["M"][name])
}
fn of_mat(of: &Value, k: &str) -> Mat {
    if let Some(name) = of[k].as_str() { material(name) } else { material_record(&of[k]) }
}
fn opt(k: f64, mat: Mat, skin: Skin) -> Options {
    Options { k, material: Some(mat), skin: Some(skin), ..Options::default() }
}
fn sub(k: f64) -> Options {
    Options { k, sub: true, ..Options::default() }
}
pub fn bind_pose() -> &'static BoneWorld {
    static B: OnceLock<BoneWorld> = OnceLock::new();
    B.get_or_init(|| {
        let mut world: BoneWorld = vec![];
        for r in data()["RIG"].as_array().unwrap() {
            let name = r[0].as_str().unwrap();
            let parent = r[1].as_str().unwrap();
            let rot = match name {
                "upperArmL" => [0.0, 0.0, -0.5],
                "upperArmR" => [0.0, 0.0, 0.5],
                "forearmL" | "forearmR" => [0.12, 0.0, 0.0],
                "thighL" => [0.0, 0.0, -0.045],
                "thighR" => [0.0, 0.0, 0.045],
                "shinL" => [0.0, 0.0, 0.045],
                "shinR" => [0.0, 0.0, -0.045],
                _ => [0.0; 3],
            };
            let p = &r[2];
            let local = Matrix4::compose(
                Vector3::new(p[0].as_f64().unwrap(), p[1].as_f64().unwrap(), p[2].as_f64().unwrap()),
                Quaternion::from_euler(Euler::xyz(rot[0], rot[1], rot[2])),
                Vector3::new(1.0, 1.0, 1.0),
            );
            let w = if parent == "root" {
                local
            } else {
                world.iter().find(|(n, _)| n == parent).unwrap().1.multiply(&local)
            };
            world.push((name.into(), w));
        }
        world
    })
}
fn bind(bone: &str) -> Matrix4 {
    bind_pose().iter().find(|(n, _)| n == bone).unwrap().1
}
pub fn at(bone: &str, p: [f64; 3]) -> [f64; 3] {
    let v = Vector3::new(p[0], p[1], p[2]).apply_matrix4(&bind(bone));
    [v.x, v.y, v.z]
}
fn dir_of(bone: &str, d: [f64; 3]) -> [f64; 3] {
    let v = Vector3::new(d[0], d[1], d[2]).transform_direction(&bind(bone));
    [v.x, v.y, v.z]
}
fn rot_of(bone: &str, e: [f64; 3]) -> [f64; 9] {
    let mat = Matrix4::extract_rotation(&bind(bone))
        .multiply(&Matrix4::make_rotation_from_euler(Euler::xyz(e[0], e[1], e[2])));
    let e = mat.elements;
    [e[0], e[4], e[8], e[1], e[5], e[9], e[2], e[6], e[10]]
}
pub fn chains() -> HashMap<String, Skin> {
    let j = |bone: &str, r: f64, ax: Option<[f64; 3]>| Joint {
        p: at(bone, [0.0; 3]),
        ax: ax.unwrap_or_else(|| dir_of(bone, [0.0, 1.0, 0.0])),
        r,
    };
    let mut out = HashMap::new();
    out.insert(
        "torso".into(),
        Skin::Chain {
            bones: ["pelvis", "spine", "chest", "neck", "head"].map(String::from).into(),
            joints: vec![j("spine", 0.06, None), j("chest", 0.09, None), j("neck", 0.035, None), j("head", 0.03, None)],
        },
    );
    out.insert(
        "neck".into(),
        Skin::Chain {
            bones: ["chest", "neck", "head"].map(String::from).into(),
            joints: vec![j("neck", 0.03, None), j("head", 0.035, None)],
        },
    );
    for side in ["L", "R"] {
        let ua = format!("upperArm{side}");
        let fa = format!("forearm{side}");
        let ha = format!("hand{side}");
        let th = format!("thigh{side}");
        let sh = format!("shin{side}");
        let ft = format!("foot{side}");
        out.insert(
            format!("arm{side}"),
            Skin::Chain {
                bones: vec!["chest".into(), ua.clone(), fa.clone(), ha.clone()],
                joints: vec![
                    j(&ua, 0.045, Some(dir_of(&ua, [0.0, -1.0, 0.0]))),
                    j(&fa, 0.035, Some(dir_of(&fa, [0.0, -1.0, 0.0]))),
                    j(&ha, 0.02, Some(dir_of(&ha, [0.0, -1.0, 0.0]))),
                ],
            },
        );
        out.insert(
            format!("leg{side}"),
            Skin::Chain {
                bones: vec!["pelvis".into(), th.clone(), sh.clone(), ft.clone()],
                joints: vec![
                    j(&th, 0.06, Some(dir_of(&th, [0.0, -1.0, 0.0]))),
                    j(&sh, 0.04, Some(dir_of(&sh, [0.0, -1.0, 0.0]))),
                    j(&ft, 0.03, Some(dir_of(&ft, [0.0, -1.0, 0.0]))),
                ],
            },
        );
    }
    out
}
fn creases(mut o: Options, bone: &str, y0: f64, span: f64, amp: f64, freq: f64, seed: f64) -> Options {
    let inv = bind(bone).invert();
    o.disp = Some(Rc::new(move |x, y, z| {
        let v = Vector3::new(x, y, z).apply_matrix4(&inv);
        let u = (v.y - y0) / span;
        if u * u > 4.0 {
            return 0.0;
        }
        let a = m::exp(-u * u);
        let th = m::atan2(v.z, v.x);
        -amp * a * m::max(0.0, m::sin(v.y * freq + 2.2 * m::sin(th * 2.0 + seed) + seed))
    }));
    o.disp_max = amp;
    o
}
fn disp(mut o: Options, f: sdfmesh::Field, max: f64) -> Options {
    o.disp = Some(f);
    o.disp_max = max;
    o
}
/// The complete source body/outfit primitive assembly; optional source settings remain plain data.
pub fn body_sdf(o: &Value) -> SdfKit {
    let mut sk = SdfKit::new();
    let c = chains();
    let b = o["build"].as_f64().unwrap_or(0.5);
    let w = 0.97 + 0.06 * b;
    let mut of = data()["OUTFITS"]["utility"].clone();
    let overlay = if let Some(name) = o["outfit"].as_str() { &data()["OUTFITS"][name] } else { &o["outfit"] };
    if let Some(fields) = overlay.as_object() {
        for (k, v) in fields {
            of[k] = v.clone();
        }
    }
    if o["camo"] == "og107" && of["top"] == "coat" {
        of["top"] = "og".into();
        of["legs"] = "og".into();
    }
    let sleeves = o["sleeves"].as_str().filter(|s| !s.is_empty()).unwrap_or_else(|| s(&of, "sleeves"));
    let cloth = of_mat(&of, "top");
    let trou = of_mat(&of, "legs");
    let skin = material("skin");
    let t = opt(0.05, cloth.clone(), c["torso"].clone());
    sk.ellip(
        [0.0, 0.945, 0.012],
        [0.172 * w, 0.115, 0.122],
        None,
        Options { material: Some(if of["coatHem"] == false { trou.clone() } else { cloth.clone() }), ..t.clone() },
    );
    for sd in [-1.0, 1.0] {
        sk.ellip(
            [sd * 0.068, 0.9, 0.05],
            [0.088, 0.1, 0.08],
            None,
            Options { k: 0.04, material: Some(trou.clone()), ..t.clone() },
        );
    }
    sk.rbox(
        [0.0, 1.205, 0.006],
        [0.166 * w, 0.225, 0.119],
        0.046,
        None,
        disp(
            Options { k: 0.025, ..t.clone() },
            Rc::new(|x, y, _| 0.003 * m::sin(y * 57.0 + x * 18.0) * m::exp(-m::pow((y - 1.07) / 0.12, 2.0))),
            0.003,
        ),
    );
    sk.ellip([0.0, 1.365, 0.012], [0.172 * w, 0.105, 0.107], None, Options { k: 0.025, ..t.clone() });
    for sd in [-1.0, 1.0] {
        sk.capsule(
            [sd * 0.04, 1.46, 0.015],
            [sd * 0.165, 1.43, 0.012],
            0.041,
            0.037,
            Options { k: 0.025, ..t.clone() },
        );
    }
    sk.capsule([0.0, 1.44, 0.012], [0.0, 1.53, 0.0], 0.06, 0.055, opt(0.03, skin.clone(), c["neck"].clone()));
    match s(&of, "collar") {
        "fold" => {
            sk.torus(
                [0.0, 1.465, 0.012],
                0.066,
                0.016,
                Some(&[-0.32, 0.0, 0.0]),
                opt(0.012, cloth.clone(), c["torso"].clone()),
                1.05,
                1.0,
            );
        }
        "zip" => {
            sk.torus(
                [0.0, 1.478, 0.014],
                0.064,
                0.012,
                Some(&[-0.2, 0.0, 0.0]),
                opt(0.01, cloth.clone(), c["torso"].clone()),
                1.05,
                1.0,
            );
        }
        "crew" => {
            sk.torus(
                [0.0, 1.47, 0.014],
                0.062,
                0.009,
                Some(&[-0.25, 0.0, 0.0]),
                opt(0.01, cloth.clone(), c["torso"].clone()),
                1.05,
                1.0,
            );
        }
        _ => {}
    }
    if o["vest"] != true && of["chest"] == "utility" {
        sk.rbox(
            [0.006, 1.2, -0.122],
            [0.012, 0.2, 0.008],
            0.006,
            Some(&[0.03, 0.0, 0.0]),
            opt(0.012, cloth.clone(), c["torso"].clone()),
        );
        for sd in [-1.0, 1.0] {
            sk.rbox(
                [sd * 0.085, 1.29, -0.116],
                [0.05, 0.055, 0.006],
                0.004,
                Some(&[-0.1, sd * 0.25, 0.0]),
                opt(0.005, cloth.clone(), c["torso"].clone()),
            );
            sk.rbox(
                [sd * 0.09, 1.0, -0.115],
                [0.058, 0.06, 0.012],
                0.01,
                Some(&[0.05, sd * 0.3, 0.0]),
                opt(0.012, cloth.clone(), c["torso"].clone()),
            );
        }
    } else if of["chest"] == "flight" {
        sk.capsule([0.0, 1.44, -0.112], [0.0, 0.98, -0.124], 0.0028, 0.0028, sub(0.004));
        for sd in [-1.0, 1.0] {
            sk.rbox(
                [sd * 0.085, 1.3, -0.114],
                [0.05, 0.06, 0.004],
                0.003,
                Some(&[-0.1, sd * 0.25, sd * 0.3]),
                opt(0.004, cloth.clone(), c["torso"].clone()),
            );
        }
    } else if of["chest"] == "shirt" {
        sk.capsule(
            [0.004, 1.44, -0.118],
            [0.004, 0.99, -0.126],
            0.0035,
            0.0035,
            opt(0.006, cloth.clone(), c["torso"].clone()),
        );
        sk.rbox(
            [-0.085, 1.29, -0.115],
            [0.045, 0.05, 0.004],
            0.003,
            Some(&[-0.1, -0.25, 0.0]),
            opt(0.004, cloth.clone(), c["torso"].clone()),
        );
    }
    for sd in [-1.0, 1.0] {
        let side = if sd < 0.0 { "L" } else { "R" };
        let a = c[&format!("arm{side}")].clone();
        let l = c[&format!("leg{side}")].clone();
        let ua = format!("upperArm{side}");
        let fa = format!("forearm{side}");
        let ak = opt(0.01, cloth.clone(), a.clone());
        sk.ellip(
            at(&ua, [sd * 0.006, -0.025, 0.0]),
            [0.064, 0.08, 0.07],
            Some(&rot_of(&ua, [0.0, 0.0, sd * 0.15])),
            Options { k: 0.04, ..ak.clone() },
        );
        if sleeves != "down" {
            let end = if sleeves == "short" { -0.15 } else { -0.2 };
            sk.capsule(
                at(&ua, [0.0, -0.03, 0.0]),
                at(&ua, [0.0, end, 0.004]),
                0.056,
                0.052,
                creases(Options { k: 0.03, ..ak.clone() }, &ua, end + 0.06, 0.05, 0.003, 90.0, sd),
            );
            if sleeves == "rolled" {
                sk.band(
                    at(&ua, [0.0, -0.205, 0.004]),
                    0.05,
                    0.049,
                    0.022,
                    0.0075,
                    Some(&rot_of(&ua, [0.0; 3])),
                    creases(opt(0.006, cloth.clone(), a.clone()), &ua, -0.205, 0.02, 0.0025, 260.0, sd * 2.0),
                    0.006,
                );
            } else {
                sk.band(
                    at(&ua, [0.0, end, 0.004]),
                    0.053,
                    0.051,
                    0.008,
                    0.003,
                    Some(&rot_of(&ua, [0.0; 3])),
                    opt(0.004, cloth.clone(), a.clone()),
                    0.002,
                );
            }
            sk.capsule(
                at(&ua, [0.0, end + 0.03, 0.002]),
                at(&fa, [0.0, 0.0, 0.0]),
                0.043,
                0.037,
                opt(0.02, skin.clone(), a.clone()),
            );
            sk.ellip(
                at(&fa, [0.0, 0.0, 0.012]),
                [0.035, 0.04, 0.034],
                Some(&rot_of(&fa, [0.0; 3])),
                opt(0.025, skin.clone(), a.clone()),
            );
            sk.capsule(
                at(&fa, [0.0, -0.02, 0.0]),
                at(&fa, [0.0, -0.255, 0.0]),
                0.04,
                0.026,
                opt(0.02, skin.clone(), a.clone()),
            );
            sk.ellip(
                at(&fa, [sd * 0.01, -0.075, -0.006]),
                [0.044, 0.085, 0.037],
                Some(&rot_of(&fa, [0.0, 0.0, sd * 0.12])),
                opt(0.035, skin.clone(), a.clone()),
            );
            sk.ellip(
                at(&fa, [0.0, -0.238, 0.0]),
                [0.029, 0.026, 0.02],
                Some(&rot_of(&fa, [0.0; 3])),
                opt(0.02, skin.clone(), a.clone()),
            );
        } else {
            sk.capsule(
                at(&ua, [0.0, -0.03, 0.0]),
                at(&ua, [0.0, -0.2, 0.004]),
                0.056,
                0.05,
                creases(Options { k: 0.03, ..ak.clone() }, &ua, -0.12, 0.05, 0.003, 90.0, sd),
            );
            sk.capsule(
                at(&ua, [0.0, -0.18, 0.004]),
                at(&fa, [0.0, 0.0, 0.01]),
                0.05,
                0.048,
                Options { k: 0.03, ..ak.clone() },
            );
            sk.capsule(
                at(&fa, [0.0, 0.0, 0.01]),
                at(&fa, [0.0, -0.235, 0.0]),
                0.049,
                0.041,
                creases(Options { k: 0.03, ..ak.clone() }, &fa, -0.04, 0.05, 0.004, 80.0, sd),
            );
            sk.band(
                at(&fa, [0.0, -0.24, 0.0]),
                0.041,
                0.037,
                0.016,
                0.004,
                Some(&rot_of(&fa, [0.0; 3])),
                Options { k: 0.008, ..ak },
                0.003,
            );
            sk.ellip(
                at(&fa, [0.0, -0.252, 0.0]),
                [0.028, 0.02, 0.021],
                Some(&rot_of(&fa, [0.0; 3])),
                opt(0.01, if of["gloves"].is_null() { skin.clone() } else { of_mat(&of, "gloves") }, a),
            );
        }
        let th = format!("thigh{side}");
        let sh = format!("shin{side}");
        let ft = format!("foot{side}");
        let lk = opt(0.01, trou.clone(), l.clone());
        sk.capsule(
            at(&th, [sd * 0.008, 0.05, 0.0]),
            at(&th, [0.0, -0.43, 0.0]),
            0.092,
            0.062,
            Options { k: 0.05, ..lk.clone() },
        );
        sk.ellip(
            at(&th, [0.0, -0.17, -0.022]),
            [0.072, 0.15, 0.07],
            Some(&rot_of(&th, [0.0; 3])),
            Options { k: 0.04, ..lk.clone() },
        );
        sk.ellip(
            at(&th, [0.0, -0.2, 0.026]),
            [0.066, 0.15, 0.062],
            Some(&rot_of(&th, [0.0; 3])),
            Options { k: 0.04, ..lk.clone() },
        );
        if of["cargo"] == "utility" {
            sk.rbox(
                at(&th, [sd * 0.078, -0.235, -0.004]),
                [0.016, 0.085, 0.068],
                0.012,
                Some(&rot_of(&th, [0.0, 0.0, sd * 0.06])),
                Options { k: 0.012, ..lk.clone() },
            );
            sk.rbox(
                at(&th, [sd * 0.084, -0.155, -0.004]),
                [0.014, 0.018, 0.072],
                0.008,
                Some(&rot_of(&th, [0.0, 0.0, sd * 0.06])),
                Options { k: 0.006, ..lk.clone() },
            );
        } else if of["cargo"] == "flight" {
            sk.rbox(
                at(&th, [sd * 0.035, -0.2, -0.062]),
                [0.05, 0.075, 0.012],
                0.01,
                Some(&rot_of(&th, [0.05, sd * 0.5, 0.0])),
                Options { k: 0.012, ..lk.clone() },
            );
            sk.rbox(
                at(&sh, [sd * 0.05, -0.12, -0.03]),
                [0.012, 0.06, 0.04],
                0.008,
                Some(&rot_of(&sh, [0.0, sd * 0.4, 0.0])),
                Options { k: 0.01, ..lk.clone() },
            );
        }
        sk.ellip(
            at(&sh, [0.0, 0.0, -0.012]),
            [0.058, 0.065, 0.058],
            Some(&rot_of(&sh, [0.0; 3])),
            creases(Options { k: 0.03, ..lk.clone() }, &sh, 0.04, 0.05, 0.004, 110.0, sd * 3.0),
        );
        sk.capsule(
            at(&sh, [0.0, -0.01, 0.0]),
            at(&sh, [0.0, -0.26, 0.004]),
            0.058,
            0.05,
            Options { k: 0.03, ..lk.clone() },
        );
        sk.ellip(
            at(&sh, [0.0, -0.11, 0.024]),
            [0.054, 0.1, 0.052],
            Some(&rot_of(&sh, [0.0; 3])),
            Options { k: 0.03, ..lk.clone() },
        );
        if of["foot"] == "boot" {
            sk.ellip(
                at(&sh, [0.0, -0.255, 0.004]),
                [0.066, 0.045, 0.068],
                Some(&rot_of(&sh, [0.0; 3])),
                creases(Options { k: 0.02, ..lk.clone() }, &sh, -0.255, 0.03, 0.005, 160.0, sd),
            );
            let bk = opt(0.01, of_mat(&of, "boot"), ft.as_str().into());
            sk.capsule(
                at(&sh, [0.0, -0.27, 0.004]),
                at(&ft, [0.0, 0.0, 0.006]),
                0.05,
                0.045,
                Options {
                    material: Some(if of["chest"] == "utility" { material("bootCanvas") } else { of_mat(&of, "boot") }),
                    skin: Some(l.clone()),
                    k: 0.01,
                    ..bk.clone()
                },
            );
            sk.ellip(at(&ft, [0.0, -0.012, -0.06]), [0.047, 0.04, 0.1], None, Options { k: 0.03, ..bk.clone() });
            sk.ellip(at(&ft, [0.0, -0.025, -0.15]), [0.046, 0.032, 0.05], None, Options { k: 0.025, ..bk.clone() });
            sk.ellip(at(&ft, [0.0, -0.012, 0.03]), [0.043, 0.042, 0.045], None, Options { k: 0.02, ..bk });
            sk.rbox(
                at(&ft, [0.0, -0.05, -0.058]),
                [0.051, 0.008, 0.133],
                0.007,
                None,
                opt(0.004, material("sole"), ft.as_str().into()),
            );
            sk.rbox(
                at(&ft, [0.0, -0.047, 0.035]),
                [0.047, 0.013, 0.045],
                0.006,
                None,
                opt(0.003, material("sole"), ft.as_str().into()),
            );
        } else {
            sk.capsule(
                at(&sh, [0.0, -0.25, 0.004]),
                at(&ft, [0.0, -0.01, 0.006]),
                0.052,
                0.056,
                Options { k: 0.02, ..lk.clone() },
            );
            sk.band(at(&ft, [0.0, -0.012, 0.006]), 0.055, 0.058, 0.006, 0.003, None, Options { k: 0.004, ..lk }, 0.002);
            let bk = opt(0.01, of_mat(&of, "boot"), ft.as_str().into());
            sk.ellip(at(&ft, [0.0, -0.02, -0.07]), [0.045, 0.032, 0.105], None, Options { k: 0.03, ..bk.clone() });
            sk.ellip(at(&ft, [0.0, -0.025, 0.02]), [0.041, 0.034, 0.045], None, Options { k: 0.02, ..bk });
            sk.rbox(
                at(&ft, [0.0, -0.052, -0.055]),
                [0.048, 0.007, 0.128],
                0.006,
                None,
                opt(0.004, material("sole"), ft.as_str().into()),
            );
        }
    }
    if !of["belt"].is_null() && o["belt"] != false {
        sk.band(
            [0.0, of["beltY"].as_f64().unwrap_or(1.005), 0.006],
            0.176 * w,
            0.128,
            of["beltH"].as_f64().unwrap_or(0.027),
            0.006,
            None,
            opt(0.004, of_mat(&of, "belt"), c["torso"].clone()),
            0.004,
        );
    }
    for p in &mut sk.prims {
        if let sdfmesh::Shape::Rbox { c, b, rad, .. } = &p.shape {
            if c[0] == 0.0 && c[1] == 1.205 {
                let h = [b[0] + rad, b[1] + rad, b[2] + rad];
                p.bounds = [c[0] - h[0], c[1] - h[1], c[2] - h[2], c[0] + h[0], c[1] + h[1], c[2] + h[2]];
                p.bounds[2] = -0.24 - p.grow;
                p.bounds[5] = 0.253 - p.grow;
            }
        }
    }
    sk
}
/// SDF recording target for handkit's geometry calls, with the same source nail/material rules.
pub struct SdfHandRecorder<'a> {
    /// Allocations made by handkit before this recorder interprets/discards geometry.
    pub source_uuid_draws: u64,
    pub sdf: &'a mut SdfKit,
    pub xf: Option<Matrix4>,
    pub skin: Skin,
    pub k: f64,
    pub mat: Mat,
    pub nail: Mat,
}
impl<'a> SdfHandRecorder<'a> {
    pub fn new(sdf: &'a mut SdfKit, xf: Option<Matrix4>, skin: Skin, k: f64, mat: Option<Mat>) -> Self {
        let nail = mat.clone().unwrap_or_else(|| {
            let mut m = material("skin");
            m.col = Scalar::Number(0xe0bba4 as f64);
            m.rough = 0.35.into();
            m
        });
        Self { source_uuid_draws: 0, sdf, xf, skin, k, mat: mat.unwrap_or_else(|| material("skin")), nail }
    }
    fn p(&self, p: [f64; 3]) -> [f64; 3] {
        if let Some(xf) = &self.xf {
            let v = Vector3::new(p[0], p[1], p[2]).apply_matrix4(xf);
            [v.x, v.y, v.z]
        } else {
            p
        }
    }
    fn r(&self, eul: [f64; 3]) -> [f64; 9] {
        let mut m = Matrix4::make_rotation_from_euler(Euler::xyz(eul[0], eul[1], eul[2]));
        if let Some(xf) = &self.xf {
            m = Matrix4::extract_rotation(xf).multiply(&m);
        }
        let e = m.elements;
        [e[0], e[4], e[8], e[1], e[5], e[9], e[2], e[6], e[10]]
    }
    fn options(&self, col: u32, k: f64) -> Options {
        opt(k, if col == 0xe0c0ac { self.nail.clone() } else { self.mat.clone() }, self.skin.clone())
    }
    pub fn capsule(&mut self, a: [f64; 3], b: [f64; 3], ra: f64, rb: f64, col: u32) {
        self.sdf.capsule(self.p(a), self.p(b), ra, rb, self.options(col, self.k));
    }
    pub fn ellip(&mut self, r: [f64; 3], col: u32, pos: [f64; 3], rot: [f64; 3]) {
        self.sdf.ellip(self.p(pos), r, Some(&self.r(rot)), self.options(col, self.k * 1.4));
    }
    pub fn rbox(&mut self, w: f64, h: f64, d: f64, r: f64, col: u32, pos: [f64; 3], rot: [f64; 3]) {
        self.sdf.rbox(self.p(pos), [w / 2.0, h / 2.0, d / 2.0], r, Some(&self.r(rot)), self.options(col, self.k * 1.6));
    }
}
impl crate::handkit::HandSink for SdfHandRecorder<'_> {
    fn palm(&mut self, skin: u32) {
        self.rbox(0.078, 0.09, 0.03, 0.011, skin, [0.0, -0.05, 0.002], [0.0; 3]);
    }
    fn segment(&mut self, a: [f64; 3], b: [f64; 3], ra: f64, rb: f64, skin: u32, _: usize, _: usize) {
        self.capsule(a, b, ra, rb, skin);
    }
}
fn step(a: f64, b: f64, x: f64) -> f64 {
    let t = m::max(0.0, m::min(1.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}
/// `HEADGEAR.sph4` (also the source CVC variant): source shell, visor, cups, chin straps and boom microphone.
pub fn sph4_sdf(cvc: bool) -> (SdfKit, Kit) {
    let mut sk = SdfKit::new();
    let h = at("head", [0.0; 3]);
    let p = |x, y, z| [h[0] + x, h[1] + y, h[2] + z];
    let k = opt(0.01, material(if cvc { "cvc" } else { "sph" }), "head".into());
    sk.ellip(p(0.0, 0.118, 0.012), [0.107, 0.118, 0.124], None, k.clone());
    for sd in [-1.0, 1.0] {
        sk.ellip(p(sd * 0.094, 0.085, 0.012), [0.03, 0.05, 0.048], None, Options { k: 0.03, ..k.clone() });
    }
    sk.rbox(p(0.0, 0.08, -0.13), [0.12, 0.075, 0.1], 0.03, None, sub(0.02));
    if !cvc {
        sk.rbox(
            p(0.0, 0.205, -0.075),
            [0.085, 0.022, 0.034],
            0.016,
            Some(&[-0.55, 0.0, 0.0]),
            opt(0.012, material("sph"), "head".into()),
        );
    }
    let mut kit = Kit::default();
    if !cvc {
        kit.rbox(0.02, 0.012, 0.016, 0.004, 0x1a1a1a, [0.0, 0.232, -0.074], [0.0; 3], 1, 1);
    }
    kit.capsule([-0.106, 0.075, -0.02], [-0.06, 0.035, -0.085], 0.004, 0.004, 0x1a1a1a, 6, None, 3, 1);
    kit.capsule([-0.06, 0.035, -0.085], [-0.02, 0.035, -0.105], 0.004, 0.004, 0x1a1a1a, 6, None, 3, 1);
    kit.ellip(0.008, 0.008, 0.008, 0x1a1a1a, [-0.016, 0.035, -0.106], [0.0; 3], 8);
    for sd in [-1.0, 1.0] {
        kit.rbox(0.012, 0.07, 0.004, 0.0015, 0x2a2a24, [sd * 0.075, 0.015, -0.01], [0.15, 0.0, sd * 0.18], 1, 1);
    }
    (sk, kit)
}
pub fn survival_sdf() -> SdfKit {
    let mut sk = SdfKit::new();
    let c = chains();
    let mut mat = Mat::new(0x4e5634);
    mat.fold = 0.6.into();
    mat.rough = 0.9.into();
    let t = opt(0.05, mat, c["torso"].clone());
    sk.ellip([0.0, 1.21, 0.0], [0.184, 0.2, 0.13], None, t.clone());
    for sd in [-1.0, 1.0] {
        let bone = if sd < 0.0 { "upperArmL" } else { "upperArmR" };
        sk.capsule(at(bone, [0.0, 0.06, 0.0]), at(bone, [0.0, -0.25, 0.0]), 0.068, 0.068, sub(0.02));
    }
    sk.capsule([0.0, 1.25, 0.0], [0.0, 1.7, 0.0], 0.09, 0.09, sub(0.03));
    sk.rbox([0.0, 1.2, -0.17], [0.035, 0.3, 0.06], 0.02, None, sub(0.02));
    for sd in [-1.0, 1.0] {
        for y in [1.07, 1.2] {
            sk.rbox(
                [sd * 0.11, y, -0.11],
                [0.04, 0.05, 0.022],
                0.01,
                Some(&[0.0, sd * 0.35, 0.0]),
                Options { k: 0.008, ..t.clone() },
            );
        }
    }
    sk
}
fn add_eyes(b: &mut FigBuilder, face: usize, hero: bool) {
    use crate::meshkit::{PaintColor, PaintMode};
    use ngc_geo::primitives::{SphereParams, sphere_geometry_with};
    let mut sclera = Kit::default();
    let mut cornea = Kit::default();
    let f = &data()["FACES"][face % 5];
    let h = at("head", [0.0; 3]);
    let iris = Color::from_hex(n(f, "iris"));
    for sd in [-1.0, 1.0] {
        let c = [h[0] + sd * 0.0324, h[1] + 0.098, h[2] - 0.0738];
        let r = 0.0118;
        let cap = 0.56;
        let shade = move |x: f64, y: f64, _: f64| {
            let dx = (x - c[0]) / r;
            let dy = (y - c[1]) / r;
            (1.0 - 0.5 * step(-0.05, 0.75, dy)) * (1.0 - 0.3 * step(0.45, 0.95, dx.abs()))
        };
        let mut gs = sphere_geometry_with(SphereParams {
            radius: r,
            width_segments: if hero { 28.0 } else { 12.0 },
            height_segments: if hero { 18.0 } else { 8.0 },
            phi_start: 0.0,
            phi_length: std::f64::consts::TAU,
            theta_start: cap,
            theta_length: std::f64::consts::PI * 0.62 - cap,
        });
        gs.rotate_x(-std::f64::consts::PI / 2.0);
        let p = gs.attribute_mut("position").unwrap();
        for i in 0..p.count() {
            let x = p.get_x(i);
            let sign = if x == 0.0 {
                x
            } else if x < 0.0 {
                -1.0
            } else {
                1.0
            };
            p.set_x(i, x + sign * 0.42 * m::max(0.0, x.abs() - 0.0063));
        }
        gs.compute_vertex_normals();
        sclera.add(
            gs,
            PaintColor::Function {
                f: Rc::new(move |x, y, z| {
                    let dx = (x - c[0]) / r;
                    let base = Color::from_hex(0xb2a597 as f64)
                        .lerp(Color::from_hex(0xb48a7c as f64), 0.35 * step(0.55, 0.95, dx.abs()));
                    base.multiply_scalar(shade(x, y, z)).get_hex()
                }),
                surface: None,
            },
            c,
            [0.0; 3].into(),
            None,
            PaintMode::Vertex,
        );
        let mut gc = sphere_geometry_with(SphereParams {
            radius: r * 1.004,
            width_segments: if hero { 28.0 } else { 12.0 },
            height_segments: if hero { 10.0 } else { 5.0 },
            phi_start: 0.0,
            phi_length: std::f64::consts::TAU,
            theta_start: 0.0,
            theta_length: cap + 0.02,
        });
        gc.rotate_x(-std::f64::consts::PI / 2.0);
        sclera.ellip(
            0.0019,
            0.0025,
            0.003,
            0x96706a,
            [c[0] - sd * 0.0142, c[1] - 0.0004, c[2] - 0.0068],
            [0.0; 3],
            if hero { 10 } else { 6 },
        );
        cornea.add(
            gc,
            PaintColor::Function {
                f: Rc::new(move |x, y, z| {
                    let dx = x - c[0];
                    let dy = y - c[1];
                    let dz = z - c[2];
                    let l = m::hypot3(dx, dy, dz);
                    let l = if l != 0.0 { l } else { 1.0 };
                    let f = -dz / l;
                    let th = m::atan2(dy, dx);
                    let col = if f > 0.988 {
                        Color::from_hex(0x060505 as f64)
                    } else if f > 0.87 {
                        let fib = 0.86 + 0.14 * m::sin(th * 23.0 + 1.3 * m::sin(th * 7.0));
                        let inner = step(0.93, 0.975, f);
                        iris.multiply_scalar(fib * (0.85 + 0.35 * inner))
                    } else if f > 0.845 {
                        iris.multiply_scalar(0.45)
                    } else {
                        Color::from_hex(0xb2a597 as f64)
                    };
                    col.multiply_scalar(shade(x, y, z)).get_hex()
                }),
                surface: None,
            },
            c,
            [0.0; 3].into(),
            None,
            PaintMode::Vertex,
        );
    }
    b.add_kit(&sclera, Channels { rough: 0.5, ..Channels::default() }, &"head".into(), None);
    b.add_kit(&cornea, Channels { rough: 0.12, ..Channels::default() }, &"head".into(), None);
}
fn add_flight_clothing(b: &mut FigBuilder) {
    let cloth = material("flightOD");
    let col = cloth.col.at(0.0, 0.0, 0.0) as u32;
    let mut k = Kit::default();
    k.rbox(0.019, 0.36, 0.008, 0.002, col, [0.006, 1.21, -0.119], [0.0; 3], 1, 1);
    for sd in [-1.0, 1.0] {
        k.rbox(0.092, 0.102, 0.012, 0.005, col, [sd * 0.083, 1.315, -0.119], [0.0, sd * 0.08, 0.0], 1, 1);
        k.rbox(0.098, 0.026, 0.016, 0.003, col, [sd * 0.083, 1.355, -0.126], [0.0, sd * 0.08, 0.0], 1, 1);
    }
    b.add_kit(&k, channels(&cloth), &chains()["torso"], None);
}
fn channels(m: &Mat) -> Channels {
    Channels {
        erdl: m.erdl,
        mitch: m.mitch,
        skin: m.skin,
        fold: m.fold.at(0.0, 0.0, 0.0),
        rough: m.rough.at(0.0, 0.0, 0.0),
        metal: m.metal,
        paint: m.paint,
    }
}
#[derive(Clone, Debug)]
pub struct CrewPose {
    pub pose: Vec<(String, [f64; 3])>,
    pub pelvis: [f64; 3],
    pub grip: bool,
}
pub fn crew_pose(pose: &str, arms: Option<&str>, o: &Value) -> CrewPose {
    let name = arms.unwrap_or(if pose == "seated" { "knees" } else { "side" });
    let a = match name {
        "table" => [[0.3, 0.1, 1.0], [0.3, 0.1, 1.0]],
        "wheel" => [[0.5, 0.15, 1.15], [0.5, 0.15, 1.15]],
        "binocs" => [[1.25, 0.25, 2.1], [1.25, 0.25, 2.1]],
        "point" => [[0.1, 0.08, 0.2], [1.5, 0.05, 0.1]],
        "controls" => [[0.55, 0.15, 0.85], [0.45, 0.05, 1.0]],
        "knees" => [[0.45, 0.05, 0.75], [0.45, 0.05, 0.75]],
        "rifle" => [[0.75, 0.0, 1.1], [0.6, 0.0, 1.2]],
        _ => [[0.05, 0.08, 0.15], [0.05, 0.08, 0.15]],
    };
    let mut p = vec![];
    let mut pel = [0.0, 0.98, 0.0];
    if pose == "seated" {
        pel = [0.0, 0.14, 0.02];
        p.push(("spine".into(), [0.08, 0.0, 0.0]));
        for sd in ["L", "R"] {
            p.push((format!("thigh{sd}"), [1.5, 0.0, if sd == "L" { -0.06 } else { 0.06 }]));
            p.push((format!("shin{sd}"), [-1.45, 0.0, 0.0]));
            p.push((format!("foot{sd}"), [0.0; 3]));
        }
    } else if pose == "kneel" {
        pel = [0.0, 0.46, 0.1];
        p.extend([
            ("spine".into(), [-0.03, 0.0, 0.0]),
            ("thighR".into(), [1.86, 0.0, 0.12]),
            ("shinR".into(), [-1.86, 0.0, 0.0]),
            ("footR".into(), [0.0, 0.0, -0.12]),
            ("thighL".into(), [0.79, 0.0, -0.06]),
            ("shinL".into(), [-2.58, 0.0, 0.0]),
            ("footL".into(), [0.69, 0.0, 0.0]),
        ]);
    }
    for (i, sd) in [(0, "R"), (1, "L")] {
        let [pitch, roll, bend] = a[i];
        p.push((format!("upperArm{sd}"), [pitch, 0.0, if sd == "L" { -roll } else { roll }]));
        p.push((format!("forearm{sd}"), [bend, 0.0, 0.0]));
    }
    p.push(("head".into(), [if o["look"] == "down" { -0.35 } else { 0.0 }, n(o, "headYaw"), 0.0]));
    CrewPose { pose: p, pelvis: pel, grip: matches!(arms, Some("wheel" | "binocs" | "controls" | "rifle")) }
}
pub fn baked_person(geo: &BufferGeometry, pose: &[(String, [f64; 3])], pelvis: Option<[f64; 3]>) -> BufferGeometry {
    let mut w: BoneWorld = vec![];
    for row in data()["RIG"].as_array().unwrap() {
        let name = row[0].as_str().unwrap();
        let parent = row[1].as_str().unwrap();
        let rot = pose.iter().find(|(n, _)| n == name).map(|(_, r)| *r).unwrap_or([0.0; 3]);
        let pos = if let Some(p) = pelvis.filter(|_| name == "pelvis") {
            p
        } else {
            std::array::from_fn(|i| row[2][i].as_f64().unwrap())
        };
        let local = Matrix4::compose(
            Vector3::new(pos[0], pos[1], pos[2]),
            Quaternion::from_euler(Euler::xyz(rot[0], rot[1], rot[2])),
            Vector3::new(1.0, 1.0, 1.0),
        );
        let world =
            if parent == "root" { local } else { w.iter().find(|(n, _)| n == parent).unwrap().1.multiply(&local) };
        w.push((name.into(), world));
    }
    figgeo::bake_pose(geo, bind_pose(), &w)
}
pub fn face_for(seed: usize, tone: Option<u32>, older: bool) -> usize {
    if matches!(tone, Some(0x5e3f2c | 0x6b4630)) {
        return 3;
    }
    if tone == Some(0x8a5d40) {
        return [3, 0, 2][seed % 3];
    }
    let pool: &[usize] = if older { &[4, 0, 1, 2, 4] } else { &[0, 1, 2] };
    pool[(seed / 4) % pool.len()]
}
#[derive(Default)]
pub struct HumanFigures {
    /// Cumulative source geometry/material UUID draws; cache hits do not allocate.
    pub source_uuid_draws: u64,
    source_materials: std::collections::HashSet<String>,
    pub surfaces: HashMap<String, Surface>,
    pub geometries: HashMap<String, BufferGeometry>,
    /// Source cached geometry's absolute position morph, named `lids`; descriptors attach it to each Model mesh.
    pub morph_targets: HashMap<String, ngc_geo::BufferAttribute>,
}
impl HumanFigures {
    pub(crate) fn note_source_material(&mut self, key: &str) {
        if self.source_materials.insert(key.to_owned()) {
            self.source_uuid_draws += 4;
        }
    }
    pub fn new() -> Self {
        Self::default()
    }
    pub fn head_top(&mut self, face: usize) -> Surface {
        let key = format!("headtop|{face}");
        if let Some(s) = self.surfaces.get(&key) {
            return s.clone();
        }
        let out = crate::humanhead::head_top(face, false);
        self.surfaces.insert(key, out.clone());
        out
    }
    pub fn head_surface_for(&mut self, face: usize, lod: &str, skull: Option<f64>) -> Surface {
        let face = face % data()["FACES"].as_array().unwrap().len();
        let key =
            format!("head|{lod}|{face}|{}", skull.map(ngc_core::jsutil::js_num_str).unwrap_or_else(|| "null".into()));
        if let Some(s) = self.surfaces.get(&key) {
            return s.clone();
        }
        let budget = match lod {
            "hero" => Some(7000.0),
            "near" => Some(4200.0),
            "crew" => Some(2900.0),
            _ => None,
        };
        let h = at("head", [0.0; 3]);
        let out = if let Some(budget) = budget {
            let top = self.head_top(face);
            let src = if let Some(y) = skull { cut_surface(&top, |_, yy, _| yy > h[1] + y + 0.004) } else { top };
            simplify_surface(&src, m::round(budget * if skull.is_some() { 0.85 } else { 1.0 }) as usize, None)
        } else {
            let clip = skull.map(|y| Rc::new(move |_: f64, yy: f64, _: f64| yy - (h[1] + y)) as sdfmesh::Field);
            crate::humanhead::head_sdf(face, true, false)
                .mesh(n(&data()["LODS"][lod], "head"), &sdfmesh::MeshOptions { clip_fn: clip, ..Default::default() })
                .unwrap()
        };
        self.surfaces.insert(key, out.clone());
        out
    }
    pub fn head_surface_crew(&mut self, face: usize, skull: f64) -> Surface {
        self.head_surface_for(face, "crew", Some(skull))
    }
    pub fn hand_surface(
        &mut self,
        side: &str,
        shape: &str,
        h: f64,
        glove: Option<Mat>,
        profile: Option<&str>,
    ) -> Surface {
        let active = if shape == "open" { None } else { profile };
        if active.is_some() {
            crate::handkit::tp_grip_frame(active);
        }
        let col = glove.as_ref().map(|m| ngc_core::jsutil::js_num_str(m.col.at(0.0, 0.0, 0.0))).unwrap_or_default();
        let key = format!(
            "hand|{side}|{shape}|{}|{col}{}",
            ngc_core::jsutil::js_num_str(h),
            active.map(|p| format!("|{p}")).unwrap_or_default()
        );
        if let Some(s) = self.surfaces.get(&key) {
            return s.clone();
        }
        let mut sk = SdfKit::new();
        let hand = format!("hand{side}");
        let mut rec = SdfHandRecorder::new(&mut sk, Some(bind(&hand)), hand.as_str().into(), 0.006, glove);
        crate::handkit::tp_hand(&mut rec, side, 0xc69a78, 6, 2, shape == "open", active);
        rec.capsule([0.0, 0.012, 0.0], [0.0, -0.035, 0.002], 0.027, 0.03, SKIN0);
        let mut out = sk.mesh(h, &sdfmesh::MeshOptions::default()).unwrap();
        let target = if h <= 0.005 {
            Some(1800)
        } else if h <= 0.006 {
            Some(1000)
        } else if h <= 0.008 {
            Some(800)
        } else {
            None
        };
        if let Some(t) = target {
            out = simplify_surface(&out, t, None);
        }
        self.surfaces.insert(key, out.clone());
        out
    }
    /// Early qualified path: the source's heloPilot / crew detail, seated with hands on the controls.
    /// Other person roles/LOD paths are added by the subsequent figure batches.
    pub fn helo_pilot(&mut self, seed: usize) -> BufferGeometry {
        let tones = [0xc79a77, 0x8a5d40, 0x5e3f2c, 0xd2a888, 0xb5835e];
        let tone = tones[seed % tones.len()];
        let face = face_for(seed, Some(tone), true);
        let key = format!("person|heloPilot|crew|{face}|grip");
        let g0 = if let Some(g) = self.geometries.get(&key) {
            g.clone()
        } else {
            let mut b = FigBuilder::new();
            let body = body_sdf(&json!({"outfit":"heloFlight"})).mesh(0.034, &sdfmesh::MeshOptions::default()).unwrap();
            let body = simplify_surface(&body, 2800, None);
            b.add_surface(Some(&body));
            add_flight_clothing(&mut b);
            b.add_surface(survival_sdf().mesh(0.04, &sdfmesh::MeshOptions::default()).as_ref());
            b.add_surface(Some(&self.head_surface_crew(face, 0.15)));
            let (hg, hk) = sph4_sdf(false);
            let cy = at("head", [0.0; 3])[1] + 0.04;
            let hg = hg
                .mesh(
                    0.02,
                    &sdfmesh::MeshOptions { clip_fn: Some(Rc::new(move |_, y, _| cy - y)), ..Default::default() },
                )
                .unwrap();
            b.add_surface(Some(&hg));
            b.add_kit(&hk, Channels { rough: 0.6, ..Default::default() }, &"head".into(), Some(&bind("head")));
            for side in ["L", "R"] {
                b.add_surface(Some(&self.hand_surface(side, "grip", 0.007, Some(material("glove")), None)));
            }
            add_eyes(&mut b, face, false);
            let g = b.geometry();
            self.geometries.insert(key, g.clone());
            g
        };
        let cp = crew_pose("seated", Some("controls"), &json!({}));
        let mut g = baked_person(&g0, &cp.pose, Some(cp.pelvis));
        g.rotate_y(std::f64::consts::PI);
        let tc = Color::from_hex(tone as f64);
        let tint = Color::from_hex(0xffffff as f64);
        let base = Color::from_hex(SKIN0 as f64);
        let flags = g.attribute("aFig").unwrap().clone();
        let paint = g.attribute("aPaint").unwrap().clone();
        let col = g.attribute_mut("color").unwrap();
        for i in 0..col.count() {
            let sw = flags.get_z(i);
            let pw = paint.get_x(i);
            let (mut r, mut gg, mut bb) = (col.get_x(i), col.get_y(i), col.get_z(i));
            r *= 1.0 + sw * (tc.r / base.r - 1.0);
            gg *= 1.0 + sw * (tc.g / base.g - 1.0);
            bb *= 1.0 + sw * (tc.b / base.b - 1.0);
            r *= 1.0 + pw * (tint.r - 1.0);
            gg *= 1.0 + pw * (tint.g - 1.0);
            bb *= 1.0 + pw * (tint.b - 1.0);
            col.set_xyz(i, r, gg, bb);
        }
        g
    }
}
impl SdfHandRecorder<'_> {
    /// `SdfHandRecorder.add`: nail ellipsoid; the source disposes the supplied unit-sphere geometry.
    pub fn add_nail(&mut self, pos: [f64; 3], q: Quaternion, scale: [f64; 3]) {
        self.source_uuid_draws += 4; // handkit.nail allocates a SphereGeometry before SdfHandRecorder.add

        let mut mat = Matrix4::make_rotation_from_quaternion(q);
        if let Some(xf) = &self.xf {
            mat = Matrix4::extract_rotation(xf).multiply(&mat);
        }
        let e = mat.elements;
        let rot = [e[0], e[4], e[8], e[1], e[5], e[9], e[2], e[6], e[10]];
        self.sdf.ellip(self.p(pos), scale, Some(&rot), opt(0.0015, self.nail.clone(), self.skin.clone()));
    }
}
