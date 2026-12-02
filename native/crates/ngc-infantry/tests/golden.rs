use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};
use ngc_infantry::{animation as a, carepose as c, headcodec as h, locomotion as l};

fn obj(fields: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::Object(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
}
fn nums(values: impl IntoIterator<Item = f64>) -> Value {
    Value::Array(values.into_iter().map(Value::from).collect())
}
fn tree(label: &str, got: &Value, want: &Value, numbers: &mut (Vec<f64>, Vec<f64>)) {
    match want {
        Value::Number(_) => {
            assert!(got.is_number(), "{label}: expected number, got {got}");
            numbers.0.push(f64_of(got));
            numbers.1.push(f64_of(want));
        }
        Value::Array(values) => {
            let actual = got.as_array().unwrap_or_else(|| panic!("{label}: expected array, got {got}"));
            assert_eq!(actual.len(), values.len(), "{label}: array length");
            for (i, (actual, expected)) in actual.iter().zip(values).enumerate() {
                tree(&format!("{label}/{i}"), actual, expected, numbers);
            }
        }
        Value::Object(values) => {
            let actual = got.as_object().unwrap_or_else(|| panic!("{label}: expected object, got {got}"));
            assert_eq!(actual.keys().collect::<Vec<_>>(), values.keys().collect::<Vec<_>>(), "{label}: keys");
            for (k, v) in values {
                tree(&format!("{label}/{k}"), &actual[k], v, numbers);
            }
        }
        _ => assert_eq!(got, want, "{label}"),
    }
}
fn checked(label: &str, got: Value, want: &Value, tol: Tol, total: &mut (Vec<f64>, Vec<f64>)) {
    let mut values = (Vec::new(), Vec::new());
    tree(label, &got, want, &mut values);
    compare(label, &values.0, &values.1, tol).assert_ok();
    total.0.extend(values.0);
    total.1.extend(values.1);
}
fn report(label: &str, values: &(Vec<f64>, Vec<f64>), tol: Tol) {
    let stats = compare(label, &values.0, &values.1, tol);
    println!("{}", stats.summary());
    stats.assert_ok();
}
fn channels(v: &Value) -> a::Channels<Value> {
    v.as_object()
        .unwrap()
        .iter()
        .map(|(k, frames)| {
            (k.clone(), frames.as_array().unwrap().iter().map(|f| (f64_of(&f[0]), f[1].clone())).collect())
        })
        .collect()
}

#[test]
fn animation_pure_and_every_isolated_spring_step() {
    let g = Golden::load("infantry/animation.reference.json");
    let mut exact = (Vec::new(), Vec::new());
    let mut spring = (Vec::new(), Vec::new());
    let mut steps = 0;
    for case in g.cases() {
        let name = case["name"].as_str().unwrap();
        if let Some(sequence) = case["steps"].as_array() {
            for step in sequence {
                let mut s = a::Spring { position: f64_of(&step["state"]["p"]), velocity: f64_of(&step["state"]["v"]) };
                let i = &step["input"];
                a::step_spring(
                    &mut s,
                    f64_of(&i["target"]),
                    f64_of(&i["omega"]),
                    f64_of(&i["damping"]),
                    f64_of(&i["dt"]),
                );
                checked(
                    name,
                    obj([("p", Value::from(s.position)), ("v", Value::from(s.velocity))]),
                    &step["next"],
                    Tol::DEFAULT,
                    &mut spring,
                );
                steps += 1;
            }
            assert_eq!(case["output"], sequence.last().unwrap()["next"]);
            continue;
        }
        let i = &case["input"];
        let args = &i["args"];
        let got = match i["fn"].as_str().unwrap() {
            "easePose" => Value::from(a::ease_pose(f64_of(&args[0]))),
            "activeIdle" => Value::from(a::active_idle(f64_of(&args[0]))),
            "compileTrack" => {
                let track = args[0]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| {
                        (f64_of(&f[0]), f[1].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    })
                    .collect();
                Value::Object(
                    a::compile_track(&track)
                        .into_iter()
                        .map(|(k, frames)| {
                            (
                                k,
                                Value::Array(
                                    frames
                                        .into_iter()
                                        .map(|(t, value)| Value::Array(vec![Value::from(t), value]))
                                        .collect(),
                                ),
                            )
                        })
                        .collect(),
                )
            }
            "sampleChannel" => {
                let sample = a::sample_channel(
                    &channels(&args[0]),
                    args[1].as_str().unwrap(),
                    f64_of(&args[2]),
                    args[3].clone(),
                );
                obj([("a", sample.a), ("b", sample.b), ("t", Value::from(sample.t))])
            }
            "stepSpring" => {
                let mut s = a::Spring { position: f64_of(&i["state"]["p"]), velocity: f64_of(&i["state"]["v"]) };
                a::step_spring(
                    &mut s,
                    f64_of(&i["target"]),
                    f64_of(&i["omega"]),
                    f64_of(&i["damping"]),
                    f64_of(&i["dt"]),
                );
                assert!(s.position.is_nan() && s.velocity.is_nan(), "the JS defect must remain NaN");
                compare(name, &[s.position, s.velocity], &f64s(&case["output"]["numeric"]), Tol::EXACT).assert_ok();
                continue;
            }
            other => panic!("unreplayed animation operation {other}"),
        };
        checked(name, got, &case["output"], Tol::EXACT, &mut exact);
    }
    assert_eq!(steps, 36);
    report("animation arithmetic", &exact, Tol::EXACT);
    report("animation isolated steps", &spring, Tol::DEFAULT);
}

#[test]
fn locomotion_all_golden_inputs() {
    let mut exact = (Vec::new(), Vec::new());
    let mut trig = (Vec::new(), Vec::new());
    for case in Golden::load("infantry/locomotion.reference.json").cases() {
        let name = case["name"].as_str().unwrap();
        let args = &case["input"]["args"];
        match case["input"]["fn"].as_str().unwrap() {
            "stepLength" => checked(
                name,
                Value::from(l::step_length(f64_of(&args[0]), args[1].as_str().unwrap())),
                &case["output"],
                Tol::EXACT,
                &mut exact,
            ),
            "gaitFoot" => {
                let f = l::gait_foot(f64_of(&args[0]), f64_of(&args[1]), f64_of(&args[2]), f64_of(&args[3]));
                checked(
                    name,
                    obj([
                        ("support", Value::from(f.support)),
                        ("lift", Value::from(f.lift)),
                        ("pitch", Value::from(f.pitch)),
                        ("along", Value::from(f.along)),
                    ]),
                    &case["output"],
                    Tol::DEFAULT,
                    &mut trig,
                );
            }
            other => panic!("unreplayed locomotion operation {other}"),
        }
    }
    report("locomotion stride", &exact, Tol::EXACT);
    report("locomotion gait", &trig, Tol::DEFAULT);
}
fn hands(h: Option<c::Hands>) -> Value {
    let Some(h) = h else { return Value::Null };
    let mut v = obj([("L", nums(h.left)), ("R", nums(h.right))]);
    let o = v.as_object_mut().unwrap();
    if let Some(s) = h.spine {
        o.insert("spine".into(), nums(s));
    }
    if let Some(s) = h.chest {
        o.insert("chest".into(), nums(s));
    }
    if let Some(s) = h.dy {
        o.insert("dy".into(), Value::from(s));
    }
    if let Some(s) = h.stand {
        o.insert("stand".into(), Value::from(s));
    }
    v
}
#[test]
fn carepose_all_golden_inputs() {
    let mut values = (Vec::new(), Vec::new());
    for case in Golden::load("infantry/carepose.reference.json").cases() {
        let i = &case["input"];
        let args = &i["args"];
        let got = match i["fn"].as_str().unwrap() {
            "careHands" => hands(c::care_hands(args[0].as_str().unwrap(), f64_of(&args[1]), f64_of(&args[2]))),
            "throwHands" => {
                hands(c::throw_hands(args[0].as_str().unwrap(), f64_of(&args[1]), args[2].as_bool().unwrap()))
            }
            "climbHands" => hands(Some(c::climb_hands(f64_of(&args[0])))),
            "swimHands" => hands(Some(c::swim_hands(f64_of(&args[0]), f64_of(&args[1])))),
            "selfAidHands" => hands(Some(c::self_aid_hands(args[0].as_str().unwrap(), f64_of(&args[1])))),
            "drillAt" => c::drill_at(f64_of(&args[0]))
                .map(|(phase, p)| obj([("phase", Value::from(phase)), ("p", Value::from(p))]))
                .unwrap_or(Value::Null),
            other => panic!("unreplayed care operation {other}"),
        };
        checked(case["name"].as_str().unwrap(), got, &case["output"], Tol::DEFAULT, &mut values);
    }
    report("carepose", &values, Tol::DEFAULT);
}
fn strings(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect()
}
fn surface(v: &Value) -> h::Surface {
    h::Surface {
        pos: f64s(&v["pos"]),
        nor: f64s(&v["nor"]),
        col: f64s(&v["col"]),
        fig: f64s(&v["fig"]),
        rm: f64s(&v["rm"]),
        pt: f64s(&v["pt"]),
        index: v["index"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as usize).collect(),
        skin_acc: v["skinAcc"]
            .as_array()
            .unwrap()
            .iter()
            .map(|acc| acc.as_object().unwrap().iter().map(|(k, v)| (k.clone(), f64_of(v))).collect())
            .collect(),
        verts: v["verts"].as_u64().unwrap() as usize,
        tris: v["tris"].as_u64().unwrap() as usize,
        cell: f64_of(&v["cell"]),
    }
}
fn surface_value(s: h::Surface) -> Value {
    obj([
        ("pos", nums(s.pos)),
        ("nor", nums(s.nor)),
        ("col", nums(s.col)),
        ("fig", nums(s.fig)),
        ("rm", nums(s.rm)),
        ("pt", nums(s.pt)),
        ("index", Value::Array(s.index.into_iter().map(Value::from).collect())),
        (
            "skinAcc",
            Value::Array(
                s.skin_acc
                    .into_iter()
                    .map(|acc| Value::Object(acc.into_iter().map(|(k, v)| (k, Value::from(v))).collect()))
                    .collect(),
            ),
        ),
        ("verts", Value::from(s.verts)),
        ("tris", Value::from(s.tris)),
        ("cell", Value::from(s.cell)),
    ])
}
#[test]
fn headcodec_packed_bytes_and_decoded_values_are_exact() {
    let mut values = (Vec::new(), Vec::new());
    for case in Golden::load("infantry/headcodec.reference.json").cases() {
        let args = &case["input"]["args"];
        let got = match case["input"]["fn"].as_str().unwrap() {
            "sourceKey" => Value::from(h::source_key(&strings(&args[0]))),
            "packSurface" => {
                let c = f64s(&args[1]);
                let packed = h::pack_surface(&surface(&args[0]), [c[0], c[1], c[2]], &strings(&args[2]));
                obj([
                    ("v", Value::from(packed.v)),
                    ("t", Value::from(packed.t)),
                    ("c", nums(packed.c)),
                    ("d", Value::from(packed.d)),
                ])
            }
            "unpackSurface" => {
                let p = &args[0];
                let c = f64s(&p["c"]);
                let packed = h::PackedSurface {
                    v: p["v"].as_u64().unwrap() as usize,
                    t: p["t"].as_u64().unwrap() as usize,
                    c: [c[0], c[1], c[2]],
                    d: p["d"].as_str().unwrap().into(),
                };
                surface_value(h::unpack_surface(&packed, &strings(&args[1]), f64_of(&args[2])))
            }
            other => panic!("unreplayed codec operation {other}"),
        };
        checked(case["name"].as_str().unwrap(), got, &case["output"], Tol::EXACT, &mut values);
    }
    report("headcodec", &values, Tol::EXACT);
}
