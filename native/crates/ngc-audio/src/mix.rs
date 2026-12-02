//! The program's master (a native departure: the JS has none): what goes between `Sfx`'s master bus and the device.
//!
//! The JS sends the master bus (gain 0.5) straight to the destination, and the program's device callback clips at full
//! scale. Here:
//! - **a limiter** after everything: the crate's compressor (Chromium's, transcribed bit-exact) set as a peak
//!   limiter: threshold -4 dBFS, no knee, ratio 20, 1 ms attack, 150 ms release, its 6 ms look-ahead catching the
//!   front of a shot. Below the threshold it passes the mix untouched but for Chromium's fixed make-up gain, which
//!   the input trim takes back (so that a quiet seat stays as loud as the game made it);
//! - **a headroom trim** before it: the game's own master gain stays, the bus is lifted by `LIFT` so that the new,
//!   heavier layers and the old ones sit around -20 LUFS, and the limiter takes the guns' peaks;
//! - **the space**: a shared send (`space_in`) through one convolver with an impulse response of open ground (a slap-
//!   back off a treeline 70 m away, then a long, thin, darkening tail, 1.6 s), for the native layers' reports and blasts to
//!   answer in. One convolver for the whole program: its cost is fixed (the infantry's measured 1 ms worst per 10 ms
//!   block for two).
//!
//! `Master::install` rewires `Sfx`'s master: `master -> trim -> limiter -> destination` and `space -> limiter`. The JS
//! path (`NGC_SOUND=js`) simply does not call it.

use crate::sfx::Sfx;
use crate::{AudioCtx, Node};

/// The master's lift before the limiter (linear): +6 dB.
pub const LIFT: f64 = 2.0;

/// See the module's notes.
pub struct Master {
    pub trim: Node,
    pub limiter: Node,
    space_in: Node,
    pub space_out: Node,
}

/// The open ground's response: stereo, `secs` long. A deterministic generator (the same response every run).
pub fn open_ground(rate: f64, secs: f64) -> [Vec<f32>; 2] {
    let n = (rate * secs) as usize;
    let mut out = [vec![0.0f32; n], vec![0.0f32; n]];
    let mut s: u32 = 0x5EED_1980;
    let mut rnd = move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s as f64 / 2_147_483_648.0 - 1.0
    };
    // a one-pole low-pass per channel whose cut-off falls with time: the tail darkens as the air takes the highs
    for (ch, o) in out.iter_mut().enumerate() {
        let mut lp = 0.0;
        let mut slp = 0.0;
        for (i, v) in o.iter_mut().enumerate() {
            let t = i as f64 / rate;
            // the diffuse tail: builds over 60 ms, decays 60 dB in ~2.4 s (cut at the response's 1.6 s: -40 dB)
            let env = (1.0 - (-t / 0.06).exp()) * (-t * 6.9 / 2.4).exp();
            let fc = 5000.0 * (-t / 0.9).exp() + 350.0;
            let a = 1.0 - (-std::f64::consts::TAU * fc / rate).exp();
            lp += a * (rnd() - lp);
            *v = (lp * env * 0.6) as f32;
            // the slap-back off a treeline (~70 m: 0.41 s there and back), and a second, farther one; each a short,
            // dull burst
            slp += 0.18 * (rnd() - slp);
            for &(at, g) in &[(0.41 + 0.013 * ch as f64, 0.5), (0.93 - 0.02 * ch as f64, 0.25)] {
                let d = t - at;
                if (0.0..0.05).contains(&d) {
                    *v += (g * (-d / 0.012).exp() * slp) as f32;
                }
            }
        }
    }
    out
}

impl Master {
    /// Rewire `sfx`'s master bus through the trim and the limiter, and make the space's convolver.
    pub fn install(sfx: &mut Sfx) -> Master {
        let master = sfx.master.expect("Sfx::init first");
        let c = sfx.ctx.as_mut().expect("Sfx::init first");
        let dest = c.destination();
        c.disconnect_from(master, dest);
        let trim = c.create_gain();
        let limiter = c.create_dynamics_compressor();
        c.set_value(limiter.threshold(), -4.0);
        c.set_value(limiter.knee(), 0.0);
        c.set_value(limiter.ratio(), 20.0);
        c.set_value(limiter.attack(), 0.001);
        c.set_value(limiter.release(), 0.15);
        // Chromium's make-up gain for these settings, taken back before the limiter: (1 / curve(1)) ^ 0.6 with
        // curve(0 dBFS) = -4 + 4 / 20 dB
        let makeup = 10f64.powf((4.0 - 4.0 / 20.0) / 20.0 * 0.6);
        c.set_value(trim.gain(), LIFT / makeup);
        c.connect(master, trim);
        c.connect(trim, limiter);
        c.connect(limiter, dest);
        // the space
        let rate = c.sample_rate();
        let ir = open_ground(rate, 1.6);
        let b = c.create_buffer(2, ir[0].len() as u32, rate);
        c.channel_data_mut(b, 0).copy_from_slice(&ir[0]);
        c.channel_data_mut(b, 1).copy_from_slice(&ir[1]);
        let space_in = c.create_gain();
        let conv = c.create_convolver();
        c.set_normalize(conv, true);
        c.set_buffer(conv, Some(b));
        let space_out = c.create_gain();
        c.set_value(space_out.gain(), 1.0);
        c.connect(space_in, conv);
        c.connect(conv, space_out);
        c.connect(space_out, trim);
        Master { trim, limiter, space_in, space_out }
    }

    /// The space's send: connect a layer's output here (through its own send gain).
    pub fn space_in(&self) -> Node {
        self.space_in
    }

    /// The limiter's gain reduction now (dB, <= 0).
    pub fn reduction(&self, c: &AudioCtx) -> f64 {
        c.analyser_peak(self.limiter)
    }
}
