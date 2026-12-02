use ngc_core::three::{Color, Matrix4};
use ngc_geo::Model;
use ngc_golden::{Acc, Golden, Tol, f64s};
use ngc_infantry::{
    deckcrew::{CrewHost, DeckCrew},
    humanfig::HumanFigures,
};
use serde_json::{Value, json};
struct Host {
    input: Value,
    queries: Vec<Value>,
}
impl CrewHost for Host {
    fn has_avoid(&self) -> bool {
        self.input["avoid"].is_string()
    }
    fn soft(&self) -> Option<f64> {
        self.input["soft"].as_f64()
    }
    fn avoid(&mut self, x: f64, z: f64) -> Option<[f64; 2]> {
        self.queries.push(json!(["avoid", x, z]));
        match self.input["avoid"].as_str().unwrap() {
            "none" => None,
            "zero" => Some([0.0, 0.0]),
            _ => Some([x + 2.0, z - 3.0]),
        }
    }
    fn seat(&mut self, i: usize) -> [f64; 4] {
        self.queries.push(json!(["seat", i]));
        self.input["seat"]
            .as_array()
            .map(|_| f64s(&self.input["seat"]).try_into().unwrap())
            .unwrap_or([2.0, 14.6, -3.0, 0.4])
    }
}
fn create(init: &Value, figs: &mut HumanFigures) -> (Model, DeckCrew, Host) {
    let mut model = Model::new();
    let mut host = Host { input: json!({}), queries: vec![] };
    let root = model.root;
    let crew = DeckCrew::attach(
        &mut model,
        root,
        init["members"].as_array().unwrap().clone(),
        init["seed"].as_u64().unwrap() as u32,
        figs,
        &mut host,
    );
    (model, crew, host)
}
fn snapshot(model: &Model, crew: &DeckCrew, host: &Host) -> Value {
    let levels=[crew.people,crew.people_far].iter().map(|id|{let geo=&model.scene.meshes[id].geometry;let attr=|key|geo.attribute(key).unwrap().array.to_f64();let matrix=model.instances.iter().find(|(obj,_)|obj==id).unwrap().1.iter().flat_map(|m|m.elements).collect::<Vec<_>>();let color=model.instance_colors.iter().find(|(obj,_)|obj==id).unwrap().1.iter().flat_map(|c|[c.r,c.g,c.b]).collect::<Vec<_>>();json!({"count":model.instance_counts.iter().find(|(obj,_)|obj==id).unwrap().1,"matrix":matrix,"color":color,"aArm":attr("aArm"),"aLeg":attr("aLeg"),"aSkin":attr("aSkin")})}).collect::<Vec<_>>();
    json!({"members":crew.members,"camera":crew.camera,"queries":host.queries,"levels":levels})
}
fn restore(s: &Value, init: &Value, figs: &mut HumanFigures) -> (Model, DeckCrew, Host) {
    let (mut model, mut crew, mut host) = create(init, figs);
    crew.members = s["members"].as_array().unwrap().clone();
    crew.camera = f64s(&s["camera"]).try_into().unwrap();
    host.queries = s["queries"].as_array().unwrap().clone();
    for (i, id) in [crew.people, crew.people_far].iter().enumerate() {
        let v = &s["levels"][i];
        model.instance_counts.iter_mut().find(|(obj, _)| obj == id).unwrap().1 = v["count"].as_u64().unwrap() as usize;
        model.instances.iter_mut().find(|(obj, _)| obj == id).unwrap().1 =
            f64s(&v["matrix"]).as_chunks::<16>().0.iter().map(|v| Matrix4 { elements: *v }).collect();
        model.instance_colors.iter_mut().find(|(obj, _)| obj == id).unwrap().1 =
            f64s(&v["color"]).as_chunks::<3>().0.iter().map(|c| Color::rgb(c[0], c[1], c[2])).collect();
        for key in ["aArm", "aLeg", "aSkin"] {
            let attr = model.scene.meshes.get_mut(id).unwrap().geometry.attribute_mut(key).unwrap();
            for (j, v) in f64s(&v[key]).into_iter().enumerate() {
                attr.array.set(j, v);
            }
        }
    }
    (model, crew, host)
}
fn step(model: &mut Model, crew: &mut DeckCrew, host: &mut Host, input: &Value) {
    host.queries.clear();
    host.input = input.clone();
    if input["camera"].is_array() {
        crew.capture_camera(model, f64s(&input["camera"]).try_into().unwrap());
    }
    if let Some(patches) = input["patch"].as_array() {
        for patch in patches {
            let i = patch[0].as_u64().unwrap() as usize;
            for (k, v) in patch[1].as_object().unwrap() {
                crew.members[i][k] = v.clone();
            }
        }
    }
    crew.update(model, input["dt"].as_f64().unwrap(), input["t"].as_f64().unwrap_or(0.0), host);
}
#[test]
fn source_constructors_and_independent_instanced_updates() {
    let mut figures = HumanFigures::new();
    let mut raw = Acc::new("deck crew unrounded pose callbacks", Tol::DEFAULT);
    let mut state = Acc::new("deck crew state and query order", Tol::DEFAULT);
    let mut attrs = Acc::new("deck crew float32 buffers", Tol::F32);
    let mut restores = Acc::new("deck crew independent restore", Tol::EXACT);
    let mut check = |got: &Value, want: &Value, where_: &str| {
        state.json(&got["members"], &want["members"], where_);
        state.json(&got["camera"], &want["camera"], where_);
        state.json(&got["queries"], &want["queries"], where_);
        attrs.json(&got["levels"], &want["levels"], where_);
    };
    for c in Golden::load("infantry/deckcrew.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        if c["input"]["fn"] == "raw" {
            let a = &c["input"]["args"];
            let mut members = a[0].as_array().unwrap().clone();
            let mut host = Host { input: a[1].clone(), queries: vec![] };
            if let Some(patches) = a[1]["patch"].as_array() {
                for patch in patches {
                    for (k, v) in patch[1].as_object().unwrap() {
                        members[patch[0].as_u64().unwrap() as usize][k] = v.clone();
                    }
                }
            }
            let poses = ngc_infantry::deckcrew::step_members(&mut members, a[1]["dt"].as_f64().unwrap(), &mut host);
            let poses = poses
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    json!([
                        i, p.x, p.y, p.z, p.yaw, p.lean, p.drop, p.arm[0], p.arm[1], p.arm[2], p.arm[3], p.leg[0],
                        p.leg[1]
                    ])
                })
                .collect::<Vec<_>>();
            raw.json(&json!({"members":members,"queries":host.queries,"poses":poses}), &c["output"], name);
        } else if c["input"]["fn"] == "create" {
            let (m, crew, h) = create(&c["input"]["args"][0], &mut figures);
            check(&snapshot(&m, &crew, &h), &c["output"], name);
            assert_eq!(m.graph[crew.group].children(), [crew.people, crew.people_far]);
            assert_eq!(m.materials.len(), 1);
            assert_eq!(m.materials[0].patches, ["lp-deckcrew-v1"]);
        } else {
            for recorded in c["steps"].as_array().unwrap() {
                let (mut m, mut crew, mut h) = restore(&recorded["state"], &c["input"], &mut figures);
                restores.json(&snapshot(&m, &crew, &h), &recorded["state"], name);
                step(&mut m, &mut crew, &mut h, &recorded["input"]);
                check(&snapshot(&m, &crew, &h), &recorded["next"], name);
            }
        }
    }
    assert!(state.report() & attrs.report() & restores.report() & raw.report());
}
