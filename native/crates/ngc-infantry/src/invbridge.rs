//! infantry/invbridge.js. Magazine views address the existing Inventory arena, including detached items.
use crate::{
    ballistics,
    inventory::{Inventory, ItemId},
    items,
    rifleman::Rifleman,
    weapons::{AmmoInventory, ItemAllocator, Weapon},
};
use serde_json::{Value, json};
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
pub fn weapon_key(id: &str) -> Option<&'static str> {
    Some(match id {
        "m16a1" | "m4a1_rw" => "M16A1",
        "m16a1_m203" => "M16A1/M203",
        "m60" => "M60",
        "m72a2" => "M72A2",
        "m1911a1" => "M1911A1",
        _ => return None,
    })
}
fn fit_of(inv: &Inventory, it: ItemId) -> Option<&'static str> {
    let d = inv.def(it);
    if !d["mag"].is_null() {
        match d["mag"]["cal"].as_str() {
            Some("556") => Some("M16-20"),
            Some("45") => Some("M1911-7"),
            Some("762n") => Some("M60-belt"),
            _ => None,
        }
    } else if !d["round40"].is_null() {
        Some("40mm")
    } else {
        None
    }
}
fn default_round(fit: &str) -> &'static str {
    match fit {
        "M16-20" => "M193",
        "M1911-7" => "M1911",
        "M60-belt" => "M80",
        _ => "M433",
    }
}
#[derive(Clone, Debug)]
pub struct Binding {
    pub slot: String,
    pub item: ItemId,
    pub last: Option<ItemId>,
}
#[derive(Clone, Debug)]
pub struct InvBridge {
    pub root: ItemId,
    pub weapons: Vec<Binding>,
    pub views: Vec<(ItemId, Option<String>)>,
    pub attached: bool,
    pub retired: Vec<Weapon>,
}
impl InvBridge {
    pub fn new(root: ItemId) -> Self {
        Self { root, weapons: vec![], views: vec![], attached: false, retired: vec![] }
    }
    pub fn loadout() -> Value {
        json!({"kitKg":0,"slots":[]})
    }
    pub fn access<'a>(&'a mut self, inventory: &'a mut Inventory) -> BridgeInventory<'a> {
        BridgeInventory { bridge: self, inventory }
    }
    pub fn view(&mut self, inv: &Inventory, item: Option<ItemId>) -> Value {
        let Some(it) = item else {
            return Value::Null;
        };
        let Some(fit) = fit_of(inv, it) else {
            return Value::Null;
        };
        let vi = if let Some(i) = self.views.iter().position(|(id, _)| *id == it) {
            i
        } else {
            self.views.push((it, None));
            self.views.len() - 1
        };
        let d = inv.def(it);
        let mag = !d["mag"].is_null();
        let rounds = if mag {
            inv.mag_count(it)
        } else if inv.items[it].data["_spent"] == true {
            0.0
        } else {
            1.0
        };
        let r = if mag {
            inv.mag_top(it).or(self.views[vi].1.as_deref())
        } else {
            d["round40"].as_str().map(|r| if r == "M406" { "M433" } else { r })
        };
        let round = r.filter(|r| ballistics::ROUNDS.iter().any(|b| b.key == *r)).unwrap_or(default_round(fit));
        json!({"inst":inv.snapshot(it),"fit":fit,"id":inv.items[it].data["uid"],"kind":if fit=="M60-belt"{"belt"}else if mag{"mag"}else{"round"},"name":d["name"],"cap":if mag{n(&d["mag"],"cap")}else{1.0},"tracerLast":0,"rounds":rounds,"round":round})
    }
    fn item_of(&self, inv: &Inventory, view: &Value) -> Option<ItemId> {
        let uid = view.get("inst")?.get("uid")?;
        inv.items.iter().position(|i| i.data["uid"] == *uid)
    }
    pub fn weapon_items(&self, inv: &Inventory) -> Vec<(String, ItemId)> {
        self.weapon_item_iter(inv).map(|(s, it)| (s.to_owned(), it)).collect()
    }
    fn weapon_item_iter<'a>(&'a self, inv: &'a Inventory) -> impl Iterator<Item = (&'static str, ItemId)> + 'a {
        ["primary", "secondary", "holster"].into_iter().filter_map(|s| {
            inv.slot(self.root, s)
                .filter(|it| weapon_key(inv.items[*it].data["id"].as_str().unwrap()).is_some())
                .map(|it| (s, it))
        })
    }
    fn make_weapon(&mut self, it: ItemId, inv: &mut Inventory, alloc: &mut ItemAllocator) -> Weapon {
        let id = inv.items[it].data["id"].as_str().unwrap().to_owned();
        let key = weapon_key(&id).unwrap();
        let mag = self.view(inv, inv.slot(it, "mag"));
        let mut w = Weapon::new(
            if key == "M16A1/M203" { "M16A1" } else { key },
            &json!({"mag":mag}),
            alloc,
            &mut self.access(inv),
        );
        if key == "M16A1/M203" {
            let loaded = inv.slot(it, "gl").is_some();
            w.gl = Some(Box::new(Weapon::new("M203", &json!({"loaded":loaded}), alloc, &mut self.access(inv))));
        }
        if id == "m4a1_rw" {
            w.state["seized"] = true.into();
        }
        w.binding = Some(it);
        w
    }
    pub fn attach(&mut self, r: &mut Rifleman, inv: &mut Inventory, alloc: &mut ItemAllocator) {
        self.attached = true;
        self.weapons.clear();
        r.slots.clear();
        let items = self.weapon_items(inv);
        for (_, it) in &items {
            r.slots.push(self.make_weapon(*it, inv, alloc));
        }
        r.state["slot"] = 0.into();
        for (slot, it) in items {
            self.weapons.push(Binding { slot, item: it, last: inv.slot(it, "mag") });
        }
    }
    pub fn sync(&mut self, r: &mut Rifleman, inv: &mut Inventory, alloc: &mut ItemAllocator) {
        if !self.attached {
            return;
        }
        let same = self.weapon_item_iter(inv).map(|(_, i)| i).eq(self.weapons.iter().map(|b| b.item));
        if !same {
            let items = self.weapon_items(inv);
            let cur = r.carrier().and_then(|w| w.binding);
            let mut next = vec![];
            let mut slots = vec![];
            for (slot, it) in items {
                if let Some(old) = self.weapons.iter().find(|w| w.item == it) {
                    next.push(old.clone());
                    if let Some(k) = r.slots.iter().position(|w| w.binding == Some(it)) {
                        slots.push(r.slots.remove(k));
                    } else {
                        let k =
                            self.retired.iter().position(|w| w.binding == Some(it)).expect("bridge weapon identity");
                        slots.push(self.retired.remove(k));
                    }
                } else {
                    slots.push(self.make_weapon(it, inv, alloc));
                    next.push(Binding { slot, item: it, last: inv.slot(it, "mag") });
                }
            }
            self.weapons = next;
            r.slots = slots;
            r.state["slot"] = r.slots.iter().position(|w| w.binding == cur).unwrap_or(0).into();
            r.state["glMode"] = false.into();
        }
        for i in 0..self.weapons.len() {
            let (binding_item, binding_last) = (self.weapons[i].item, self.weapons[i].last);
            let Some(slot) = r.slots.iter().position(|w| w.binding == Some(binding_item)) else {
                continue;
            };
            let Some(ref entries) = inv.items[binding_item].slots else {
                continue;
            };
            if !entries.iter().any(|(s, _)| s == "mag") {
                continue;
            }
            let gun = self.item_of(inv, &r.slots[slot].state["mag"]);
            let item = inv.slot(binding_item, "mag");
            if gun != binding_last {
                if let Some(item) = item.filter(|_| item != gun) {
                    inv.detach(item);
                }
                if let Some(gun) = gun {
                    inv.detach(gun);
                    inv.slot_in(binding_item, "mag", gun);
                }
                self.weapons[i].last = gun;
            } else if item != binding_last && !r.slots[slot].busy() {
                r.slots[slot].state["mag"] = self.view(inv, item);
                self.weapons[i].last = item;
            }
        }
        self.weapons.retain(|w| {
            if r.slots.iter().any(|s| s.binding == Some(w.item)) {
                true
            } else {
                if inv.parent_of(w.item).is_some() {
                    inv.detach(w.item);
                }
                false
            }
        });
        inv.prune(self.root);
        self.refresh(r, inv);
    }
    pub fn refresh(&mut self, r: &mut Rifleman, inv: &mut Inventory) {
        for w in &mut r.slots {
            w.refresh_inventory(&mut self.access(inv));
        }
    }
    fn candidates(&self, inv: &Inventory, fit: &str) -> Vec<ItemId> {
        inv.find_all(self.root, |it, item, _| {
            fit_of(inv, it) == Some(fit)
                && item.data["_spent"] != true
                && !self.weapons.iter().any(|w| inv.is_within(it, w.item))
        })
    }
}
pub struct BridgeInventory<'a> {
    pub bridge: &'a mut InvBridge,
    pub inventory: &'a mut Inventory,
}
impl AmmoInventory for BridgeInventory<'_> {
    fn find(&mut self, fit: &str, prefer: &str) -> Value {
        let mut best = Value::Null;
        let mut bn = 0.0;
        for it in self.bridge.candidates(self.inventory, fit) {
            let v = self.bridge.view(self.inventory, Some(it));
            let count = n(&v, "rounds");
            if count <= 0.0 && prefer != "emptiest" {
                continue;
            }
            if best.is_null() || if prefer == "emptiest" { count < bn } else { count > bn } {
                best = v;
                bn = count;
            }
        }
        best
    }
    fn remove(&mut self, item: &Value) -> bool {
        if let Some(it) = self.bridge.item_of(self.inventory, item) {
            self.inventory.detach(it);
            true
        } else {
            false
        }
    }
    fn add(&mut self, item: Value) -> bool {
        if let Some(it) = self.bridge.item_of(self.inventory, &item) {
            self.inventory.detach(it);
            self.inventory.auto_store(self.bridge.root, it, None).is_some()
        } else {
            false
        }
    }
    fn count(&mut self, fit: &str) -> f64 {
        let mut nrounds = 0.0;
        for it in self.bridge.candidates(self.inventory, fit) {
            nrounds += n(&self.bridge.view(self.inventory, Some(it)), "rounds");
        }
        nrounds
    }
    fn total_kg(&mut self) -> f64 {
        let mut mass = self.inventory.total_weight(self.bridge.root);
        for w in &self.bridge.weapons {
            mass -= n(self.inventory.def(w.item), "kg");
        }
        ngc_core::jsmath::max(0.0, mass)
    }
    fn step(&mut self, _dt: f64) {}
    fn weapon_removed(&mut self, weapon: Weapon) {
        self.bridge.retired.push(weapon);
    }
    fn refresh(&mut self, item: &Value) -> Value {
        if let Some(it) = self.bridge.item_of(self.inventory, item) {
            self.bridge.view(self.inventory, Some(it))
        } else {
            item.clone()
        }
    }
    fn set_rounds(&mut self, item: &mut Value, rounds: f64) {
        let Some(it) = self.bridge.item_of(self.inventory, item) else {
            item["rounds"] = rounds.into();
            return;
        };
        if self.inventory.def(it)["mag"].is_null() {
            self.inventory.set(it, "_spent", rounds <= 0.0);
        } else {
            self.bridge.view(self.inventory, Some(it));
            let vi = self.bridge.views.iter().position(|(id, _)| *id == it).unwrap();
            let mut c = self.inventory.mag_count(it);
            while c > rounds {
                if let Some(last) = self.inventory.mag_pop(it) {
                    self.bridge.views[vi].1 = Some(last);
                }
                c -= 1.0;
            }
            if rounds > c {
                let fit = fit_of(self.inventory, it).unwrap();
                let r = self.bridge.views[vi].1.as_deref().unwrap_or(default_round(fit)).to_owned();
                self.inventory.mag_push(it, &r, rounds - c);
            }
        }
        *item = self.bridge.view(self.inventory, Some(it));
    }
}
/// Friendly-pad/carrier rearm, preserving source item issue order and magazine segment order.
pub fn resupply(inv: &mut Inventory, root: ItemId) -> Vec<String> {
    let mut got = vec![];
    let mut refilled = 0;
    let mags = inv.find_all(root, |_, _, d| !d["mag"].is_null());
    for it in mags {
        let d = inv.def(it).clone();
        match d["mag"]["cal"].as_str() {
            Some("556") => {
                let cap = n(&d["mag"], "cap");
                if inv.mag_count(it) < cap {
                    inv.set(it, "ammo", json!([]));
                    inv.mag_push(it, "M196", 2.0);
                    inv.mag_push(it, "M193", cap - 2.0);
                    refilled += 1;
                }
            }
            Some("45") if inv.mag_count(it) < 7.0 => {
                inv.set(it, "ammo", json!([]));
                inv.mag_push(it, "M1911", 7.0);
                refilled += 1;
            }
            Some("762n") if inv.mag_count(it) < 100.0 => {
                inv.set(it, "ammo", json!([]));
                inv.mag_push(it, "M80", 100.0);
                refilled += 1;
            }
            _ => {}
        }
    }
    if refilled > 0 {
        got.push(format!("{refilled} MAGAZINES REFILLED"));
    }
    let mags = inv.find_all(root, |_, _, d| d["mag"]["cal"] == "556").len();
    let mut added = 0;
    for _ in mags..7 {
        let it = inv.new_item("mag_m16_20", &json!({"fill":"M193","rounds":18}));
        inv.mag_push(it, "M196", 2.0);
        if inv.auto_store(root, it, None).is_none() {
            break;
        }
        added += 1;
    }
    if added > 0 {
        got.push(format!("{added} NEW MAGAZINES"));
    }
    if inv.slot(root, "secondary").is_none() {
        let law = inv.new_item("m72a2", &json!({}));
        if inv.slot_error(root, "secondary", law).is_empty() {
            inv.slot_in(root, "secondary", law);
            got.push("M72 LAW".into());
        }
    }
    for (id, want) in [("dressing_field", 2), ("cravat", 1), ("m18_green", 1)] {
        let have = inv.find_all(root, |_, o, _| o.data["id"] == id).len();
        for _ in have..want {
            let it = inv.new_item(id, &json!({}));
            if inv.auto_store(root, it, None).is_some() {
                got.push(items::item_def(id)["short"].as_str().unwrap().into());
            }
        }
    }
    got
}
