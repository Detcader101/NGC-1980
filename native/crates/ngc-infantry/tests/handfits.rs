use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::viewmodel::HandSurfaces;
use serde_json::{Value, json};
#[test]
fn source_welded_sdf_hand_primitive_weights_and_pose_targets() {
    let mut cache = HandSurfaces::new();
    let mut typed = Acc::new("FP SDF posed hand typed buffers", Tol::EXACT);
    let mut exact = Acc::new("FP SDF hand wrist/topology", Tol::EXACT);
    let mut count = 0;
    for c in Golden::load("infantry/handfits.reference.json").cases() {
        if c["input"]["fn"] != "sdfHandGeo" {
            continue;
        }
        let s = cache.sdf_hand_geo(&c["input"]["args"][0]);
        let g = &s.geometry;
        let attrs = g
            .attributes()
            .map(|(name, a)| {
                (name.to_owned(), json!((0..a.count() * a.item_size).map(|i| a.array.get(i)).collect::<Vec<_>>()))
            })
            .collect::<serde_json::Map<String, Value>>();
        typed.json(&Value::Object(attrs), &c["output"]["attributes"], c["name"].as_str().unwrap());
        let got = json!({"w":{"wrist":{"x":s.wrist.x,"y":s.wrist.y,"z":s.wrist.z}},"tris":s.tris,"index":(0..g.index.as_ref().unwrap().count()).map(|i|g.index.as_ref().unwrap().get_x(i)).collect::<Vec<_>>()});
        let mut want = c["output"].clone();
        want.as_object_mut().unwrap().remove("attributes");
        exact.json(&got, &want, c["name"].as_str().unwrap());
        count += 1;
    }
    assert_eq!(count, 12);
    assert!(typed.report() & exact.report());
}
fn vec(a: &Value) -> ngc_core::three::Vector3 {
    ngc_core::three::Vector3::new(a[0].as_f64().unwrap(), a[1].as_f64().unwrap(), a[2].as_f64().unwrap())
}
fn restore_transform(model: &mut ngc_geo::Model, id: ngc_core::three::ObjId, t: &Value) {
    use ngc_core::three::{Euler, Order, Quaternion};
    let a = &t["rotation"];
    let q = &t["quaternion"];
    model.graph[id].position = vec(&t["position"]);
    model.graph[id].scale = vec(&t["scale"]);
    model.graph[id].visible = t["visible"] != false;
    model.graph[id].restore_rotation_pair(
        Euler::new(
            a[0].as_f64().unwrap(),
            a[1].as_f64().unwrap(),
            a[2].as_f64().unwrap(),
            Order::parse(a[3].as_str().unwrap()).unwrap(),
        ),
        Quaternion::new(q[0].as_f64().unwrap(), q[1].as_f64().unwrap(), q[2].as_f64().unwrap(), q[3].as_f64().unwrap()),
    );
}
fn transform(model: &ngc_geo::Model, id: ngc_core::three::ObjId) -> Value {
    let o = &model.graph[id];
    let e = o.rotation();
    let q = o.quaternion();
    json!({"position":[o.position.x,o.position.y,o.position.z],"quaternion":[q.x,q.y,q.z,q.w],"rotation":[e.x,e.y,e.z,e.order.as_str()],"scale":[o.scale.x,o.scale.y,o.scale.z],"visible":o.visible})
}
#[test]
fn source_fp_arms_from_recorded_independent_state() {
    let mut before = Acc::new("FP IK raw transform restoration", Tol::EXACT);
    let mut data = Acc::new("source FP arm fixed-length reach/cuff solve", Tol::DEFAULT);
    let mut count = 0;
    for c in Golden::load("infantry/handfits.reference.json").cases() {
        if c["input"]["fn"] != "solveArm" {
            continue;
        }
        let p = &c["input"];
        let mut model = ngc_geo::Model::new();
        let root = model.root;
        let upper = model.add_group(root, "");
        let forearm = model.add_group(root, "");
        let hand = model.add_group(root, "");
        for (name, id) in [("upper", upper), ("forearm", forearm), ("hand", hand)] {
            restore_transform(&mut model, id, &p["state"][name]);
            before.json(&transform(&model, id), &p["state"][name], c["name"].as_str().unwrap());
        }
        let arm = ngc_infantry::viewmodel::Arm {
            upper,
            forearm,
            hand,
            shoulder: vec(&p["state"]["shoulder"]),
            pole: vec(&p["state"]["pole"]),
            side: p["side"].as_str().unwrap().into(),
        };
        ngc_infantry::viewmodel::solve_arm(&mut model, &arm, vec(&p["target"]), p["constrainHand"].as_bool().unwrap());
        data.json(
            &json!({"upper":transform(&model,upper),"forearm":transform(&model,forearm),"hand":transform(&model,hand)}),
            &c["output"],
            c["name"].as_str().unwrap(),
        );
        count += 1;
    }
    assert_eq!(count, 8);
    assert!(before.report() & data.report());
}
#[test]
fn source_fresh_fitted_view_all_five_weapon_modes() {
    use ngc_infantry::{rifleman::Rifleman, viewmodel::InitialView, weapons::ItemAllocator};
    let mut surfaces = HandSurfaces::new();
    let mut data = Acc::new("fresh fitted view/real weapon frame and arm IK", Tol::DEFAULT);
    let mut count = 0;
    for c in Golden::load("infantry/handfits.reference.json").cases() {
        if c["input"]["fn"] != "createViewmodel.update" {
            continue;
        }
        let p = &c["input"];
        let mut alloc = ItemAllocator::default();
        let (mut r, _) = Rifleman::simple(&json!({"loadout":p["loadout"],"seed":p["seed"]}), &mut alloc);
        r.state["slot"] = p["slot"].clone();
        r.state["glMode"] = p["gl"].clone();
        r.soldier.state["ads"] = p["ads"].clone();
        let vm = InitialView::new(&r, &mut surfaces);
        let arms=(0..2).map(|i|{
            let a=&vm.arms[i];let w=vm.hands[i].pose.wrist;
            (a.side.clone(),json!({"upper":transform(&vm.model,a.upper),"forearm":transform(&vm.model,a.forearm),"hand":transform(&vm.model,a.hand),"wrist":[w.x,w.y,w.z]}))
        }).collect::<serde_json::Map<String,Value>>();
        data.json(&json!({"arms":arms}), &c["output"], c["name"].as_str().unwrap());
        count += 1;
    }
    assert_eq!(count, 5);
    assert!(data.report());
}
