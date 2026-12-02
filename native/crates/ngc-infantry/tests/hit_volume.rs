use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_infantry::marine::{HitVolume, Marine, seg_hit};
use serde_json::{Value, json};
fn v(a: &Value) -> [f64; 3] {
    [f64_of(&a[0]), f64_of(&a[1]), f64_of(&a[2])]
}
#[test]
fn owned_volume_and_body_part_match_source_across_thread() {
    fn copy_send<T: Copy + Send + 'static>() {}
    copy_send::<HitVolume>();
    let (tx, rx) = std::sync::mpsc::channel::<(HitVolume, Value, Value)>();
    let reader = std::thread::spawn(move || {
        let mut out = Acc::new("owned hit volume / source entry and body part", Tol::DEFAULT);
        let mut cases = 0;
        for (volume, input, expected) in rx {
            assert_eq!(volume.stance_t.is_nan(), input["stanceT"].is_null());
            let pad = f64_of(&input["pad"]);
            let hits = input["rays"]
                .as_array()
                .unwrap()
                .iter()
                .map(|ray| {
                    let (a, b) = (v(&ray[0]), v(&ray[1]));
                    let t = volume.seg_hit(a, b, pad);
                    let hit = volume.hit(a, b, pad);
                    let infinite = seg_hit(&volume, a, b, pad);
                    if hit.is_none() {
                        assert!(infinite.is_infinite() && infinite.is_sign_positive());
                    } else {
                        assert_eq!(infinite, t);
                    }
                    json!({"t":t,"hit":hit.map(|h|json!({"t":h.t,"point":h.point,"part":h.part}))})
                })
                .collect::<Vec<_>>();
            out.json(&json!({"height":volume.height(),"hits":hits}), &expected, &cases.to_string());
            cases += 1;
        }
        assert_eq!(cases, 540);
        assert!(out.report());
    });
    for c in Golden::load("infantry/marine-hit-volume.reference.json").cases() {
        let i = &c["input"];
        let volume = HitVolume::new(
            v(&i["position"]),
            f64_of(&i["yaw"]),
            i["from"].as_str().unwrap(),
            i["to"].as_str().unwrap(),
            if i["stanceT"].is_null() { f64::NAN } else { f64_of(&i["stanceT"]) },
            i["able"] == true,
        );
        tx.send((volume, i.clone(), c["output"].clone())).unwrap();
    }
    drop(tx);
    reader.join().unwrap();
}
#[test]
fn extracted_volume_matches_all_frozen_body_and_nan_clock_queries() {
    let mut out = Acc::new("owned extraction / frozen Marine and NaN-clock source queries", Tol::DEFAULT);
    let mut clocks = Acc::new("owned extraction / actual NaN clock preserved", Tol::EXACT);
    let mut count = 0;
    for file in ["infantry/marine.reference.json", "infantry/marine-clock.reference.json"] {
        for c in Golden::load(file).cases() {
            let Some(steps) = c["steps"].as_array() else { continue };
            for step in steps {
                for s in [&step["state"], &step["next"]] {
                    let body = Marine { state: s["body"].clone() };
                    let volume = body.hit_volume();
                    drop(body);
                    let [x, y, z] = volume.position;
                    if file.contains("marine-clock") {
                        clocks.val(volume.stance_t, &s["clock"][0], || count.to_string());
                        out.json(&json!({"height":volume.height(),"part":volume.part_at([x+0.23,y+0.9,z]),"segments":[volume.seg_hit([-4.,0.22,0.],[4.,0.22,0.],0.02),volume.seg_hit([-4.,1.,0.],[4.,1.,0.],0.02)]}),&json!({"height":s["height"],"part":s["part"],"segments":s["segments"]}),&count.to_string());
                    } else {
                        let parts = [[-0.3, 0.3, 0.], [0., 0.95, 0.], [0.25, 1.3, 0.], [0., 1.7, 0.], [0., 0.22, -1.]]
                            .map(|p| volume.part_at([x + p[0], y + p[1], z + p[2]]));
                        let segments = [
                            [[0., 1., -3.], [0., 1., 3.]],
                            [[0., 0.22, -3.], [0., 0.22, 3.]],
                            [[0., 3., 0.], [0., -1., 0.]],
                            [[3., 1., -3.], [3., 1., 3.]],
                        ]
                        .map(|[a, b]| {
                            volume.seg_hit([a[0] + x, a[1] + y, a[2] + z], [b[0] + x, b[1] + y, b[2] + z], 0.02)
                        });
                        out.json(
                            &json!({"height":volume.height(),"parts":parts,"segments":segments}),
                            &s["queries"],
                            &count.to_string(),
                        );
                    }
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, 2490);
    assert!(clocks.report());
    assert!(out.report());
}
