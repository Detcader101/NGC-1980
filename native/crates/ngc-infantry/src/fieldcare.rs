//! groundwar/fieldcare.js: treatment selection and the full squad casualty-care loop.
//! Stable CareId / ItemId arenas retain the source unit, job and inventory relationships.
use crate::{
    inventory::{Inventory, ItemId},
    items,
    medical::{Medical, REGIONS},
};
#[path = "fieldcare_rich.rs"]
mod rich;
pub use rich::{CareRich, MedicalRead, MedicalWrite, RichRead, RichWrite};
use serde_json::Value;
use std::sync::OnceLock;
pub fn constants() -> &'static Value {
    static D: OnceLock<Value> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("fieldcare.data.json")).unwrap())
}
#[derive(Clone, Debug)]
pub enum AidItem {
    Inventory(ItemId),
    Special(&'static str),
}
#[derive(Clone, Debug)]
pub struct Aid {
    pub item: AidItem,
    pub region: Option<String>,
    pub label: String,
    pub time: f64,
}
fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}
fn find_item(inv: &Inventory, root: ItemId, id: &str) -> Option<ItemId> {
    inv.find(root, |_, it, _| {
        it.data["id"] == id && it.data["_gone"] != true && it.data["uses"].as_f64().unwrap_or(1.0) > 0.0
    })
}
fn has(inv: &Inventory, roots: &[Option<ItemId>], id: &str) -> Option<ItemId> {
    roots.iter().flatten().find_map(|&r| find_item(inv, r, id))
}
fn option(m: &Medical, inv: &Inventory, item: AidItem, region: Option<&str>, by: &Value) -> Option<Aid> {
    let data = match item {
        AidItem::Inventory(it) => inv.snapshot(it),
        AidItem::Special(s) => s.into(),
    };
    let o = m.treat_options(&data, region, Some(by));
    if o["ok"] != true {
        return None;
    }
    Some(Aid {
        item,
        region: o["region"].as_str().or(region).map(str::to_owned),
        label: o["label"].as_str().unwrap().to_owned(),
        time: n(&o, "time"),
    })
}
/// First applicable treatment, respecting casualty-kit priority, anatomical urgency and 1980 dressing doctrine.
/// All roots share one inventory arena so an AidItem keeps the donor item's exact identity.
pub fn pick_aid(m: Option<&Medical>, inv: &Inventory, roots: &[Option<ItemId>], by: &Value) -> Option<Aid> {
    let m = m?;
    if m.state["dead"] == true || !m.state["action"].is_null() {
        return None;
    }
    let sum = m.summary();
    let mut regs: Vec<_> = REGIONS
        .into_iter()
        .filter(|r| {
            let s = &sum[r];
            (n(s, "bleedMlMin") > 0.0 && s["internal"] == false)
                || s["bleeds"].as_array().unwrap().iter().any(|b| b["dressed"] != true && b["ctl"] != "internal")
        })
        .collect();
    regs.sort_by(|a, b| (n(&sum[b], "bleedMlMin") - n(&sum[a], "bleedMlMin")).partial_cmp(&0.0).unwrap());
    for r in regs {
        let limb = r.starts_with("arm") || r.starts_with("leg");
        let lk = if r.starts_with("arm") { "arm" } else { "leg" };
        let light = sum[r]["bleed"] == "light";
        let dress_first =
            sum[r]["bleed"] == "heavy" && !sum[r]["bleeds"].as_array().unwrap().iter().any(|b| b["dressed"] == true);
        let mut cands = vec![];
        for (k, id) in
            constants()["BLEED_ITEMS"][if limb { "limb" } else { "trunk" }].as_array().unwrap().iter().enumerate()
        {
            let id = id.as_str().unwrap();
            for (vi, root) in roots.iter().enumerate() {
                let Some(root) = root else { continue };
                let tq = &items::item_def(id)["med"]["tq"];
                if !tq.is_null() && light {
                    continue;
                }
                let Some(it) = find_item(inv, *root, id) else { continue };
                let p = if !tq.is_null() {
                    n(&tq["p"], lk)
                } else {
                    (if dress_first { 1.5 } else { 0.25 }) - k as f64 * 0.01
                };
                cands.push((it, p - vi as f64 * 0.001));
            }
        }
        cands.sort_by(|a, b| (b.1 - a.1).partial_cmp(&0.0).unwrap());
        for (it, _) in cands {
            if let Some(aid) = option(m, inv, AidItem::Inventory(it), Some(r), by) {
                return Some(aid);
            }
        }
    }
    for r in ["legL", "legR", "armL", "armR"] {
        if sum[r]["tq"].as_array().unwrap().is_empty() || n(&sum[r], "bleedMlMin") < 20.0 {
            continue;
        }
        if let Some(aid) = option(m, inv, AidItem::Special("tightenTQ"), Some(r), by) {
            return Some(aid);
        }
        for id in ["tq_cat", "tq_strap", "cravat"] {
            if let Some(it) = has(inv, roots, id) {
                if let Some(aid) = option(m, inv, AidItem::Inventory(it), Some(r), by) {
                    return Some(aid);
                }
            }
        }
    }
    let cls = m.cls();
    for id in constants()["LATER"].as_array().unwrap() {
        let id = id.as_str().unwrap();
        if id == "iv_lr" && cls < 2 {
            continue;
        }
        if id == "morphine" && (cls >= 3 || m.pain() < 40.0 || n(&m.state, "opioid") > 8.0) {
            continue;
        }
        let Some(it) = has(inv, roots, id) else { continue };
        let rs: Vec<Option<&str>> = if matches!(id, "iv_lr" | "morphine" | "ammonia") {
            vec![None]
        } else if id.contains("splint") || id == "unit1_bag" {
            vec![Some("legL"), Some("legR"), Some("armL"), Some("armR"), Some("stomach"), Some("thorax")]
        } else {
            vec![Some("thorax")]
        };
        for r in rs {
            if let Some(aid) = option(m, inv, AidItem::Inventory(it), r, by) {
                return Some(aid);
            }
        }
    }
    None
}

pub use crate::fieldcare_loop::{CareBattle, CareHost, CareId, CareJob, CareSquad, CareUnit, CareWorld, FieldCare};
