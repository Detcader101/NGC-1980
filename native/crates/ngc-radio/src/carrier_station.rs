//! commandnet.js's carrier station and its actual goal/arrival watcher.
use crate::{
    commandnet::{Execution, HostError, Station},
    fieldstations::Place,
};
use ngc_core::jsmath as m;
use serde_json::{Value, json};
#[derive(Clone, Debug)]
pub struct Carrier {
    pub identity: u64,
    pub data: Value,
    pub goal_identity: Value,
}
pub trait CarrierHost {
    fn current_carrier(&mut self) -> Option<u64>;
    fn carrier(&mut self, id: u64) -> Option<Carrier>;
    fn place(&mut self, place: &Place) -> Value;
    fn order_carrier(&mut self, x: f64, z: f64) -> Result<bool, HostError>;
}
#[derive(Clone, Debug)]
pub struct Order {
    pub data: Value,
    pub place: Place,
    pub carrier: u64,
}
#[derive(Clone, Debug)]
pub struct CarrierStation {
    pub station: Station,
    pub orders: Vec<Order>,
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(v) => v.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(v) => !v.is_empty(),
        _ => true,
    }
}
fn speed(c: &Carrier) -> f64 {
    if truth(&c.data["speed"]) { c.data["speed"].as_f64().unwrap_or(f64::NAN) } else { 0.0 }
}
fn path(c: &Carrier) -> usize {
    c.data["path"].as_array().map_or(0, Vec::len)
}
pub fn target(h: &mut dyn CarrierHost, places: &[Place]) -> Option<CarrierStation> {
    let id = h.current_carrier()?;
    let c = h.carrier(id)?;
    if c.data.get("sinking").is_some() {
        return None;
    }
    let orders=places.iter().map(|p|{let name=p.data["name"].as_str().unwrap();Order {data:json!({"action":"proceed","body":format!("Proceed to {name}"),"label":"Proceed to","destination":name,"place":p.data,"requiresReadback":true}),place:p.clone(),carrier:id}}).collect::<Vec<_>>();
    let data = json!({"id":"carrier","call":"Albatross","who":"conn","role":"command","net":"uhf","channel":"command","label":"Carrier bridge","actions":["check","status","again"],"orders":orders.iter().map(|o|o.data.clone()).collect::<Vec<_>>()});
    Some(CarrierStation { station: Station { data, identity: id, handle: json!({"kind":"carrier","id":id}) }, orders })
}
impl CarrierStation {
    pub fn status(&self, h: &mut dyn CarrierHost) -> String {
        let c = h.carrier(self.station.identity).unwrap();
        if path(&c) > 0 || speed(&c).abs() > 0.5 { "Under way." } else { "Standing by." }.into()
    }
}
pub fn execute(o: &Order, h: &mut dyn CarrierHost) -> Result<Execution, HostError> {
    let place = h.place(&o.place);
    let p = if truth(&place["pad"]) { &place["pad"] } else { &place };
    if !h.order_carrier(p["x"].as_f64().unwrap_or(f64::NAN), p["z"].as_f64().unwrap_or(f64::NAN))? {
        return Ok(Execution::response(json!({"ok":false,"reason":"Unable to get under way."})));
    }
    let c = h.carrier(o.carrier).unwrap();
    let name = place["name"].as_str().unwrap();
    Ok(Execution {
        value: json!({"ok":true,"detail":format!("Under way toward {name}.")}),
        watch: Some(json!({"kind":"carrier","carrier":o.carrier,"goal":c.goal_identity,"place":o.place.identity})),
    })
}
pub fn watch(w: &Value, h: &mut dyn CarrierHost, place: &Place) -> Value {
    let id = w["carrier"].as_u64().unwrap();
    let c = h.carrier(id).unwrap();
    let (state, detail) = if h.current_carrier() != Some(id) || c.data.get("sinking").is_some() {
        ("failed", "Carrier lost.".into())
    } else if c.goal_identity != w["goal"] {
        ("cancelled", "Course superseded.".into())
    } else {
        let name = h.place(place)["name"].as_str().unwrap().to_owned();
        if path(&c) == 0 && speed(&c).abs() <= 0.5 {
            let goal = &c.data["goal"];
            let distance = m::hypot(&[
                c.data["p"]["x"].as_f64().unwrap_or(f64::NAN) - goal[0].as_f64().unwrap_or(f64::NAN),
                c.data["p"]["z"].as_f64().unwrap_or(f64::NAN) - goal[1].as_f64().unwrap_or(f64::NAN),
            ]);
            if truth(goal) && distance < 65.0 {
                ("complete", format!("Arrived near {name}."))
            } else {
                ("failed", format!("No navigable route to {name}."))
            }
        } else {
            ("active", format!("Under way toward {name}."))
        }
    };
    json!({"state":state,"detail":detail})
}
