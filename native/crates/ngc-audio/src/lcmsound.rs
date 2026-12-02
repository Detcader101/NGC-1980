//! The sound in `game/js/units/armor/lcm8.js` (`lcmSound(sfx)`): the LCM-8's twin 12V71 two-stroke diesels, firing at
//! rpm / 60 x 12, the Detroit howl (two detuned saws), a low pulse at a quarter of the firing rate, an engine-room
//! wash of band-passed noise (its own one-second buffer), all through a load-opened low-pass; faded with distance.
//! Golden: tools/golden/audio/lcmsound.mjs.
//!
//! **What the program fills each frame**, per boat on a run (armordelivery.js line 170, not ported yet: the delivery
//! runs live in that file): [`LcmSound::update`]`(rpm, load, distance from the camera to the boat at 1 m height)`, the
//! run's `rpm` / `load` by phase (armordelivery.js lines 107-142: 900 / 0.15 idle; motoring in `1300 + 900 speed /
//! LCM8.SPEED` / 0.7; held on the beach 1000 / 0.3; backing off 1600 / 0.6); [`LcmSound::stop`] when the run ends or the
//! war is silenced. One `LcmSound` per run (`r.snd ||= lcmSound(sfx)`).

use crate::script::num;
use crate::sfx::Sfx;
use crate::{AudioCtx, Node};
use ngc_core::jsmath as m;
use serde_json::Value;

/// `lcmSound(sfx)`'s voice
pub struct LcmSound {
    out: Node,
    lp: Node,
    o1: Node,
    o2: Node,
    o3: Node,
}

impl LcmSound {
    /// `lcmSound(sfx)`: `None` while the game's context does not exist.
    pub fn new(sfx: &mut Sfx) -> Option<LcmSound> {
        let master = sfx.master?;
        let c = sfx.ctx.as_mut()?;
        let out = c.create_gain();
        c.set_value(out.gain(), 0.0);
        c.connect(out, master);
        let lp = c.create_biquad_filter();
        c.set_type(lp, "lowpass");
        c.set_value(lp.frequency(), 600.0);
        c.connect(lp, out);
        let (o1, o2, o3) = (c.create_oscillator(), c.create_oscillator(), c.create_oscillator());
        c.set_type(o1, "sawtooth");
        c.set_type(o2, "sawtooth");
        c.set_type(o3, "triangle");
        let (g1, g2, g3) = (c.create_gain(), c.create_gain(), c.create_gain());
        c.set_value(g1.gain(), 0.35);
        c.set_value(g2.gain(), 0.3);
        c.set_value(g3.gain(), 0.5);
        c.connect(o1, g1);
        c.connect(o2, g2);
        c.connect(o3, g3);
        c.connect(g1, lp);
        c.connect(g2, lp);
        c.connect(g3, lp);
        let len = c.sample_rate();
        let b = c.create_buffer(1, len as u32, c.sample_rate());
        for i in 0..len as usize {
            let r = (c.random)();
            c.channel_data_mut(b, 0)[i] = (r * 2.0 - 1.0) as f32;
        }
        let n = c.create_buffer_source();
        c.set_buffer(n, Some(b));
        c.set_loop(n, true);
        let nf = c.create_biquad_filter();
        c.set_type(nf, "bandpass");
        c.set_value(nf.frequency(), 900.0);
        c.set_value(nf.Q(), 0.7);
        let ng = c.create_gain();
        c.set_value(ng.gain(), 0.08);
        c.connect(n, nf);
        c.connect(nf, ng);
        c.connect(ng, out);
        for o in [o1, o2, o3] {
            c.start(o);
        }
        c.start(n);
        Some(LcmSound { out, lp, o1, o2, o3 })
    }

    /// `update(rpm, load, dist)`
    pub fn update(&self, c: &mut AudioCtx, rpm: f64, load: f64, dist: f64) {
        let t = c.current_time();
        let f = rpm / 60.0 * 12.0;
        c.set_target_at_time(self.o1.frequency(), f, t, 0.1);
        c.set_target_at_time(self.o2.frequency(), f * 1.013, t, 0.1);
        c.set_target_at_time(self.o3.frequency(), f / 4.0, t, 0.1);
        c.set_target_at_time(self.lp.frequency(), 300.0 + 900.0 * load, t, 0.2);
        c.set_target_at_time(self.out.gain(), m::min(0.35, 9.0 / m::max(10.0, dist)) * (0.5 + 0.5 * load), t, 0.2);
    }

    /// `stop()`
    pub fn stop(&self, c: &mut AudioCtx) {
        let t = c.current_time();
        c.set_target_at_time(self.out.gain(), 0.0, t, 0.1);
    }
}

/// The golden script's driver (tools/golden/audio/lcmsound.mjs): `make` is `lcmSound(sfx)`.
#[derive(Default)]
pub struct LcmScript {
    s: Option<LcmSound>,
}
impl LcmScript {
    pub fn new() -> LcmScript {
        LcmScript::default()
    }
    pub fn script_step(&mut self, sfx: &mut Sfx, f: &str, a: &[Value]) {
        match f {
            "make" => self.s = LcmSound::new(sfx),
            "update" => self.s.as_ref().unwrap().update(sfx.ctx.as_mut().unwrap(), num(&a[0]), num(&a[1]), num(&a[2])),
            "stop" => self.s.as_ref().unwrap().stop(sfx.ctx.as_mut().unwrap()),
            _ => panic!("lcmsound step {f}"),
        }
    }
}
