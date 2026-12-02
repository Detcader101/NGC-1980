//! inventory.js. Stable arena handles preserve JS object identity, including detached items.
//! Slot insertion order is explicit: serde_json's map ordering must not choose traversal order.
use crate::items;
use ngc_core::{jsmath as m, jsutil::to_fixed_num};
use serde_json::{Value, json};
pub type ItemId = usize;
pub const EQUIP_ORDER: [&str; 8] = ["helmet", "vest", "belt", "pack", "primary", "secondary", "holster", "pockets"];
const SOLDIER_SLOTS: [&str; 8] = ["primary", "secondary", "holster", "helmet", "vest", "belt", "pack", "pockets"];
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Grid(usize),
    Slot(String),
}
#[derive(Clone, Debug)]
pub struct Parent {
    pub container: ItemId,
    pub place: Place,
}
#[derive(Clone, Debug)]
pub struct Item {
    pub data: Value,
    pub grids: Option<Vec<Vec<ItemId>>>,
    pub slots: Option<Vec<(String, Option<ItemId>)>>,
    pub parent: Option<Parent>,
}
#[derive(Clone, Debug)]
pub struct Inventory {
    pub items: Vec<Item>,
    pub allocation: u64,
}
impl Default for Inventory {
    fn default() -> Self {
        Self { items: Vec::new(), allocation: 1 }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Free {
    pub g: usize,
    pub x: f64,
    pub y: f64,
    pub r: f64,
}
#[derive(Clone, Debug)]
pub enum Stored {
    Merged(ItemId),
    Slot(String),
    Container(ItemId, Free),
}
#[derive(Clone, Debug)]
pub struct Reload {
    pub mag: ItemId,
    pub old: Option<ItemId>,
    pub dropped: Option<ItemId>,
}
impl Inventory {
    pub fn def(&self, it: ItemId) -> &Value {
        if self.items[it].data["id"] == "soldier" {
            soldier_def()
        } else {
            items::item_def(self.items[it].data["id"].as_str().unwrap())
        }
    }
    pub fn num(&self, it: ItemId, k: &str) -> f64 {
        self.items[it].data[k].as_f64().unwrap_or(0.0)
    }
    pub fn set(&mut self, it: ItemId, k: &str, v: impl Into<Value>) {
        self.items[it].data[k] = v.into();
    }
    pub fn new_item(&mut self, id: &str, o: &Value) -> ItemId {
        let d = if id == "soldier" { soldier_def() } else { items::item_def(id) };
        let mut data = json!({"uid":self.allocation,"id":id,"x":0,"y":0,"r":0});
        self.allocation += 1;
        if num(d, "stack", 1.0) > 1.0 {
            data["n"] = m::min(num(d, "stack", 1.0), num(o, "n", num(d, "stack", 1.0))).into();
        }
        if !d["mag"].is_null() {
            data["ammo"] = json!([]);
        }
        if !d["box"].is_null() {
            data["ammo"] = json!([[d["box"]["round"], num(o, "n", num(&d["box"], "n", 0.0))]]);
        }
        if !d["water"].is_null() {
            data["water"] = num(o, "water", num(d, "water", 0.0)).into();
        }
        if num(&d["med"], "uses", 0.0) > 1.0 {
            data["uses"] = d["med"]["uses"].clone();
        }
        if !d["armour"].is_null() {
            data["dur"] = d["armour"]["durMax"].clone();
        }
        if d["loaded"] == true {
            data["loaded"] = true.into();
        }
        let grids = d["grids"].as_array().map(|g| vec![vec![]; g.len()]);
        let slots = slot_keys(id).map(|keys| keys.into_iter().map(|k| (k, None)).collect());
        let it = self.items.len();
        self.items.push(Item { data, grids, slots, parent: None });
        if let Some(fill) = o["fill"].as_str() {
            self.mag_push(it, fill, num(o, "rounds", num(&d["mag"], "cap", 0.0)));
        }
        it
    }
    pub fn new_soldier(&mut self) -> ItemId {
        let s = self.new_item("soldier", &json!({}));
        let p = self.new_item("pockets", &json!({}));
        self.slot_in(s, "pockets", p);
        self.set(s, "quick", json!([null, null, null, null, null, null, null, null, null, null]));
        s
    }
    pub fn slot(&self, c: ItemId, s: &str) -> Option<ItemId> {
        self.items[c].slots.as_ref()?.iter().find(|(k, _)| k == s)?.1
    }
    pub fn dims(&self, it: ItemId) -> (f64, f64) {
        let d = self.def(it);
        if self.num(it, "r") != 0.0 {
            (num(d, "h", 0.0), num(d, "w", 0.0))
        } else {
            (num(d, "w", 0.0), num(d, "h", 0.0))
        }
    }
    pub fn is_within(&self, a: ItemId, b: ItemId) -> bool {
        let mut p = Some(a);
        while let Some(i) = p {
            if i == b {
                return true;
            }
            p = self.items[i].parent.as_ref().map(|p| p.container);
        }
        false
    }
    pub fn root_of(&self, it: ItemId) -> ItemId {
        let mut p = it;
        while let Some(par) = &self.items[p].parent {
            p = par.container;
        }
        p
    }
    fn accepts(&self, spec: &Value, it: ItemId) -> bool {
        let d = self.def(it);
        if spec["deny"].as_array().is_some_and(|a| a.iter().any(|t| items::has_tag(d, t.as_str().unwrap()))) {
            return false;
        }
        !spec["accept"]
            .as_array()
            .is_some_and(|a| !a.is_empty() && !a.iter().any(|t| items::has_tag(d, t.as_str().unwrap())))
    }
    pub fn place_error(&self, c: ItemId, g: usize, it: ItemId, x: f64, y: f64, r: f64) -> &'static str {
        let gd = &self.def(c)["grids"][g];
        if gd.is_null() {
            return "NO GRID";
        }
        let d = self.def(it);
        if d["static"] == true {
            return "TOO BIG";
        }
        if d["fixed"] == true {
            return "FIXED";
        }
        if self.is_within(c, it) {
            return "INSIDE ITSELF";
        }
        if !self.accepts(gd, it) {
            return "DOESN'T FIT HERE";
        }
        let (w, h) = if r != 0.0 { (num(d, "h", 0.0), num(d, "w", 0.0)) } else { (num(d, "w", 0.0), num(d, "h", 0.0)) };
        if x < 0.0 || y < 0.0 || x + w > num(gd, "w", 0.0) || y + h > num(gd, "h", 0.0) {
            return "NO ROOM";
        }
        for &o in &self.items[c].grids.as_ref().unwrap()[g] {
            if o == it {
                continue;
            }
            let (ow, oh) = self.dims(o);
            let ox = self.num(o, "x");
            let oy = self.num(o, "y");
            if x < ox + ow && ox < x + w && y < oy + oh && oy < y + h {
                return "NO ROOM";
            }
        }
        ""
    }
    pub fn slot_error(&self, c: ItemId, s: &str, it: ItemId) -> &'static str {
        let spec = &self.def(c)["slots"][s];
        if spec.is_null() {
            return "NO SLOT";
        }
        if self.slot(c, s).is_some_and(|i| i != it) {
            return "OCCUPIED";
        }
        if self.is_within(c, it) {
            return "INSIDE ITSELF";
        }
        if spec["fixed"] == true && self.slot(c, s).is_some() {
            return "FIXED";
        }
        if self.accepts(spec, it) { "" } else { "WRONG ITEM" }
    }
    pub fn item_at(&self, c: ItemId, g: usize, x: f64, y: f64) -> Option<ItemId> {
        self.items[c].grids.as_ref()?[g].iter().copied().find(|&o| {
            let (w, h) = self.dims(o);
            x >= self.num(o, "x") && x < self.num(o, "x") + w && y >= self.num(o, "y") && y < self.num(o, "y") + h
        })
    }
    pub fn detach(&mut self, it: ItemId) -> ItemId {
        if let Some(p) = self.items[it].parent.take() {
            match p.place {
                Place::Slot(s) => {
                    self.items[p.container].slots.as_mut().unwrap().iter_mut().find(|(k, _)| *k == s).unwrap().1 = None;
                }
                Place::Grid(g) => {
                    let a = &mut self.items[p.container].grids.as_mut().unwrap()[g];
                    if let Some(i) = a.iter().position(|&i| i == it) {
                        a.remove(i);
                    }
                }
            }
        }
        it
    }
    pub fn place_in(&mut self, c: ItemId, g: usize, it: ItemId, x: f64, y: f64, r: f64) -> &'static str {
        let e = self.place_error(c, g, it, x, y, r);
        if !e.is_empty() {
            return e;
        }
        self.detach(it);
        self.set(it, "x", x);
        self.set(it, "y", y);
        self.set(it, "r", if r != 0.0 { 1 } else { 0 });
        self.items[c].grids.as_mut().unwrap()[g].push(it);
        self.items[it].parent = Some(Parent { container: c, place: Place::Grid(g) });
        ""
    }
    pub fn slot_in(&mut self, c: ItemId, s: &str, it: ItemId) -> &'static str {
        let e = self.slot_error(c, s, it);
        if !e.is_empty() {
            return e;
        }
        self.detach(it);
        for k in ["x", "y", "r"] {
            self.set(it, k, 0);
        }
        self.items[c].slots.as_mut().unwrap().iter_mut().find(|(k, _)| k == s).unwrap().1 = Some(it);
        self.items[it].parent = Some(Parent { container: c, place: Place::Slot(s.into()) });
        ""
    }
    pub fn find_free(&self, c: ItemId, it: ItemId, rotate: bool, grids: Option<&[usize]>) -> Option<Free> {
        let gs = self.items[c].grids.as_ref()?;
        let indices = grids.map(|g| g.to_vec()).unwrap_or_else(|| (0..gs.len()).collect());
        for g in indices {
            let gd = &self.def(c)["grids"][g];
            if !self.accepts(gd, it) {
                continue;
            }
            let r = self.num(it, "r");
            let rs = if rotate && self.def(it)["w"] != self.def(it)["h"] { vec![r, 1.0 - r] } else { vec![r] };
            for r in rs {
                for y in 0..num(gd, "h", 0.0) as usize {
                    for x in 0..num(gd, "w", 0.0) as usize {
                        if self.place_error(c, g, it, x as f64, y as f64, r).is_empty() {
                            return Some(Free { g, x: x as f64, y: y as f64, r });
                        }
                    }
                }
            }
        }
        None
    }
    pub fn walk(&self, root: ItemId) -> Vec<ItemId> {
        let mut out = vec![];
        if let Some(s) = &self.items[root].slots {
            for (_, it) in s {
                if let Some(it) = it {
                    out.push(*it);
                    out.extend(self.walk(*it));
                }
            }
        }
        if let Some(gs) = &self.items[root].grids {
            for g in gs {
                for &it in g {
                    out.push(it);
                    out.extend(self.walk(it));
                }
            }
        }
        out
    }
    pub fn containers(&self, root: ItemId) -> Vec<ItemId> {
        let mut out = vec![];
        if self.items[root].grids.is_some() {
            out.push(root)
        }
        if let Some(s) = &self.items[root].slots {
            let keys: Vec<&str> = if self.items[root].data["id"] == "soldier" {
                EQUIP_ORDER.to_vec()
            } else {
                s.iter().map(|(k, _)| k.as_str()).collect()
            };
            for k in keys {
                if let Some(it) = self.slot(root, k) {
                    if (self.items[it].grids.is_some() || self.items[it].slots.is_some())
                        && self.def(it)["weapon"].is_null()
                    {
                        out.extend(self.containers(it));
                    }
                }
            }
        }
        if let Some(gs) = &self.items[root].grids {
            for g in gs {
                for &it in g {
                    if self.items[it].grids.is_some() {
                        out.extend(self.containers(it));
                    }
                }
            }
        }
        out
    }
    pub fn auto_store(&mut self, root: ItemId, it: ItemId, exclude: Option<ItemId>) -> Option<Stored> {
        let d = self.def(it).clone();
        if num(&d, "stack", 1.0) > 1.0 {
            for o in self.walk(root) {
                if o != it
                    && self.items[o].data["id"] == self.items[it].data["id"]
                    && num(&self.items[o].data, "n", 1.0) < num(&d, "stack", 1.0)
                    && !exclude.is_some_and(|e| self.is_within(o, e))
                {
                    self.merge(it, o);
                    if self.num(it, "n") == 0.0 {
                        self.detach(it);
                        return Some(Stored::Merged(o));
                    }
                }
            }
        }
        if self.items[root].slots.is_some() {
            for k in EQUIP_ORDER {
                if self.slot(root, k).is_none()
                    && self.slot_error(root, k, it).is_empty()
                    && !(k == "secondary"
                        && self.slot(root, "primary").is_none()
                        && self.slot_error(root, "primary", it).is_empty())
                {
                    self.slot_in(root, k, it);
                    return Some(Stored::Slot(k.into()));
                }
            }
        }
        let pref: &[&str] = match d["cat"].as_str() {
            Some("mag" | "grenade") => &["pouch", "vest", "pockets", "belt", "pack"],
            Some("med") => &["pouch", "vest", "pockets", "pack"],
            _ => &["pockets", "vest", "pouch", "pack"],
        };
        let mut cs: Vec<_> = self
            .containers(root)
            .into_iter()
            .filter(|&c| !self.is_within(c, it) && !exclude.is_some_and(|e| self.is_within(c, e)))
            .collect();
        cs.sort_by_key(|&c| pref.iter().position(|t| items::has_tag(self.def(c), t)).unwrap_or(9));
        for c in cs {
            if let Some(f) = self.find_free(c, it, true, None) {
                self.place_in(c, f.g, it, f.x, f.y, f.r);
                return Some(Stored::Container(c, f));
            }
        }
        None
    }
    pub fn prune(&mut self, root: ItemId) {
        for o in self.walk(root) {
            if self.items[o].data["_gone"] == true || self.items[o].data["n"].as_f64() == Some(0.0) {
                self.detach(o);
            }
        }
    }
    pub fn can_merge(&self, a: ItemId, b: ItemId) -> bool {
        a != b
            && self.items[a].data["id"] == self.items[b].data["id"]
            && num(self.def(a), "stack", 1.0) > 1.0
            && num(&self.items[b].data, "n", 1.0) < num(self.def(b), "stack", 1.0)
    }
    pub fn merge(&mut self, a: ItemId, b: ItemId) -> f64 {
        if !self.can_merge(a, b) {
            return num(&self.items[a].data, "n", 1.0);
        }
        let k = m::min(self.num(a, "n"), num(self.def(b), "stack", 1.0) - self.num(b, "n"));
        self.set(b, "n", self.num(b, "n") + k);
        self.set(a, "n", self.num(a, "n") - k);
        if self.num(a, "n") <= 0.0 {
            self.set(a, "n", 0);
            self.detach(a);
        }
        self.num(a, "n")
    }
    pub fn split(&mut self, it: ItemId, n: f64) -> Option<ItemId> {
        if self.num(it, "n") <= 1.0 || n <= 0.0 || n >= self.num(it, "n") {
            return None;
        }
        self.set(it, "n", self.num(it, "n") - n);
        let id = self.items[it].data["id"].as_str().unwrap().to_owned();
        let o = self.new_item(&id, &json!({"n":n}));
        self.set(o, "n", n);
        Some(o)
    }
    pub fn mag_count(&self, it: ItemId) -> f64 {
        self.items[it].data["ammo"]
            .as_array()
            .map(|a| a.iter().fold(0.0, |s, v| s + v[1].as_f64().unwrap()))
            .unwrap_or(0.0)
    }
    pub fn mag_cap(&self, it: ItemId) -> f64 {
        num(&self.def(it)["mag"], "cap", f64::INFINITY)
    }
    pub fn mag_top(&self, it: ItemId) -> Option<&str> {
        self.items[it].data["ammo"].as_array()?.last()?[0].as_str()
    }
    pub fn mag_push(&mut self, it: ItemId, round: &str, n: f64) -> f64 {
        let n = m::min(n, self.mag_cap(it) - self.mag_count(it));
        if n <= 0.0 {
            return 0.0;
        }
        let a = self.items[it].data["ammo"].as_array_mut().expect("mag ammo");
        if let Some(top) = a.last_mut().filter(|t| t[0] == round) {
            top[1] = (top[1].as_f64().unwrap() + n).into();
        } else {
            a.push(json!([round, n]));
        }
        n
    }
    pub fn mag_pop(&mut self, it: ItemId) -> Option<String> {
        let a = self.items[it].data["ammo"].as_array_mut()?;
        let top = a.last_mut()?;
        let r = top[0].as_str().unwrap().to_owned();
        let n = top[1].as_f64().unwrap() - 1.0;
        top[1] = n.into();
        if n <= 0.0 {
            a.pop();
        }
        Some(r)
    }
    pub fn load_mag(&mut self, mag: ItemId, src: ItemId, n: f64) -> Value {
        let md = self.def(mag)["mag"].clone();
        let sd = self.def(src).clone();
        if md.is_null() {
            return json!({"loaded":0,"seconds":0,"error":"NOT A MAGAZINE"});
        }
        let n = m::min(n, num(&md, "cap", 0.0) - self.mag_count(mag));
        let mut loaded = 0.0;
        if let Some(r) = sd["round"].as_str() {
            if items::catalogue()["ROUNDS"][r]["cal"] != md["cal"] {
                return json!({"loaded":0,"seconds":0,"error":"WRONG CALIBRE"});
            }
            let k = m::min(n, self.num(src, "n"));
            self.mag_push(mag, r, k);
            self.set(src, "n", self.num(src, "n") - k);
            if self.num(src, "n") <= 0.0 {
                self.detach(src);
            }
            return json!({"loaded":k,"seconds":k*num(&md,"loadS",0.0)});
        }
        if self.items[src].data["ammo"].is_array() {
            while loaded < n {
                let Some(r) = self.mag_top(src).map(str::to_owned) else { break };
                if items::catalogue()["ROUNDS"][&r]["cal"] != md["cal"] {
                    return json!({"loaded":loaded,"seconds":loaded*num(&md,"loadS",0.0),"error":if loaded!=0.0{""}else{"WRONG CALIBRE"}});
                }
                self.mag_pop(src);
                self.mag_push(mag, &r, 1.0);
                loaded += 1.0;
            }
            return json!({"loaded":loaded,"seconds":loaded*if num(&sd["box"],"clip",0.0)!=0.0{num(&sd["box"],"loadS",0.0)}else{num(&md,"loadS",0.0)}});
        }
        json!({"loaded":0,"seconds":0,"error":"NO AMMO"})
    }
    pub fn unload_mag(&mut self, mag: ItemId) -> (Vec<ItemId>, f64) {
        let mut out: Vec<ItemId> = vec![];
        let mut secs = 0.0;
        while self.mag_count(mag) != 0.0 {
            let r = self.mag_pop(mag).unwrap();
            secs += num(&self.def(mag)["mag"], "unloadS", 0.3);
            let Some(id) = item_keys().into_iter().find(|&k| items::item_def(k)["round"] == r) else { continue };
            let s = out
                .iter()
                .copied()
                .find(|&o| self.items[o].data["id"] == id && self.num(o, "n") < num(items::item_def(id), "stack", 1.0));
            let s = s.unwrap_or_else(|| {
                let o = self.new_item(id, &json!({"n":1}));
                self.set(o, "n", 0);
                out.push(o);
                o
            });
            self.set(s, "n", self.num(s, "n") + 1.0);
        }
        (out, secs)
    }
    pub fn count_rounds(&self, root: ItemId, cal: &str) -> f64 {
        let mut n = 0.0;
        for o in self.walk(root) {
            let d = self.def(o);
            if let Some(r) = d["round"].as_str() {
                if items::catalogue()["ROUNDS"][r]["cal"] == cal {
                    n += self.num(o, "n");
                }
            } else if self.items[o].data["ammo"].is_array()
                && (d["mag"]["cal"] == cal
                    || d["box"]["round"].as_str().is_some_and(|r| items::catalogue()["ROUNDS"][r]["cal"] == cal))
            {
                n += self.mag_count(o);
            }
        }
        n
    }
    pub fn best_mag(&self, root: ItemId, weapon: ItemId) -> Option<ItemId> {
        let spec = &self.def(weapon)["slots"]["mag"];
        if spec.is_null() {
            return None;
        }
        let mut best = None;
        for o in self.walk(root) {
            if self.is_within(o, weapon) || self.def(o)["mag"].is_null() || !self.accepts(spec, o) {
                continue;
            }
            if best.is_none_or(|b| self.mag_count(o) > self.mag_count(b)) {
                best = Some(o)
            }
        }
        best.filter(|&b| self.mag_count(b) > 0.0)
    }
    pub fn reload(&mut self, root: ItemId, weapon: ItemId) -> Option<Reload> {
        let mag = self.best_mag(root, weapon)?;
        let pp = self.items[mag].parent.clone().unwrap();
        let old = self.slot(weapon, "mag");
        self.detach(mag);
        if let Some(old) = old {
            self.detach(old);
        }
        self.slot_in(weapon, "mag", mag);
        let mut dropped = None;
        if let Some(old) = old {
            let (x, y, r) = (self.num(mag, "x"), self.num(mag, "y"), self.num(mag, "r"));
            if let Place::Grid(g) = pp.place {
                if self.place_error(pp.container, g, old, x, y, r).is_empty() {
                    self.place_in(pp.container, g, old, x, y, r);
                } else if self.auto_store(root, old, None).is_none() {
                    dropped = Some(old)
                }
            } else if self.auto_store(root, old, None).is_none() {
                dropped = Some(old)
            }
        }
        Some(Reload { mag, old, dropped })
    }
    pub fn weight(&self, it: ItemId) -> f64 {
        let d = self.def(it);
        let mut kg =
            num(d, "kg", 0.0) * if num(d, "stack", 1.0) > 1.0 { num(&self.items[it].data, "n", 1.0) } else { 1.0 };
        if let Some(a) = self.items[it].data["ammo"].as_array() {
            for s in a {
                kg += s[1].as_f64().unwrap() * num(&items::catalogue()["ROUNDS"][s[0].as_str().unwrap()], "cartG", 0.0)
                    / 1000.0;
            }
        }
        if self.num(it, "water") != 0.0 {
            kg += self.num(it, "water") / 1000.0;
        }
        if let Some(s) = &self.items[it].slots {
            for (_, o) in s {
                if let Some(o) = o {
                    kg += self.weight(*o);
                }
            }
        }
        if let Some(gs) = &self.items[it].grids {
            for g in gs {
                for &o in g {
                    kg += self.weight(o);
                }
            }
        }
        kg
    }
    pub fn armour(&self, root: ItemId) -> Vec<ItemId> {
        ["helmet", "vest"]
            .iter()
            .filter_map(|s| self.slot(root, s))
            .filter(|&o| !self.def(o)["armour"].is_null())
            .collect()
    }
    pub fn bind_quick(&mut self, root: ItemId, k: usize, it: Option<ItemId>) {
        let uid = it.map(|i| self.items[i].data["uid"].clone()).unwrap_or(Value::Null);
        if self.items[root].data["quick"].is_null() {
            self.set(root, "quick", json!([null, null, null, null, null, null, null, null, null, null]));
        }
        let a = self.items[root].data["quick"].as_array_mut().unwrap();
        if a.len() <= k {
            a.resize(k + 1, Value::Null);
        }
        a[k] = uid;
    }
    pub fn quick(&self, root: ItemId, k: usize) -> Option<ItemId> {
        let uid = self.items[root].data["quick"].as_array()?.get(k)?;
        if uid.is_null() {
            return None;
        }
        self.walk(root).into_iter().find(|&o| self.items[o].data["uid"] == *uid)
    }
    pub fn hide_contents(&mut self, c: ItemId) {
        for o in self.walk(c) {
            self.set(o, "unseen", true);
        }
        self.set(c, "searched", false);
    }
    pub fn search_step(&mut self, c: ItemId, dt: f64) -> usize {
        let mut hidden: Vec<_> = self.walk(c).into_iter().filter(|&o| self.items[o].data["unseen"] == true).collect();
        if hidden.is_empty() {
            self.set(c, "searched", true);
            return 0;
        }
        self.set(c, "_st", self.num(c, "_st") + dt);
        let per = num(self.def(c), "searchS", 0.7);
        hidden.sort_by(|&a, &b| {
            let depth = |i: ItemId| if self.items[i].parent.as_ref().unwrap().container == c { 0.0 } else { 1.0 };
            let mut d = depth(a) - depth(b);
            if d == 0.0 {
                d = self.num(a, "y") - self.num(b, "y");
            }
            if d == 0.0 {
                d = self.num(a, "x") - self.num(b, "x");
            }
            d.partial_cmp(&0.0).unwrap()
        });
        while self.num(c, "_st") >= per && !hidden.is_empty() {
            self.set(c, "_st", self.num(c, "_st") - per);
            let o = hidden.remove(0);
            self.set(o, "unseen", false);
        }
        if hidden.is_empty() {
            self.set(c, "searched", true);
        }
        hidden.len()
    }
    pub fn snapshot(&self, it: ItemId) -> Value {
        let mut v = self.items[it].data.clone();
        if let Some(gs) = &self.items[it].grids {
            v["grids"] =
                Value::Array(gs.iter().map(|g| Value::Array(g.iter().map(|&o| self.snapshot(o)).collect())).collect());
        }
        if let Some(ss) = &self.items[it].slots {
            v["slots"] = Value::Object(
                ss.iter().map(|(k, o)| (k.clone(), o.map(|o| self.snapshot(o)).unwrap_or(Value::Null))).collect(),
            );
        }
        v
    }
    pub fn restore(&mut self, v: &Value) -> ItemId {
        let mut data = v.clone();
        let obj = data.as_object_mut().unwrap();
        let gs = obj.remove("grids");
        let ss = obj.remove("slots");
        let it = self.items.len();
        self.items.push(Item {
            data,
            grids: gs.as_ref().map(|a| vec![vec![]; a.as_array().unwrap().len()]),
            slots: None,
            parent: None,
        });
        self.allocation = self.allocation.max(v["uid"].as_u64().unwrap() + 1);
        if let Some(ss) = ss {
            let keys = slot_keys(v["id"].as_str().unwrap())
                .unwrap_or_else(|| ss.as_object().unwrap().keys().cloned().collect());
            let mut slots = vec![];
            for k in keys {
                let o = if ss[&k].is_null() {
                    None
                } else {
                    let o = self.restore(&ss[&k]);
                    self.items[o].parent = Some(Parent { container: it, place: Place::Slot(k.clone()) });
                    Some(o)
                };
                slots.push((k, o));
            }
            self.items[it].slots = Some(slots);
        }
        if let Some(gs) = gs {
            for (g, a) in gs.as_array().unwrap().iter().enumerate() {
                for o in a.as_array().unwrap() {
                    let o = self.restore(o);
                    self.items[o].parent = Some(Parent { container: it, place: Place::Grid(g) });
                    self.items[it].grids.as_mut().unwrap()[g].push(o);
                }
            }
        }
        it
    }
}
fn num(v: &Value, k: &str, default: f64) -> f64 {
    v[k].as_f64().unwrap_or(default)
}
fn soldier_def() -> &'static Value {
    use std::sync::OnceLock;
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(||json!({"id":"soldier","name":"SOLDIER","cat":"root","tags":[],"w":1,"h":1,"kg":0,"stack":1,"slots":{"primary":{"accept":["long"],"label":"PRIMARY"},"secondary":{"accept":["long","launcher"],"label":"SLUNG / BACK"},"holster":{"accept":["pistol"],"label":"HOLSTER"},"helmet":{"accept":["helmet"],"label":"HELMET"},"vest":{"accept":["vest"],"label":"BODY ARMOUR"},"belt":{"accept":["belt"],"label":"LC-2 BELT"},"pack":{"accept":["pack"],"label":"PACK"},"pockets":{"accept":["pockets"],"label":"POCKETS","fixed":true}}}))
}
fn inventory_data() -> &'static Value {
    use std::sync::OnceLock;
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("inventory.data.json")).unwrap())
}
fn slot_keys(id: &str) -> Option<Vec<String>> {
    if id == "soldier" {
        return Some(SOLDIER_SLOTS.iter().map(|s| s.to_string()).collect());
    }
    inventory_data()["slot_order"][id].as_array().map(|a| a.iter().map(|s| s.as_str().unwrap().to_owned()).collect())
}
fn item_keys() -> Vec<&'static str> {
    inventory_data()["item_order"].as_array().unwrap().iter().map(|s| s.as_str().unwrap()).collect()
}
pub fn pandolf_watts(w: f64, l: f64, v: f64, g: f64, eta: f64) -> f64 {
    1.5 * w + 2.0 * (w + l) * m::pow(l / w, 2.0) + eta * (w + l) * (1.5 * v * v + 0.35 * v * g)
}
pub fn encumbrance(kg: f64, body_kg: f64) -> Value {
    let f = kg / body_kg;
    let state = if f < 0.2 {
        "LIGHT"
    } else if f < 0.33 {
        "FIGHTING LOAD"
    } else if f < 0.47 {
        "APPROACH LOAD"
    } else if f < 0.8 {
        "OVERLOADED"
    } else if f < 1.33 {
        "CRITICAL"
    } else {
        "IMMOBILE"
    };
    let smooth = |a, b| {
        let t = m::min(1.0, m::max(0.0, (f - a) / (b - a)));
        t * t * (3.0 - 2.0 * t)
    };
    json!({"kg":to_fixed_num(kg,2),"frac":to_fixed_num(f,3),"state":state,"walkMul":to_fixed_num(1.0-0.35*smooth(0.3,1.0),3),"sprintMul":to_fixed_num(1.0-0.45*smooth(0.2,0.8),3),"canSprint":f<0.8,"canJump":f<0.6,"immobile":f>=1.33,"staminaDrainMul":to_fixed_num(1.0+1.6*f,3),"staminaRegenMul":to_fixed_num(1.0-0.35*smooth(0.3,0.8),3)})
}
impl Inventory {
    fn put(&mut self, root: ItemId, id: &str, o: &Value) -> ItemId {
        let it = self.new_item(id, o);
        assert!(self.auto_store(root, it, None).is_some(), "loadout: no room for {id}");
        it
    }
    fn make_slot(&mut self, c: ItemId, s: &str, id: &str, o: &Value) -> ItemId {
        let it = self.new_item(id, o);
        self.slot_in(c, s, it);
        it
    }
    fn make_grid(&mut self, c: ItemId, g: usize, id: &str, x: f64, y: f64) -> ItemId {
        let it = self.new_item(id, &json!({}));
        self.place_in(c, g, it, x, y, 0.0);
        it
    }
    pub fn loadout(&mut self, name: &str) -> ItemId {
        let s = self.new_soldier();
        let empty = json!({});
        self.make_slot(s, "helmet", "m1_helmet", &empty);
        self.make_slot(s, "vest", "m69_vest", &empty);
        let b = self.make_slot(s, "belt", "lc2_belt", &empty);
        for (k, id) in [
            ("ammoL", "pouch_ammo"),
            ("ammoR", "pouch_ammo"),
            ("aid", "pouch_aid"),
            ("canteenL", "pouch_canteen"),
            ("canteenR", "pouch_canteen"),
            ("etool", "pouch_etool"),
        ] {
            self.make_slot(b, k, id, &empty);
        }
        self.make_slot(b, "bayonet", "bayonet_m7", &empty);
        for k in ["canteenL", "canteenR"] {
            let c = self.slot(b, k).unwrap();
            self.make_grid(c, 0, "canteen_1qt", 0.0, 0.0);
        }
        let c = self.slot(b, "canteenL").unwrap();
        let it = self.new_item("tablets_iodine", &json!({"n":20}));
        self.place_in(c, 1, it, 0.0, 0.0, 0.0);
        self.make_grid(self.slot(b, "aid").unwrap(), 0, "dressing_field", 0.0, 0.0);
        self.make_grid(self.slot(b, "etool").unwrap(), 0, "etool", 0.0, 0.0);
        let rifle = self.make_slot(
            s,
            "primary",
            match name {
                "grenadier" => "m16a1_m203",
                "mg" => "m60",
                _ => "m16a1",
            },
            &empty,
        );
        let pk = self.make_slot(s, "pack", "alice_medium", &empty);
        if name == "mg" {
            self.make_slot(rifle, "mag", "belt_m60_100", &json!({"fill":"M80","rounds":100}));
            let w = self.make_slot(s, "holster", "m1911a1", &empty);
            self.make_slot(w, "mag", "mag_45", &json!({"fill":"M1911","rounds":7}));
            for _ in 0..2 {
                self.put(s, "mag_45", &json!({"fill":"M1911","rounds":7}));
            }
            for i in 0..2 {
                let it = self.new_item("belt_m60_100", &json!({"fill":"M80","rounds":100}));
                self.place_in(pk, 0, it, (i * 2) as f64, 0.0, 0.0);
            }
            self.put(s, "m67", &empty);
        } else {
            self.make_slot(rifle, "mag", "mag_m16_20", &json!({"fill":"M193","rounds":20}));
            for k in ["ammoL", "ammoR"] {
                for g in 0..3 {
                    let it = self.new_item("mag_m16_20", &json!({"fill":"M193","rounds":20}));
                    self.place_in(self.slot(b, k).unwrap(), g, it, 0.0, 0.0, 0.0);
                }
            }
            for k in ["ammoL", "ammoR"] {
                self.make_grid(self.slot(b, k).unwrap(), 3, "m67", 0.0, 0.0);
            }
        }
        if name != "grenadier" {
            self.put(s, "m18_green", &empty);
        }
        if name == "grenadier" {
            self.make_slot(rifle, "gl", "r40_m406", &empty);
            for _ in 0..6 {
                self.put(s, "r40_m406", &empty);
            }
        }
        if name == "corpsman" {
            let w = self.make_slot(s, "holster", "m1911a1", &empty);
            self.make_slot(w, "mag", "mag_45", &json!({"fill":"M1911","rounds":7}));
            let bag = self.new_item("unit1_bag", &empty);
            assert!(self.place_in(pk, 0, bag, 0.0, 0.0, 0.0).is_empty());
            for id in [
                "dressing_battle",
                "dressing_battle",
                "dressing_field",
                "dressing_field",
                "cravat",
                "cravat",
                "tq_strap",
                "morphine",
                "morphine",
                "ammonia",
                "needle_14g",
                "apc",
            ] {
                let it = self.new_item(id, &empty);
                if let Some(f) = self.find_free(bag, it, true, None) {
                    self.place_in(bag, f.g, it, f.x, f.y, f.r);
                }
            }
            for x in [3.0, 4.0] {
                let it = self.new_item("iv_lr", &empty);
                assert!(self.place_in(pk, 0, it, x, 0.0, 0.0).is_empty());
            }
            let it = self.new_item("splint_wire", &empty);
            assert!(self.place_in(pk, 0, it, 3.0, 2.0, 0.0).is_empty());
        }
        self.put(s, "p38", &empty);
        if name != "corpsman" {
            self.put(s, "cravat", &empty);
        }
        self.make_grid(pk, 0, "poncho", 0.0, 4.0);
        self.make_grid(pk, 0, "poncho_liner", 2.0, 4.0);
        self.make_grid(pk, 1, "mci", 0.0, 0.0);
        self.make_grid(pk, 3, "mci", 0.0, 0.0);
        if name == "rifleman" {
            self.make_grid(pk, 2, "bando_m193", 0.0, 0.0);
            self.make_slot(s, "secondary", "m72a2", &empty);
        }
        self.put(s, "m18_green", &empty);
        s
    }
    pub fn loadout_rw(&mut self, mut rng: impl FnMut() -> f64) -> ItemId {
        let s = self.new_soldier();
        let e = json!({});
        self.make_slot(s, "helmet", "ech_helmet", &e);
        let v = self.make_slot(s, "vest", "plate_carrier_rw", &e);
        let w = self.make_slot(s, "primary", "m4a1_rw", &e);
        self.make_slot(w, "mag", "mag_pmag", &json!({"fill":"M855A1","rounds":30}));
        for g in 0..3 {
            let it = self.new_item("mag_pmag", &json!({"fill":"M855A1","rounds":(10.0+rng()*21.0).floor()}));
            self.place_in(v, g, it, 0.0, 0.0, 0.0);
        }
        for id in ["tq_cat", "quikclot", "chest_seal", "dressing_field"] {
            let it = self.new_item(id, &e);
            if let Some(f) = self.find_free(v, it, true, Some(&[4])) {
                self.place_in(v, f.g, it, f.x, f.y, f.r);
            }
        }
        for (id, p) in [("rw_mender", 0.25), ("rw_core", 0.5), ("mre_seized", 0.6)] {
            if rng() < p {
                self.put(s, id, &e);
            }
        }
        s
    }
}
impl Inventory {
    pub fn fill_crate(&mut self, id: &str, mut rng: impl FnMut() -> f64, hidden: bool) -> ItemId {
        let c = self.new_item(id, &json!({}));
        if let Some(rows) = inventory_data()["loot"][id].as_array() {
            for row in rows {
                let id = row[0].as_str().unwrap();
                let max = row[1].as_u64().unwrap();
                let p = row[2].as_f64().unwrap();
                for _ in 0..max {
                    if rng() < p {
                        let o = if id == "mag_m16_20" || id == "mag_pmag" {
                            json!({"fill":if id=="mag_pmag"{"M855A1"}else{"M193"},"rounds":(rng()*21.0).floor()})
                        } else {
                            json!({})
                        };
                        let it = self.new_item(id, &o);
                        if let Some(f) = self.find_free(c, it, true, None) {
                            self.place_in(c, f.g, it, f.x, f.y, f.r);
                        }
                    }
                }
            }
        }
        if hidden {
            self.hide_contents(c);
        }
        c
    }
}
impl Inventory {
    pub fn can_place(&self, c: ItemId, g: usize, it: ItemId, x: f64, y: f64, r: f64) -> bool {
        self.place_error(c, g, it, x, y, r).is_empty()
    }
    pub fn parent_of(&self, it: ItemId) -> Option<&Parent> {
        self.items[it].parent.as_ref()
    }
    pub fn find(&self, root: ItemId, mut pred: impl FnMut(ItemId, &Item, &Value) -> bool) -> Option<ItemId> {
        self.walk(root).into_iter().find(|&o| pred(o, &self.items[o], self.def(o)))
    }
    pub fn find_all(&self, root: ItemId, mut pred: impl FnMut(ItemId, &Item, &Value) -> bool) -> Vec<ItemId> {
        self.walk(root).into_iter().filter(|&o| pred(o, &self.items[o], self.def(o))).collect()
    }
    pub fn has_item(&self, root: ItemId, tag_or_id: &str) -> bool {
        self.find(root, |_, _, d| items::has_tag(d, tag_or_id)).is_some()
    }
    pub fn weapon_mag(&self, weapon: ItemId) -> Option<ItemId> {
        self.slot(weapon, "mag")
    }
    pub fn total_weight(&self, root: ItemId) -> f64 {
        self.weight(root)
    }
    pub fn serialize(&self, root: ItemId) -> String {
        serde_json::to_string(&self.snapshot(root)).expect("finite inventory data")
    }
    /// Rebuilds parent links while loading; allocator advances beyond every restored uid as in JS relink.
    pub fn deserialize(&mut self, s: &str) -> Result<ItemId, serde_json::Error> {
        let v = serde_json::from_str(s)?;
        Ok(self.restore(&v))
    }
}
