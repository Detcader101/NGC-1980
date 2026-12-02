use super::*;
use ngc_infantry::foot::{DefaultMedical, DefaultWeapon};
#[test]
fn source_default_constructor_spare_magazine_exhaustion_and_medical_parts() {
    let g = Golden::load("infantry/foot-leaves.reference.json");
    let mut raw = Acc::new("foot default constructors/leaf restores", Tol::EXACT);
    let mut out = Acc::new("foot weapon/medical/HUD leaves", Tol::EXACT);
    let mut args = Acc::new("foot leaf effects", Tol::EXACT);
    let mut steps = 0;
    for c in g.cases() {
        if c["input"]["fn"] == "constructors" {
            raw.json(
                &snapshot(&FootCraft::default(), &DefaultFootSlots::default(), &Camera::default(), &Value::Null),
                &c["output"],
                "constructors",
            );
            continue;
        }
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{}/{i}", c["name"].as_str().unwrap());
            let mut w = DefaultWeapon::default();
            let mut m = DefaultMedical::default();
            w.state = s["state"]["weapon"].clone();
            m.hp = s["state"]["medical"].clone();
            let mut last = s["state"]["last"].clone();
            let mut input = s["state"]["input"].clone();
            let read = |w: &DefaultWeapon, m: &DefaultMedical, last: &Value, input: &Value| json!({"weapon":w.state,"medical":m.hp,"last":last,"input":input});
            let mut expected = s["state"].clone();
            expected.as_object_mut().unwrap().remove("calls");
            raw.json(&read(&w, &m, &last, &input), &expected, &at);
            let t = Rc::new(RefCell::new(Tape {
                calls: s["next"]["calls"].as_array().unwrap(),
                cursor: 0,
                args: &mut args,
                spec: json!({}),
                ship: Value::Null,
            }));
            let mut services = Services(t.clone());
            let cmd = &s["input"];
            last = match cmd["op"].as_str() {
                Some("key") => json!(w.key(cmd["code"].as_str().unwrap(), &mut services)),
                Some("resetWeapon") => {
                    w.reset();
                    Value::Null
                }
                Some("resetMedical") => {
                    m.reset();
                    Value::Null
                }
                Some("hit") => {
                    input = cmd["hit"].clone();
                    m.hit(&mut input)
                }
                Some("read") => json!({"total":m.total(),"speedK":m.speed_k(),"medical":m.hud(),"weapon":w.hud()}),
                _ => {
                    input = json!({"fire":cmd["fire"],"eye":{"x":0.5,"y":1.6,"z":-0.2},"dir":{"x":0,"y":0.1,"z":-0.99498743710662},"vel":{"x":1,"y":0,"z":-0.5}});
                    json!(w.update(num(&cmd["dt"]), &input, &mut services))
                }
            };
            assert_eq!(t.borrow().cursor, t.borrow().calls.len());
            let mut expected = s["next"].clone();
            expected.as_object_mut().unwrap().remove("calls");
            out.json(&read(&w, &m, &last, &input), &expected, &at);
            steps += 1;
        }
    }
    println!("{steps} independently restored foot leaf steps");
    assert!(raw.report() & out.report() & args.report());
}
