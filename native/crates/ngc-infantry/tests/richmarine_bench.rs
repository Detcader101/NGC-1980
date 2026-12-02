//! tools/buddyaidbench.mjs rich-Marine assertions, unchanged thresholds and durations.
use ngc_infantry::{inventory::Inventory, marine::Marine, medical, richmarine::RichMarine, weapons::ItemAllocator};
use serde_json::{Value, json};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn new(id: u32, role: &str, seed: u32) -> (RichMarine, Inventory, ItemAllocator) {
    let body = Marine::new(&json!({"role":role}), Some(&|_, _| 0.0));
    let u = json!({"id":id,"role":role,"seed":seed,"body":body.state});
    let mut inv = Inventory::default();
    let mut alloc = ItemAllocator::default();
    let mut r = RichMarine::new(&u, &mut inv, None, &mut alloc);
    r.place(0.0, 0.0, 0.0, &u["body"], &|_, _| 0.0);
    (r, inv, alloc)
}
fn femoral(r: &mut RichMarine) {
    r.medical.state["bleeds"].as_array_mut().unwrap().push(json!({"id":900,"region":"legL","zone":"thigh","type":"arterial","rate":500,"ctl":"tq","name":"FEMORAL A.","clot":0,"ctrl":1,"t":0,"dressed":false,"packed":false,"stopped":false}));
    r.medical.state["regions"]["legL"]["hp"] =
        ngc_core::jsmath::max(1.0, n(&r.medical.state["regions"]["legL"], "hp") - 40.0).into();
}
#[test]
fn buddyaidbench_rich_marine_inertia_fire_reload_sports() {
    let (mut r, mut inv, mut alloc) = new(7, "ar", 3);
    let mut v = vec![];
    for _ in 0..300 {
        r.step(
            1.0 / 30.0,
            &json!({"move":[0,-60],"pace":"run","stance":"stand"}),
            &|_, _| 0.0,
            [0.0, -2.74],
            &Value::Null,
            &mut inv,
            &mut alloc,
        );
        v.push(n(&r.rifleman.soldier.state, "speed"));
    }
    assert!(v[3] < 1.0 && (v[299] - 2.74).abs() < 0.3);
    let mut shots = 0;
    for _ in 0..1800 {
        shots += r
            .step(
                1.0 / 30.0,
                &json!({"move":null,"pace":"walk","stance":"prone"}),
                &|_, _| 0.0,
                [0.0, 0.0],
                &json!({"fire":"auto","aim":[30,0.6,-90],"supp":0,"burstS":0.35,"pause":1.2,"gap":1}),
                &mut inv,
                &mut alloc,
            )
            .as_array()
            .unwrap()
            .len();
    }
    assert!(r.rifleman.soldier.state["stance"] == "prone" && shots > 40);
    assert!(n(&r.state["stats"], "reloads") >= 2.0 && r.rounds_left(&mut inv) < 126.0);
    r.rifleman.slots[0].state["malf"] = "stovepipe".into();
    r.rifleman.slots[0].state["malfKnown"] = false.into();
    let mut cleared = false;
    for _ in 0..150 {
        if cleared {
            break;
        }
        r.step(
            1.0 / 30.0,
            &json!({"move":null,"stance":"prone"}),
            &|_, _| 0.0,
            [0.0, 0.0],
            &json!({"fire":"auto","aim":[30,0.6,-90]}),
            &mut inv,
            &mut alloc,
        );
        cleared = r.rifleman.slots[0].state["malf"].is_null() && !r.rifleman.slots[0].busy();
    }
    assert!(cleared && n(&r.state["stats"], "ia") >= 1.0);
}
#[test]
fn buddyaidbench_rich_medical_self_aid_and_carry() {
    let (mut r, mut inv, _) = new(8, "tl", 4);
    r.state["noSelfAid"] = true.into();
    r.hit(&json!({"kind":"bullet","part":"armL","dmg":30,"pen":40,"bleed":1}), &mut inv);
    r.med_step(0.2, &mut inv);
    let first = r.state();
    femoral(&mut r);
    let (mut down, mut dead) = (None, None);
    let mut t = 0.0;
    while t < 900.0 && dead.is_none() {
        r.med_step(0.5, &mut inv);
        if down.is_none() && r.state() == "down" {
            down = Some(t);
        }
        if r.state() == "dead" {
            dead = Some(t);
        }
        t += 0.5;
    }
    assert!(first == "ok" && down.is_some() && dead.is_some() && down.unwrap() < dead.unwrap());
    let (mut r, mut inv, _) = new(10, "tl", 6);
    femoral(&mut r);
    let mut t = 0.0;
    while t < 600.0 {
        r.med_step(0.5, &mut inv);
        r.state();
        t += 0.5;
    }
    assert!(
        n(&r.state["stats"], "selfAid") >= 1.0
            && !r.medical.state["regions"]["legL"]["tq"].as_array().unwrap().is_empty()
            && r.medical.state["dead"] != true
    );
    let (mut r, mut inv, mut alloc) = new(9, "tl", 5);
    let carry = medical::carry_speed(&json!({"weaponUse":"both","speedMul":1,"sprint":true}), 95.0, 25.0);
    for _ in 0..300 {
        r.step(
            1.0 / 30.0,
            &json!({"move":[0,-60],"pace":"walk","paceV":carry,"stance":"stand"}),
            &|_, _| 0.0,
            [0.0, -carry],
            &Value::Null,
            &mut inv,
            &mut alloc,
        );
    }
    let vc = n(&r.rifleman.soldier.state, "speed");
    for _ in 0..300 {
        r.step(
            1.0 / 30.0,
            &json!({"move":[0,-60],"pace":"walk","stance":"stand"}),
            &|_, _| 0.0,
            [0.0, -1.5],
            &Value::Null,
            &mut inv,
            &mut alloc,
        );
    }
    let vw = n(&r.rifleman.soldier.state, "speed");
    assert!((vc - carry).abs() < 0.08 && vw > carry + 0.2);
}
#[test]
fn buddyaidbench_rich_cost() {
    let (mut r, mut inv, mut alloc) = new(9, "tl", 5);
    let start = std::time::Instant::now();
    for i in 0..3600 {
        let moving = i % 600 < 300;
        r.step(1.0/30.0,&json!({"move":if moving{json!([0,-50])}else{Value::Null},"pace":"run","stance":if moving{"stand"}else{"prone"}}),&|_,_|0.0,if moving{[0.0,-2.7]}else{[0.0,0.0]},&if moving{Value::Null}else{json!({"fire":"rifle","aim":[20,0.5,-80],"gap":1.1})},&mut inv,&mut alloc);
    }
    let ms = start.elapsed().as_secs_f64() * 1000.0 / 120.0;
    println!("rich Marine: {ms:.3} ms per simulated second");
    assert!(ms < 4.0);
}
