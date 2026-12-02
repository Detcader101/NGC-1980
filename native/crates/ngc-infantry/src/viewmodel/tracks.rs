//! Authored camera-frame action tracks from viewmodel.js, compiled with animation.js's channel rules.
use crate::animation::{self, ChannelSample, Channels};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};
pub fn authored_tracks() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("tracks.data.json")).unwrap())
}
fn clips() -> &'static BTreeMap<String, BTreeMap<String, Channels<Value>>> {
    static CLIPS: OnceLock<BTreeMap<String, BTreeMap<String, Channels<Value>>>> = OnceLock::new();
    CLIPS.get_or_init(|| {
        authored_tracks()
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, actions)| {
                let actions = actions
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(name, frames)| {
                        let track = frames
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|frame| {
                                (
                                    frame[0].as_f64().unwrap(),
                                    frame[1].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
                                )
                            })
                            .collect();
                        (name.clone(), animation::compile_track(&track))
                    })
                    .collect();
                (key.clone(), actions)
            })
            .collect()
    })
}
pub fn action_sample(key: &str, action: &str, channel: &str, progress: f64, initial: Value) -> ChannelSample<Value> {
    match clips().get(key).and_then(|a| a.get(action)) {
        Some(channels) => animation::sample_channel(channels, channel, progress, initial),
        None => ChannelSample { a: initial.clone(), b: initial, t: 0.0 },
    }
}
