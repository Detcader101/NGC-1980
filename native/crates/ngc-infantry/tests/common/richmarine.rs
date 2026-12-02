//! Full source snapshot codec shared by the fixed cost proof and its live-call timing example.
use crate::common::invbridge;
use ngc_infantry::{inventory::Inventory, medical::Medical, richmarine::RichMarine, weapons::ItemAllocator};
use serde_json::{Value, json};
pub fn restore(init: &Value, s: &Value) -> (RichMarine, Inventory, ItemAllocator) {
    let mut rm = RichMarine::new(&init["unit"], &mut Inventory::default(), None, &mut ItemAllocator::default());
    let (r, b, inv, alloc) = invbridge::restore(s);
    rm.rifleman = r;
    rm.bridge = b;
    rm.state = s["rm"].clone();
    rm.input = s["input"].clone();
    rm.sharing = [s["sharing"]["rMods"] == true, s["sharing"]["sMods"] == true];
    rm.medical = Medical::new(&json!({"massKg":s["medical"]["massKg"]}), 0);
    rm.medical.load_snapshot(s["medical"].clone(), s["rng"].as_u64().unwrap() as u32);
    (rm, inv, alloc)
}
pub fn snapshot(rm: &RichMarine, inv: &Inventory, alloc: &ItemAllocator, last: &Value) -> Value {
    let mut s = invbridge::snapshot(&rm.rifleman, &rm.bridge, inv, alloc, last);
    s["rm"] = rm.state.clone();
    s["medical"] = rm.medical.state.clone();
    s["input"] = rm.input.clone();
    s["sharing"] = json!({"rMods":rm.sharing[0],"sMods":rm.sharing[1]});
    s
}
