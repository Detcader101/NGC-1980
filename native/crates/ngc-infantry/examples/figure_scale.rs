//! Measure actual native vertices/skin matrices against the separately executed source measurement.
use ngc_core::three::{Euler, Matrix4, ObjId, Quaternion, Vector3};
use ngc_geo::{BufferGeometry, Model};
use ngc_infantry::{
    crewfig::CrewFigures,
    figures::FigureLibrary,
    humanfig::{self, HumanFigures},
    rifleman::Rifleman,
    soldiermodel::{self as s, Skeleton},
    vehiclefig,
    viewmodel::{ViewLibrary, Viewmodel},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
fn xyz(v: Vector3) -> [f64; 3] {
    [v.x, v.y, v.z]
}
struct Bounds {
    min: [f64; 3],
    max: [f64; 3],
    band_min: f64,
    band_max: f64,
    n: usize,
}
impl Bounds {
    fn new() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
            band_min: f64::INFINITY,
            band_max: f64::NEG_INFINITY,
            n: 0,
        }
    }
    fn add(&mut self, p: Vector3, band: Option<f64>) {
        let a = xyz(p);
        for i in 0..3 {
            self.min[i] = self.min[i].min(a[i]);
            self.max[i] = self.max[i].max(a[i]);
        }
        if band.is_some_and(|y| (p.y - y).abs() < 0.045) {
            self.band_min = self.band_min.min(p.x);
            self.band_max = self.band_max.max(p.x);
        }
        self.n += 1;
    }
    fn json(&self) -> Value {
        let mut v = json!({"min":self.min,"max":self.max,"size":std::array::from_fn::<_,3,_>(|i|self.max[i]-self.min[i]),"vertices":self.n});
        if self.band_min.is_finite() {
            v["shoulderBandWidth"] = json!(self.band_max - self.band_min);
        }
        v
    }
}
fn visible(m: &Model, mut id: ObjId) -> bool {
    loop {
        if !m.graph[id].visible {
            return false;
        }
        let Some(parent) = m.graph[id].parent() else {
            return true;
        };
        id = parent;
    }
}
fn ids(m: &Model, root: ObjId) -> Vec<ObjId> {
    m.graph.subtree(root).into_iter().filter(|id| m.scene.meshes.contains_key(id) && visible(m, *id)).collect()
}
fn bounds(m: &Model, objects: &[ObjId], band: Option<f64>, extra: Option<Matrix4>) -> Value {
    let mut out = Bounds::new();
    for id in objects {
        let g = &m.scene.meshes[id].geometry;
        let p = g.attribute("position").unwrap();
        let skin = m.skins.iter().find(|s| s.mesh == *id);
        let palette = skin.map(|s| {
            s.bones
                .iter()
                .zip(&s.inverse_bind_matrices)
                .map(|(bone, inv)| m.graph[*bone].matrix_world.multiply(inv))
                .collect::<Vec<_>>()
        });
        let morph = m.morph_targets.iter().find(|(obj, _)| obj == id).map(|(_, v)| v);
        for i in 0..p.count() {
            let base = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
            let mut v = base;
            if let Some(morph) = morph {
                if let Some((_, positions)) = morph.attributes.iter().find(|(name, _)| name == "position") {
                    let mut delta = Vector3::ZERO;
                    for (a, weight) in positions.iter().zip(&morph.influences) {
                        if *weight != 0.0 {
                            let point = Vector3::new(a.get_x(i), a.get_y(i), a.get_z(i));
                            delta =
                                delta.add_scaled_vector(if morph.relative { point } else { point.sub(base) }, *weight);
                        }
                    }
                    v = v.add(delta);
                }
            }
            if let Some(skin) = skin {
                let si = g.attribute("skinIndex").unwrap();
                let sw = g.attribute("skinWeight").unwrap();
                let base = v.apply_matrix4(&skin.bind_matrix);
                v = Vector3::ZERO;
                for k in 0..4 {
                    let w = sw.get_component(i, k);
                    if w != 0.0 {
                        v = v.add_scaled_vector(
                            base.apply_matrix4(&palette.as_ref().unwrap()[si.get_component(i, k) as usize]),
                            w,
                        );
                    }
                }
                v = v.apply_matrix4(&skin.bind_matrix_inverse);
            }
            v = v.apply_matrix4(&m.graph[*id].matrix_world);
            if let Some(mat) = extra {
                v = v.apply_matrix4(&mat);
            }
            out.add(v, band);
        }
    }
    out.json()
}
fn geometry(g: &BufferGeometry) -> Value {
    let p = g.attribute("position").unwrap();
    let mut b = Bounds::new();
    for i in 0..p.count() {
        b.add(Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i)), None);
    }
    b.json()
}
fn metrics(sk: &mut Skeleton) -> (Vector3, f64, f64) {
    sk.update_matrices();
    let eye = sk.model.graph.local_to_world(sk.bone("head"), Vector3::new(0.0, 0.09, -0.095));
    let l = sk.model.graph.get_world_position(sk.bone("upperArmL"));
    let r = sk.model.graph.get_world_position(sk.bone("upperArmR"));
    (eye, l.distance_to(r), (l.y + r.y) / 2.0)
}
fn main() {
    let source_path = std::env::args().nth(1).expect("source measurement JSON path");
    let out_path = std::env::args().nth(2).expect("native measurement JSON output path");
    let source: Value = serde_json::from_slice(&std::fs::read(source_path).unwrap()).unwrap();
    let mut rows = Vec::new();
    let mut figures = HumanFigures::new();
    for detail in ["high", "low"] {
        for seed in [1, 2, 4] {
            let mut sk = s::build_marine(&json!({"seed":seed,"detail":detail,"weapon":"M16A1"}), &mut figures);
            for stance in ["stand", "crouch", "prone"] {
                let p = s::make_pose(&json!({"stance":stance}));
                for _ in 0..120 {
                    s::pose_skeleton(&mut sk, &p, 1.0 / 60.0, Some(&mut |_, _| 0.0), &mut figures);
                }
                let (eye, span, band) = metrics(&mut sk);
                for (lod, id) in &sk.person.as_ref().unwrap().meshes {
                    rows.push(json!({"kind":"soldier","detail":detail,"seed":seed,"lod":lod,"stance":stance,"eye":xyz(eye),"shoulderJointSpan":span,"shoulderBandY":band,"bounds":bounds(&sk.model,&[*id],Some(band),None)}));
                }
                if stance == "stand" {
                    let w = sk.weapon_model.as_ref().unwrap();
                    let mut local = bounds(
                        &sk.model,
                        &ids(&sk.model, w.group),
                        None,
                        Some(sk.model.graph[w.group].matrix_world.invert()),
                    );
                    local.as_object_mut().unwrap().remove("vertices");
                    rows.push(json!({"kind":"M16A1","detail":detail,"seed":seed,"localBounds":local,"buttToMuzzle":w.anchor("butt").distance_to(w.anchor("muzzle"))}));
                }
            }
        }
    }
    let mut library = FigureLibrary::default();
    for scale in [1.0, 0.97] {
        let mut f = library.build_marine(0, scale, &mut figures);
        for stance in ["stand", "kneel", "prone", "seated"] {
            f.pose(stance, 0.0, &mut figures);
            f.model.update_matrix_world();
            let eye = if stance == "seated" {
                let root = f.seated.unwrap();
                let head =
                    f.model.graph.subtree(root).into_iter().find(|id| f.model.graph[*id].name == "head").unwrap();
                f.model.graph.local_to_world(head, Vector3::new(0.0, 0.09, -0.095))
            } else {
                Vector3::new(0.0, 1.66, -0.095).apply_matrix4(&f.model.graph[f.body].matrix_world)
            };
            rows.push(json!({"kind":"lite-marine","scale":scale,"stance":stance,"eyeReference":xyz(eye),"shoulderJointSpan":0.38*scale,"bounds":bounds(&f.model,&ids(&f.model,f.model.root),None,None)}));
        }
    }
    let arms = &library.marine.as_ref().unwrap().arms;
    let p = arms.attribute("position").unwrap();
    let rm = arms.attribute("aRM").unwrap();
    let mut rifle = Bounds::new();
    for i in 0..p.count() {
        if rm.get_x(i) == 0.5 && rm.get_y(i) == 0.5 {
            rifle.add(Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i)), None);
        }
    }
    rows.push(json!({"kind":"crowd-M16A1","bounds":rifle.json(),"selection":"source rifle aRM=0.5,0.5"}));
    let mut crew = CrewFigures::default();
    for kind in ["deck", "sailor", "officer", "pilot", "jetPilot", "heloPilot", "tanker", "marine", "civil"] {
        for stance in ["stand", "kneel", "seated"] {
            let arms = if kind == "marine" && stance == "seated" {
                "rifle"
            } else if ["pilot", "jetPilot", "heloPilot"].contains(&kind) {
                "controls"
            } else if kind == "tanker" {
                "wheel"
            } else {
                "side"
            };
            let cp = humanfig::crew_pose(stance, Some(arms), &json!({}));
            let mut sk = s::create_skeleton();
            for (name, rot) in cp.pose {
                let bone = sk.bone(&name);
                sk.model.graph[bone].set_quaternion(Quaternion::from_euler(Euler::xyz(rot[0], rot[1], rot[2])));
            }
            let pelvis = sk.bone("pelvis");
            sk.model.graph[pelvis].position = Vector3::new(cp.pelvis[0], cp.pelvis[1], cp.pelvis[2]);
            let (mut eye, span, _) = metrics(&mut sk);
            if kind == "marine" && stance == "seated" {
                let mut sk = s::build_marine(
                    &json!({"seed":1,"detail":"low","variation":false,"pack":false,"weapon":"M16A1"}),
                    &mut figures,
                );
                s::pose_skeleton(&mut sk, &s::make_pose(&json!({"seat":true})), 0.0, None, &mut figures);
                let (e, _, _) = metrics(&mut sk);
                eye = Vector3::new(-e.x, e.y - 0.45, -e.z);
            }
            let g = crew.geometry(kind, stance, &json!({"seed":1,"detail":"crew","arms":arms}), &mut figures);
            rows.push(json!({"kind":kind,"stance":stance,"eyeReference":xyz(eye),"shoulderJointSpan":span,"bounds":geometry(&g)}));
        }
    }
    let (r, _) = Rifleman::simple(&json!({"loadout":"range","seed":1980,"swayScale":0}), &mut ItemAllocator::default());
    let mut library = ViewLibrary::default();
    let mut random = || 0.5;
    let mut vm = Viewmodel::new(&mut library, &mut figures, &mut random);
    vm.update(0.0, &r, &[], &mut library, &mut figures, &mut random);
    vm.model.update_matrix_world();
    for (i, side) in ["L", "R"].into_iter().enumerate() {
        let a = &vm.arms[i];
        rows.push(json!({"kind":"first-person-arm","side":side,"shoulderCamera":xyz(a.shoulder),"up":bounds(&vm.model,&ids(&vm.model,a.upper),None,None),"forearm":bounds(&vm.model,&ids(&vm.model,a.forearm),None,None),"hand":bounds(&vm.model,&ids(&vm.model,a.hand),None,None)}));
    }
    let mut driver = vehiclefig::civil_driver(&mut || 0.5);
    driver.update_matrix_world();
    rows.push(json!({"kind":"civilian-driver-upper-body","bounds":bounds(&driver,&ids(&driver,driver.root),None,None),"eyeReference":null}));
    std::fs::write(out_path, serde_json::to_vec_pretty(&json!({"units":"metres","rows":rows})).unwrap()).unwrap();
    let mut a = ngc_golden::Acc::new("actual native figure/weapon/pose dimensions", ngc_golden::Tol::DEFAULT);
    a.json(&json!(rows), &source["rows"], "measured figure/weapon rows");
    assert!(a.report());
}
