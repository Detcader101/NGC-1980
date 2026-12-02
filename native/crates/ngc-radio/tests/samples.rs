use ngc_golden::{Acc, Golden, Tol, f64_of};
use ngc_radio::{
    commands::js_string,
    samples::{self, PcmBuffer, Samples, SamplesState},
};
use serde_json::{Value, json};
use std::{collections::VecDeque, sync::Arc};
struct Model {
    s: Samples,
    next: u64,
    ids: Vec<(Arc<PcmBuffer>, u64)>,
    calls: Vec<Value>,
    last: Value,
}
impl Model {
    fn restore(v: &Value) -> Self {
        let state = &v["samples"];
        let mut ids = vec![];
        let mut cache = VecDeque::new();
        for e in state["cache"].as_array().unwrap() {
            let b = &e[1];
            let p = Arc::new(PcmBuffer {
                rate: f64_of(&b["rate"]),
                samples: b["bits"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| f32::from_bits(v.as_u64().unwrap() as u32))
                    .collect(),
            });
            ids.push((Arc::clone(&p), b["id"].as_u64().unwrap()));
            cache.push_back((e[0].as_str().unwrap().into(), p));
        }
        let mut s = Samples::default();
        s.load_snapshot(SamplesState {
            failed: state["failed"] == true,
            load_started: state["load_started"] == true,
            ticket: None,
            policy: samples::CachePolicy::SourceFifo,
            index: state.get("index").filter(|v| !v.is_null()).cloned(),
            pcm: state["pcm"].as_array().map(|a| a.iter().map(|v| v.as_u64().unwrap() as u8).collect()),
            pending_index: None,
            cache,
        });
        Self {
            s,
            next: v["next"].as_u64().unwrap(),
            ids,
            calls: v["calls"].as_array().unwrap().clone(),
            last: v["last"].clone(),
        }
    }
    fn buffer_data(&self, b: &Arc<PcmBuffer>) -> Value {
        let id = self.ids.iter().find(|(p, _)| Arc::ptr_eq(p, b)).unwrap().1;
        json!({"id":id,"rate":b.rate,"length":b.samples.len(),"bits":b.samples.iter().map(|x|x.to_bits()).collect::<Vec<_>>()})
    }
    fn read(&self) -> Value {
        let s = self.s.snapshot();
        json!({"samples":{"ready":self.s.ready(),"failed":s.failed,"load_started":s.load_started,"index":s.index,"pcm":s.pcm,"cache":s.cache.iter().map(|(k,b)|json!([k,self.buffer_data(b)])).collect::<Vec<_>>()},"next":self.next,"calls":self.calls,"last":self.last})
    }
    fn step(&mut self, init: &Value, c: &Value) {
        self.calls.clear();
        if c["op"] == "load" {
            let (first, request) = self.s.load_ticket();
            let (second, repeat) = self.s.load_ticket();
            assert!(repeat.is_none());
            if let Some(file) = request {
                self.calls.push(json!({"f":"fetch","a":[file]}));
                if init["indexHttp"] == false {
                    self.s.fail_load();
                } else if let Some(file) = self.s.accept_index(init["index"].clone()) {
                    self.calls.push(json!({"f":"fetch","a":[file]}));
                    if init["pcmHttp"] == false || init["badGzip"] == true {
                        self.s.fail_load();
                    } else {
                        self.s.accept_pcm(
                            init["pcm"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u8).collect(),
                        );
                    }
                }
            }
            self.last = json!({"ok":self.s.ready(),"same":first.same(&second)});
        } else {
            let b = self.s.buffer(c["text"].as_str().unwrap(), c["female"] == true).unwrap();
            self.last = if let Some(b) = b {
                if !self.ids.iter().any(|(p, _)| Arc::ptr_eq(p, &b)) {
                    let id = self.next;
                    self.next += 1;
                    self.calls.push(json!({"f":"createBuffer","a":[1,b.samples.len(),b.rate],"id":id}));
                    self.ids.push((Arc::clone(&b), id));
                }
                self.buffer_data(&b)
            } else {
                Value::Null
            };
        }
    }
}
#[test]
fn text_log8_and_whole_bank_operations_match_source() {
    let mut pure = Acc::new("voice speech keys and log8 values", Tol::F32);
    let mut bits = Acc::new("voice log8 Float32 source bits", Tol::EXACT);
    let mut restore = Acc::new("voice bank complete independently restored state", Tol::EXACT);
    let mut next = Acc::new("voice bank loader/cache/actual PCM/request calls", Tol::EXACT);
    let mut steps = 0;
    for c in Golden::load("radio/samples.reference.json").cases() {
        if let Some(recorded) = c["steps"].as_array() {
            for (i, step) in recorded.iter().enumerate() {
                let mut m = Model::restore(&step["state"]);
                let at = format!("{}/{i}", c["name"]);
                restore.json(&m.read(), &step["state"], &at);
                m.step(&c["input"], &step["input"]);
                next.json(&m.read(), &step["next"], &at);
                steps += 1;
            }
        } else {
            let a = &c["input"]["args"];
            match c["input"]["fn"].as_str().unwrap() {
                "speechKey" => {
                    pure.json(&json!(samples::speech_key(&js_string(&a[0]))), &c["output"], c["name"].as_str().unwrap())
                }
                "decode" => {
                    pure.json(&json!(samples::decode_table().to_vec()), &c["output"]["values"], "log8 values");
                    bits.json(
                        &json!(samples::decode_table().iter().map(|x| x.to_bits()).collect::<Vec<_>>()),
                        &c["output"]["bits"],
                        "log8 source bits",
                    );
                }
                _ => panic!("unknown source"),
            }
        }
    }
    println!("{steps} independent whole sample-bank operations");
    assert!(pure.report());
    assert!(bits.report());
    assert!(restore.report());
    assert!(next.report());
}

fn native_bank(policy: samples::CachePolicy) -> Samples {
    let clips = (0..49)
        .map(|i| (format!("word{}", (b'a' + i / 26) as char) + &((b'a' + i % 26) as char).to_string(), json!([0, 4])))
        .collect::<serde_json::Map<_, _>>();
    let mut s = Samples::with_cache_policy(policy);
    assert!(s.start_load());
    assert_eq!(
        s.accept_index(json!({"file":"speech.gz","samples":4,"rate":1000,"clips":{"male":clips}})),
        Some("speech.gz".into())
    );
    assert!(s.accept_pcm(vec![0, 127, 128, 255]));
    s
}
fn word(i: u8) -> String {
    format!("word{}{}", (b'a' + i / 26) as char, (b'a' + i % 26) as char)
}
#[test]
fn native_lru_keeps_recent_identity_and_caps_decoded_cache_without_invalidating_playback() {
    use samples::CachePolicy::{NativeLru, SourceFifo};
    let mut source = native_bank(SourceFifo);
    let mut native = native_bank(NativeLru { max_decoded_bytes: usize::MAX });
    let first_source = source.buffer(&word(0), false).unwrap().unwrap();
    let first_native = native.buffer(&word(0), false).unwrap().unwrap();
    for i in 1..48 {
        source.buffer(&word(i), false).unwrap().unwrap();
        native.buffer(&word(i), false).unwrap().unwrap();
    }
    assert!(Arc::ptr_eq(&first_source, &source.buffer(&word(0), false).unwrap().unwrap()));
    assert!(Arc::ptr_eq(&first_native, &native.buffer(&word(0), false).unwrap().unwrap()));
    source.buffer(&word(48), false).unwrap().unwrap();
    native.buffer(&word(48), false).unwrap().unwrap();
    assert!(!Arc::ptr_eq(&first_source, &source.buffer(&word(0), false).unwrap().unwrap()));
    assert!(Arc::ptr_eq(&first_native, &native.buffer(&word(0), false).unwrap().unwrap()));
    // Four PCM frames plus the source eight-frame trailing gap: 48 decoded bytes each.
    let mut bounded = native_bank(NativeLru { max_decoded_bytes: 96 });
    let playing = bounded.buffer(&word(0), false).unwrap().unwrap();
    for i in 1..49 {
        bounded.buffer(&word(i), false).unwrap().unwrap();
        assert!(bounded.decoded_cache_bytes() <= 96);
    }
    assert_eq!(playing.samples.len(), 12);
    assert_eq!(playing.samples[1].to_bits(), samples::decode_table()[127].to_bits());
    assert_eq!(playing.samples[2].to_bits(), (-0.0f32).to_bits());
    assert!(!Arc::ptr_eq(&playing, &bounded.buffer(&word(0), false).unwrap().unwrap()));
    let mut uncached = native_bank(NativeLru { max_decoded_bytes: 0 });
    assert!(uncached.buffer(&word(0), false).unwrap().is_some());
    assert_eq!(uncached.decoded_cache_bytes(), 0);
}
