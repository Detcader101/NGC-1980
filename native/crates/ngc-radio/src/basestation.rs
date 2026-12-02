//! voice/basestation.js. Sortie authorization reuses the live command-board adapter.
use crate::{
    commandnet::{Execution, HostError, Station},
    commands::js_string,
};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aircraft {
    C130,
    Sr71,
}
impl Aircraft {
    pub const ALL: [Self; 2] = [Self::C130, Self::Sr71];
    pub fn id(self) -> &'static str {
        match self {
            Self::C130 => "c130",
            Self::Sr71 => "sr71",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::C130 => "C-130",
            Self::Sr71 => "SR-71",
        }
    }
    pub fn from_action(s: &str) -> Option<Self> {
        match s {
            "sortie:c130" => Some(Self::C130),
            "sortie:sr71" => Some(Self::Sr71),
            _ => None,
        }
    }
}
/// The program supplies its actual fleet, roster, research gate and commander.deploy.
/// Values retain the source's optional/falsey results; None means an absent type/property.
pub trait BaseHost {
    fn roster_exists(&mut self, id: &str) -> bool;
    fn definition_exists(&mut self, id: &str) -> bool;
    fn fleet_type(&mut self, id: &str) -> Option<Value>;
    fn out(&mut self, id: &str) -> bool;
    fn gate(&mut self, id: &str) -> Value;
    fn can(&mut self, id: &str, name: &str) -> Value;
    fn materiel(&mut self) -> Value;
    fn has(&mut self, id: &str) -> bool;
    fn deploy(&mut self, id: &str) -> Result<Value, HostError>;
    fn status(&mut self, id: &str) -> String;
}
fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
fn number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            if s.trim().is_empty() {
                0.0
            } else {
                s.trim().parse().unwrap_or(f64::NAN)
            }
        }
        Value::Array(a) if a.is_empty() => 0.0,
        Value::Array(a) if a.len() == 1 => number(&Value::String(js_string(v))),
        _ => f64::NAN,
    }
}
#[derive(Clone, Debug)]
pub struct BaseStation {
    pub name: String,
    pub identity: u64,
}
impl BaseStation {
    /// The source captures baseOps.L.name and baseOps identity once, while all checks remain live.
    pub fn new(name: impl Into<String>, identity: u64) -> Self {
        Self { name: name.into(), identity }
    }
    pub fn cost(&self, a: Aircraft, host: &mut dyn BaseHost) -> Option<Value> {
        if host.has(a.id()) { Some(json!(0)) } else { host.fleet_type(a.id()).and_then(|t| t.get("cost").cloned()) }
    }
    pub fn station(&self, host: &mut dyn BaseHost) -> Station {
        let orders=Aircraft::ALL.into_iter().map(|a| {
            let mut o=json!({"action":format!("sortie:{}",a.id()),"label":format!("Request {} sortie",a.label()),"body":format!("Request {} sortie from Westgate",a.label()),"destination":self.name,"requiresReadback":true});
            if let Some(cost)=self.cost(a,host) {o["cost"]=cost;}
            o
        }).collect::<Vec<_>>();
        Station {
            data: json!({"id":"control:westgate","call":"Westgate","aliases":[self.name],"channel":"air","role":"tower","who":"westgate-ops","net":"uhf","label":"Airbase operations · player sorties","orders":orders}),
            identity: self.identity,
            handle: json!("control:westgate"),
        }
    }
    pub fn status(&self, host: &mut dyn BaseHost) -> String {
        let parts =
            Aircraft::ALL.into_iter().map(|a| format!("{}: {}", a.label(), host.status(a.id()))).collect::<Vec<_>>();
        parts.join(". ") + "."
    }
    /// Revalidate on the actual live roster, definitions, fleet, gate and funds every time.
    pub fn validate(&self, a: Aircraft, host: &mut dyn BaseHost) -> Value {
        let id = a.id();
        let row = host.roster_exists(id);
        let def = host.definition_exists(id);
        let kind = host.fleet_type(id);
        if !row || !def || kind.is_none() {
            return json!(format!("Aircraft unavailable at {}.", self.name));
        }
        if host.out(id) {
            return json!(format!("{} already assigned. Use the Fleet board to take control.", a.label()));
        }
        let mut why = host.gate(id);
        if !truth(&why) {
            why = host.can(id, &self.name);
        }
        if truth(&why) {
            return why;
        }
        let mat = host.materiel();
        let mat = if truth(&mat) { number(&mat) } else { 0.0 };
        if mat < self.cost(a, host).as_ref().map(number).unwrap_or(f64::NAN) {
            json!("Insufficient materiel for a replacement aircraft.")
        } else {
            json!("")
        }
    }
    pub fn execute(&self, a: Aircraft, host: &mut dyn BaseHost) -> Result<Execution, HostError> {
        let why = self.validate(a, host);
        if truth(&why) {
            return Ok(Execution::response(json!({"ok":false,"reason":why})));
        }
        if !truth(&host.deploy(a.id())?) {
            return Ok(Execution::response(
                json!({"ok":false,"reason":"Aircraft could not be assigned. Check the Fleet board."}),
            ));
        }
        Ok(Execution::response(
            json!({"ok":true,"detail":format!("{} sortie assigned at {}. You have control. {}.",a.label(),self.name,host.status(a.id()))}),
        ))
    }
}
