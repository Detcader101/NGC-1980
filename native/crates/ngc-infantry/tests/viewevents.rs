use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::viewmodel::{EventQueue, ViewEvent};
use serde_json::{Value, json};
use std::sync::Arc;
fn read(queue: &EventQueue, registry: &[ViewEvent]) -> Value {
    json!({"source":queue.landing_source,"dropped":queue.dropped,"queued":queue.queued(),"queue":queue.events().map(|e|registry.iter().position(|r|Arc::ptr_eq(r,e)).unwrap()).collect::<Vec<_>>(),"seen":registry.iter().enumerate().filter(|(_,e)|queue.has_seen(e)).map(|(i,_)|i).collect::<Vec<_>>()})
}
#[test]
fn source_viewmodel_event_identity_overflow_and_clear() {
    let mut before = Acc::new("viewmodel queue raw identity/counter restoration", Tol::EXACT);
    let mut after = Acc::new("viewmodel queue independent source steps", Tol::EXACT);
    let mut count = 0;
    for c in Golden::load("infantry/viewevents.reference.json").cases() {
        let registry =
            c["input"]["registry"].as_array().unwrap().iter().map(|v| Arc::new(v.clone())).collect::<Vec<_>>();
        let ids = |v: &Value| {
            v.as_array().unwrap().iter().map(|i| registry[i.as_u64().unwrap() as usize].clone()).collect::<Vec<_>>()
        };
        for (i, step) in c["steps"].as_array().unwrap().iter().enumerate() {
            let state = &step["state"];
            let mut q = EventQueue::default();
            q.restore(
                state["source"].as_str().unwrap(),
                state["dropped"].as_u64().unwrap(),
                &ids(&state["queue"]),
                &ids(&state["seen"]),
            );
            let name = format!("{}/{i}", c["name"].as_str().unwrap());
            before.json(&read(&q, &registry), state, &name);
            let cmd = &step["input"];
            match cmd["op"].as_str() {
                Some("clear") => q.clear(),
                Some("source") => q.landing_source = cmd["value"].as_str().unwrap().into(),
                _ => q.enqueue(&ids(&cmd["ids"])),
            }
            after.json(&read(&q, &registry), &step["next"], &name);
            count += 1;
        }
    }
    assert_eq!(count, 30);
    assert!(before.report() & after.report());
}
#[test]
fn queue_keeps_identity_while_live_and_releases_consumed_event_bodies() {
    let mut q = EventQueue::default();
    let event = Arc::new(json!({"e":"wpn","ev":{"e":"shot"}}));
    let weak = Arc::downgrade(&event);
    q.enqueue(std::slice::from_ref(&event));
    let out = q.take();
    assert_eq!(out.len(), 1);
    q.enqueue(std::slice::from_ref(&event));
    assert_eq!(q.queued(), 0);
    drop(out);
    drop(event);
    assert!(weak.upgrade().is_none());
    let new = Arc::new(json!({"e":"wpn","ev":{"e":"shot"}}));
    q.enqueue(std::slice::from_ref(&new));
    assert_eq!(q.queued(), 1);
}
