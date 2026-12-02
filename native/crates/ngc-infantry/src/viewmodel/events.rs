//! The FIG viewmodel's bounded event queue. Arc identity is the source JS object identity.
use serde_json::Value;
use std::{
    collections::VecDeque,
    sync::{Arc, Weak},
};
pub type ViewEvent = Arc<Value>;
#[derive(Clone, Debug)]
pub struct EventQueue {
    pub landing_source: String,
    pub dropped: u64,
    queue: VecDeque<ViewEvent>,
    seen: Vec<Weak<Value>>,
}
impl Default for EventQueue {
    fn default() -> Self {
        Self { landing_source: "body".into(), dropped: 0, queue: VecDeque::new(), seen: vec![] }
    }
}
impl EventQueue {
    pub fn queued(&self) -> usize {
        self.queue.len()
    }
    pub fn events(&self) -> impl Iterator<Item = &ViewEvent> {
        self.queue.iter()
    }
    pub fn has_seen(&self, event: &ViewEvent) -> bool {
        self.seen.iter().any(|weak| weak.ptr_eq(&Arc::downgrade(event)))
    }
    pub fn enqueue(&mut self, events: &[ViewEvent]) {
        // A JS WeakSet forgets collected objects. Do not retain event bodies once the host/queue releases them.
        self.seen.retain(|weak| weak.strong_count() > 0);
        for event in events {
            if !(event.is_object() || event.is_array()) || self.has_seen(event) {
                continue;
            }
            self.seen.push(Arc::downgrade(event));
            if !(event["e"] == "wpn" && event["ev"]["e"] == "shot")
                && !(event["e"] == self.landing_source && event["ev"]["e"] == "land")
            {
                continue;
            }
            if self.queue.len() == 64 {
                self.queue.pop_front();
                self.dropped += 1;
            }
            self.queue.push_back(event.clone());
        }
    }
    pub fn clear(&mut self) {
        self.queue.clear();
    }
    pub fn take(&mut self) -> Vec<ViewEvent> {
        self.queue.drain(..).collect()
    }
    /// Restore a snapshot using the host's retained event registry. Queue/seen entries must share those Arc objects.
    pub fn restore(&mut self, landing_source: &str, dropped: u64, queue: &[ViewEvent], seen: &[ViewEvent]) {
        assert!(queue.len() <= 64);
        self.landing_source = landing_source.into();
        self.dropped = dropped;
        self.queue = queue.iter().cloned().collect();
        self.seen = seen.iter().map(Arc::downgrade).collect();
    }
}
