use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    inventory::Inventory,
    richmarine::{PoseSource, RichMarine},
    weapons::ItemAllocator,
};
use serde_json::json;
#[test]
fn owned_rich_pose_matches_source_and_crosses_thread_snapshot() {
    fn clone_send<T: Clone + Send + 'static>() {}
    clone_send::<PoseSource>();
    let (tx, rx) = std::sync::mpsc::channel::<(PoseSource, serde_json::Value)>();
    let renderer = std::thread::spawn(move || {
        let mut out = Acc::new("owned rich pose / real source composition / thread transfer", Tol::DEFAULT);
        let mut cases = 0;
        for (p, expected) in rx {
            out.json(&json!({"pose":p.pose,"weapon":p.weapon}), &expected, &cases.to_string());
            cases += 1;
        }
        assert_eq!(cases, 54);
        assert!(out.report());
    });
    for c in Golden::load("infantry/rich-pose.reference.json").cases() {
        let mut rich = RichMarine::new(
            &json!({"id":7,"role":"tl","seed":3,"body":{}}),
            &mut Inventory::default(),
            None,
            &mut ItemAllocator::default(),
        );
        let i = &c["input"];
        rich.rifleman.load_snapshot(&i["rifleman"], &i["soldier"], &i["slots"]);
        let before = rich.rifleman.snapshot();
        let payload = rich.pose_source();
        assert_eq!(rich.rifleman.snapshot(), before, "snapshot extraction does not change the simulation");
        let owned = payload.clone();
        drop(rich);
        drop(payload);
        tx.send((owned, c["output"].clone())).unwrap();
    }
    drop(tx);
    renderer.join().unwrap();
}
