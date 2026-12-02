use ngc_core::rng::Mulberry32;
use ngc_infantry::{
    invbridge::{Binding, InvBridge},
    inventory::Inventory,
    rifleman::Rifleman,
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
use std::collections::HashSet;
pub fn id(inv: &Inventory, uid: &Value) -> Option<usize> {
    inv.items.iter().position(|i| i.data["uid"] == *uid)
}
pub fn snapshot(r: &Rifleman, b: &InvBridge, inv: &Inventory, alloc: &ItemAllocator, last: &Value) -> Value {
    let mut seen: HashSet<_> = inv.walk(b.root).into_iter().collect();
    seen.insert(b.root);
    let mut detached = vec![];
    let mut retain = |it: usize| {
        if seen.insert(it) {
            detached.push(inv.snapshot(it));
            seen.extend(inv.walk(it));
        }
    };
    for w in &b.weapons {
        retain(w.item);
        if let Some(last) = w.last {
            retain(last);
        }
    }
    for (it, _) in &b.views {
        retain(*it);
    }
    json!({"rifleman":r.snapshot(),"soldier":r.soldier.snapshot(),"slots":r.slots.iter().map(|w|w.snapshot()).collect::<Vec<_>>(),"inventory":inv.snapshot(b.root),"detached":detached,"rng":r.rng.state(),"allocation":[inv.allocation,alloc.next],"bridge":{"weapons":b.weapons.iter().map(|w|json!({"slot":w.slot,"uid":inv.items[w.item].data["uid"],"last":w.last.map(|i|inv.items[i].data["uid"].clone()),"index":r.slots.iter().position(|s|s.binding==Some(w.item)).map(|i|i as i64).unwrap_or(-1)})).collect::<Vec<_>>(),"views":b.views.iter().map(|(i,last)|json!({"uid":inv.items[*i].data["uid"],"last":last})).collect::<Vec<_>>()},"last":last})
}
pub fn restore(s: &Value) -> (Rifleman, InvBridge, Inventory, ItemAllocator) {
    let mut inv = Inventory::default();
    let root = inv.restore(&s["inventory"]);
    for item in s["detached"].as_array().unwrap() {
        inv.restore(item);
    }
    let mut b = InvBridge::new(root);
    b.attached = true;
    let mut alloc = ItemAllocator { next: s["allocation"][1].as_u64().unwrap() };
    let mut r = Rifleman::new(&json!({}), &InvBridge::loadout(), &mut alloc, &mut b.access(&mut inv));
    r.load_snapshot(&s["rifleman"], &s["soldier"], &s["slots"]);
    r.rng = Mulberry32::new(s["rng"].as_u64().unwrap() as u32);
    b.weapons = s["bridge"]["weapons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            let it = id(&inv, &w["uid"]).unwrap();
            r.slots[w["index"].as_u64().unwrap() as usize].binding = Some(it);
            Binding {
                slot: w["slot"].as_str().unwrap().into(),
                item: it,
                last: if w["last"].is_null() { None } else { id(&inv, &w["last"]) },
            }
        })
        .collect();
    b.views = s["bridge"]["views"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (id(&inv, &v["uid"]).unwrap(), v["last"].as_str().map(str::to_owned)))
        .collect();
    inv.allocation = s["allocation"][0].as_u64().unwrap();
    (r, b, inv, alloc)
}
