//! voice/radio.js pure net/curve/duration/ducking rules. The application's audio graph owns nodes and sources.
use ngc_core::jsmath as m;
use std::sync::Arc;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Net {
    pub highpass: f64,
    pub lowpass: f64,
    pub drive: f64,
    pub hiss: f64,
    pub squelch: f64,
    pub tail: f64,
    pub heterodyne: f64,
    pub click: f64,
}
pub fn net_kind(name: &str) -> Net {
    match name {
        "ic" => Net {
            highpass: 350.0,
            lowpass: 3000.0,
            drive: 1.8,
            hiss: 0.006,
            squelch: 0.0,
            tail: 0.0,
            heterodyne: 0.0,
            click: 0.035,
        },
        "fm" => Net {
            highpass: 450.0,
            lowpass: 2300.0,
            drive: 2.2,
            hiss: 0.014,
            squelch: 0.08,
            tail: 0.17,
            heterodyne: 0.0,
            click: 0.05,
        },
        "pa" => Net {
            highpass: 400.0,
            lowpass: 3500.0,
            drive: 1.5,
            hiss: 0.004,
            squelch: 0.0,
            tail: 0.0,
            heterodyne: 0.0,
            click: 0.0,
        },
        _ => Net {
            highpass: 420.0,
            lowpass: 2400.0,
            drive: 2.1,
            hiss: 0.020,
            squelch: 0.05,
            tail: 0.09,
            heterodyne: 0.003,
            click: 0.06,
        },
    }
}
fn js_space(c: char) -> bool {
    matches!(c,'\u{0009}'..='\u{000d}'|'\u{0020}'|'\u{00a0}'|'\u{1680}'|'\u{2000}'..='\u{200a}'|'\u{2028}'|'\u{2029}'|'\u{202f}'|'\u{205f}'|'\u{3000}'|'\u{feff}')
}
/// Source empty/whitespace text still counts as one word (''.split(/\s+/).length == 1).
pub fn line_seconds(text: &str, rate: f64) -> f64 {
    (0.32 * text.split(js_space).filter(|s| !s.is_empty()).count().max(1) as f64 + 0.25) / rate
}
#[derive(Default)]
pub struct SaturationCurves {
    curves: Vec<(f64, Arc<Vec<f32>>)>,
}
impl SaturationCurves {
    /// Source module cache keyed by drive. Arc identity stands for the shared Float32Array.
    pub fn curve(&mut self, k: f64) -> Arc<Vec<f32>> {
        if let Some((_, v)) = self.curves.iter().find(|(x, _)| *x == k || (x.is_nan() && k.is_nan())) {
            return Arc::clone(v);
        }
        let n = 1024;
        let values = (0..n)
            .map(|i| {
                let x = i as f64 / (n - 1) as f64 * 2.0 - 1.0;
                (m::tanh(k * x) / m::tanh(k)) as f32
            })
            .collect();
        let v = Arc::new(values);
        self.curves.push((k, Arc::clone(&v)));
        v
    }
}
/// Source signal() timing, including the audio-clock additions/subtractions in their original order.
/// Actual oscillators, filtering and gain envelopes remain on the application's audio host.
pub fn signal_duration(audio_now: f64, steps: &[[f64; 2]]) -> f64 {
    let t0 = audio_now + 0.02;
    let mut t = t0;
    for &[_, ms] in steps {
        t += ms / 1000.0 + 0.012;
    }
    t - t0 + 0.07
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Automation {
    Cancel { at: f64 },
    Target { value: f64, at: f64, tau: f64 },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Ducking {
    pub duck: f64,
    pub base: Option<f64>,
    pub ducks: f64,
}
impl Default for Ducking {
    fn default() -> Self {
        Self { duck: 1.0, base: None, ducks: 0.0 }
    }
}
impl Ducking {
    pub fn on(&mut self, master: Option<f64>, now: f64) -> Vec<Automation> {
        let Some(master) = master else { return vec![] };
        let old = self.ducks;
        self.ducks += 1.0;
        if old == 0.0 {
            let base = *self.base.get_or_insert(master);
            vec![Automation::Cancel { at: now }, Automation::Target { value: base * self.duck, at: now, tau: 0.06 }]
        } else {
            vec![]
        }
    }
    pub fn off(&mut self, master_present: bool, now: f64, cut: bool) -> Vec<Automation> {
        if !master_present || self.ducks <= 0.0 {
            return vec![];
        }
        self.ducks -= 1.0;
        if self.ducks == 0.0 {
            if let Some(base) = self.base {
                return vec![Automation::Target { value: base, at: now, tau: if cut { 0.025 } else { 0.15 } }];
            }
        }
        vec![]
    }
}
