//! Source personGeometry roles and the flight garments over their body.
use super::*;
fn jet_sdf() -> SdfKit {
    let mut s = SdfKit::new();
    let c = chains();
    let torso = |k| opt(k, material("harness"), c["torso"].clone());
    s.ellip([0.0, 1.22, 0.0], [0.18, 0.19, 0.126], None, torso(0.05));
    for sd in ["L", "R"] {
        let arm = format!("upperArm{sd}");
        s.capsule(at(&arm, [0.0, 0.06, 0.0]), at(&arm, [0.0, -0.25, 0.0]), 0.066, 0.066, sub(0.02));
    }
    s.capsule([0.0, 1.25, 0.0], [0.0, 1.7, 0.0], 0.088, 0.088, sub(0.03));
    s.rbox([0.0, 1.22, -0.16], [0.06, 0.16, 0.06], 0.03, None, sub(0.02));
    s.rbox([0.0, 1.2, -0.17], [0.13, 0.04, 0.06], 0.02, None, sub(0.02));
    for sd in [-1.0, 1.0] {
        s.ellip(
            [sd * 0.06, 1.17, -0.13],
            [0.026, 0.02, 0.012],
            None,
            opt(0.004, Mat { rough: 0.3.into(), metal: 0.6, ..Mat::new(0x8a8a86) }, c["torso"].clone()),
        );
    }
    s.ellip([0.0, 1.0, -0.006], [0.19, 0.08, 0.142], None, opt(0.02, material("gsuit"), c["torso"].clone()));
    for sd in [-1.0, 1.0] {
        s.ellip(
            [sd * 0.17, 1.02, -0.04],
            [0.045, 0.05, 0.065],
            None,
            opt(0.01, Mat { rough: 0.8.into(), ..Mat::new(0x9a8a38) }, c["torso"].clone()),
        );
        let side = if sd < 0.0 { "L" } else { "R" };
        let th = format!("thigh{side}");
        let sh = format!("shin{side}");
        let skin = c[&format!("leg{side}")].clone();
        s.capsule(
            at(&th, [0.0, -0.05, 0.0]),
            at(&th, [0.0, -0.4, 0.0]),
            0.1,
            0.072,
            creases(opt(0.02, material("gsuit"), skin.clone()), &th, -0.2, 0.15, 0.003, 70.0, sd),
        );
        s.capsule(
            at(&sh, [0.0, -0.04, 0.0]),
            at(&sh, [0.0, -0.3, 0.004]),
            0.068,
            0.058,
            opt(0.02, material("gsuit"), skin),
        );
        s.ellip(at(&sh, [0.0, 0.0, -0.03]), [0.04, 0.05, 0.02], Some(&rot_of(&sh, [0.0; 3])), sub(0.015));
    }
    s
}
fn harness(b: &mut FigBuilder, garment: &str, lod: &str, surface: Option<&Surface>) {
    if garment.is_empty() || (data()["LODS"][lod]["hq"] != true && garment != "float") {
        return;
    }
    let mut k = Kit::default();
    let web = 0x77745b;
    let metal = 0x8b8d86;
    if garment == "jet" {
        for sd in [-1.0, 1.0] {
            k.rbox(0.046, 0.28, 0.012, 0.003, web, [sd * 0.11, 1.255, -0.131], [-0.05, sd * 0.08, sd * -0.10], 1, 1);
            gear::strap(&mut k, [sd * 0.11, 1.39, -0.131], [sd * 0.145, 1.443, -0.025], 0.046, 0.008, web);
            gear::strap(&mut k, [sd * 0.145, 1.443, -0.025], [sd * 0.13, 1.39, 0.12], 0.046, 0.008, web);
            k.rbox(0.06, 0.035, 0.018, 0.004, metal, [sd * 0.103, 1.185, -0.143], [0.0; 3], 1, 1);
            k.rbox(0.034, 0.014, 0.02, 0.002, 0x35362f, [sd * 0.103, 1.185, -0.153], [0.0; 3], 1, 1);
        }
        k.rbox(0.29, 0.045, 0.014, 0.004, web, [0.0, 1.04, -0.137], [0.0; 3], 1, 1);
        k.rbox(0.058, 0.054, 0.02, 0.004, metal, [0.0, 1.04, -0.15], [0.0; 3], 1, 1);
    } else if garment == "float" {
        let surface = surface.unwrap();
        people::garment_patch(b, surface, [-0.011, 0.011, 1.07, 1.41], 0x30342a);
        for y in [1.11, 1.33] {
            for sd in [-1.0, 1.0] {
                people::garment_patch(
                    b,
                    surface,
                    [sd * 0.096 - 0.075, sd * 0.096 + 0.075, y - 0.013, y + 0.013],
                    0xb4b6a9,
                );
            }
        }
    }
    b.add_kit(&k, Channels { rough: 0.85, fold: 0.25, ..Default::default() }, &chains()["torso"], None);
}
fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().filter(|s| !s.is_empty()).unwrap_or("")
}
fn source_string(v: &Value, k: &str) -> String {
    if let Some(v) = v.get(k) {
        if let Some(s) = v.as_str() { s.into() } else { v.to_string() }
    } else {
        "undefined".into()
    }
}
impl HumanFigures {
    pub fn person_geometry(&mut self, role: &str, o: &Value) -> BufferGeometry {
        if role == "marine" && o["full"] == true {
            return self.marine_geometry(o);
        }
        let mut r = data()["ROLES"][role].clone();
        if r.is_null() {
            r = data()["ROLES"]["civil"].clone();
        }
        if let Some(fields) = o.as_object() {
            for (k, v) in fields {
                r[k] = v.clone();
            }
        }
        let lod = if field(o, "lod").is_empty() { "near" } else { field(o, "lod") };
        let l = &data()["LODS"][lod];
        let hq = l["hq"] == true;
        let face = o["face"].as_u64().unwrap_or(0) as usize % 5;
        let hands = if field(o, "hands").is_empty() { "open" } else { field(o, "hands") };
        let key = serde_json::to_string(&json!([
            "person",
            role,
            lod,
            face,
            hands,
            field(&r, "sleeves"),
            field(&r, "camo"),
            r["outfit"],
            field(&r, "head"),
            field(&r, "garment"),
            r["vest"] == true
        ]))
        .unwrap();
        if let Some(g) = self.geometries.get(&key) {
            return g.clone();
        }
        let outfit = field(&r, "outfit");
        let of = &data()["OUTFITS"][outfit];
        let vest = r["vest"] == true;
        let mut b = FigBuilder::new();
        let bodykey =
            format!("pbody|{lod}|{outfit}|{}|{}|{vest}", source_string(&r, "sleeves"), source_string(&r, "camo"));
        let body = self.surface_cached(
            bodykey,
            || body_sdf(&json!({"outfit":r["outfit"],"sleeves":r["sleeves"],"camo":r["camo"],"vest":r["vest"]})),
            n(l, "body"),
            Default::default(),
            match lod {
                "hero" => Some(11000),
                "near" => Some(3500),
                "crew" => Some(2800),
                _ => None,
            },
        );
        b.add_surface(Some(&body));
        if vest {
            let surface = self.surface_cached(
                format!("vest|{lod}"),
                vest_sdf,
                n(l, "vest"),
                Default::default(),
                match lod {
                    "hero" => Some(3000),
                    "near" | "crew" => Some(1000),
                    _ => None,
                },
            );
            b.add_surface(Some(&surface));
        }
        gear::clothing(&mut b, outfit, vest, lod);
        let garment = field(&r, "garment");
        let garm = if garment.is_empty() {
            None
        } else {
            Some(self.surface_cached(
                format!("garm|{garment}|{lod}"),
                || match garment {
                    "float" => people::float_sdf(),
                    "survival" => survival_sdf(),
                    "jet" => jet_sdf(),
                    _ => panic!("unknown garment {garment}"),
                },
                n(l, "vest"),
                Default::default(),
                None,
            ))
        };
        b.add_surface(garm.as_ref());
        harness(&mut b, garment, lod, garm.as_ref());
        let head = field(&r, "head");
        let hg = if head.is_empty() { None } else { Some(headgear::build(head)) };
        b.add_surface(Some(&self.head_surface_for(face, lod, hg.as_ref().map(|hg| hg.skull))));
        if let Some(hg) = hg {
            let cy = at("head", [0.0; 3])[1] + hg.clip;
            let cell = if hq { m::min(n(l, "helmet"), hg.cell.unwrap_or(n(l, "helmet"))) } else { n(l, "helmet") };
            let surface = self.surface_cached(
                format!("hg|{head}|{lod}"),
                || hg.sdf,
                cell,
                sdfmesh::MeshOptions {
                    clip_fn: Some(Rc::new(move |_, y, _| cy - y)),
                    paint: hg.paint,
                    ..Default::default()
                },
                None,
            );
            b.add_surface(Some(&surface));
            if let Some(k) = hg.kit {
                b.add_kit(&k, Channels { rough: 0.6, ..Default::default() }, &"head".into(), Some(&bind("head")));
            }
            if head == "m1" {
                b.add_kit(
                    &gear::helmet_kit(hq),
                    Channels { rough: 0.7, ..Default::default() },
                    &"head".into(),
                    Some(&bind("head")),
                );
            }
        } else {
            let surface = self.surface_cached(
                format!("hair|{lod}|{face}"),
                || headgear::hair_sdf(face),
                if hq { m::min(n(l, "helmet"), 0.01) } else { n(l, "helmet") },
                Default::default(),
                None,
            );
            b.add_surface(Some(&surface));
        }
        let glove = if !of["gloves"].is_null() && r["sleeves"] != "rolled" { Some(of_mat(of, "gloves")) } else { None };
        for sd in ["L", "R"] {
            b.add_surface(Some(&self.hand_surface(sd, hands, n(l, "hand"), glove.clone(), None)));
        }
        if hq {
            add_eyes(&mut b, face, lod == "hero");
        }
        if r["gear"] == true {
            for p in gear::gear_kits(&json!({"vest":true,"frags":0}), hq) {
                b.add_kit(
                    &p.kit,
                    p.channels,
                    &p.skin,
                    Some(&Matrix4::make_translation(p.offset[0], p.offset[1], p.offset[2])),
                );
            }
        }
        self.source_uuid_draws += b.source_geometry_draws();
        let g = b.geometry();
        self.geometries.insert(key, g.clone());
        g
    }
}
