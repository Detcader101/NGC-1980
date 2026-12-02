//! The LVTP-7 against her documents (`ngc_ground::lvtp7`, a native unit): every row a published figure and what the
//! model does when driven to the same condition (findings/native-dyn.md).
//!
//!   cd native && cargo run --release -j 4 -p ngc-ground --example lvtp7 [--md]
//!
//! Sources: ADA111447 (Davidson Laboratory 1980: the water tests, 7.0 mph at 2700 rpm, swamping, freeboard Table 2);
//! ADA148116 (the LVT7A1 product improvement ROC, 1984: the land and water requirements); ARBRL-TR-02083 (BRL 1978:
//! mass, CG, inertias, the hull and running gear).
#[path = "../../ngc-air/examples/validate/table.rs"]
#[allow(dead_code)]
mod table;
use ngc_ground::armor::trackfm::{Ctl, ResetOpts, TrackEnv, soil};
use ngc_ground::lvtp7::{Lvtp7, WaterCtl};
use table::{Row, Tol};

const MPH: f64 = 0.44704;
const DT: f64 = 1.0 / 60.0;

/// The test ground: flat land, a slope rising towards -z from `z0`, water at `water` (None: dry).
pub struct Ground {
    pub slope: f64,
    pub z0: f64,
    pub floor: f64,
    pub top: f64,
    pub water: Option<f64>,
    pub soil: usize,
}
impl TrackEnv for Ground {
    fn height(&mut self, _x: f64, z: f64) -> f64 {
        (self.floor + (self.z0 - z).max(0.0) * self.slope).min(self.top)
    }
    fn surface(&mut self, _x: f64, _z: f64) -> usize {
        self.soil
    }
    fn has_water(&self) -> bool {
        self.water.is_some()
    }
    fn water(&mut self, _x: f64, _z: f64) -> Option<f64> {
        self.water
    }
}
pub fn flat(soil: usize) -> Ground {
    Ground { slope: 0.0, z0: 0.0, floor: 0.0, top: 0.0, water: None, soil }
}
/// Deep water (4 m) over a floor that rises at `slope` from z0 to the land at 3 m above the water.
pub fn sea(slope: f64, z0: f64) -> Ground {
    Ground { slope, z0, floor: -4.0, top: 3.0, water: Some(0.0), soil: soil::SAND }
}

pub fn ctl(throttle: f64, range: &'static str) -> Ctl {
    Ctl { throttle, brake: 0.0, steer: 0.0, range, park: false, starter: false, fuel_on: true }
}
pub fn on(env: &mut Ground, x: f64, z: f64, y: Option<f64>) -> Lvtp7 {
    let mut v = Lvtp7::new();
    v.sim.reset(x, z, 0.0, Some(env), &ResetOpts { running: Some(true), y, range: Some("N"), ..Default::default() });
    v
}
/// Drive `secs` holding the heading she started with (the driver steers the tracks and the buckets on the heading
/// error: a box afloat does not hold a course by itself).
pub fn drive(v: &mut Lvtp7, env: &mut Ground, secs: f64, c: &Ctl, w: WaterCtl) {
    let hdg0 = v.sim.out.heading;
    let mut t = 0.0;
    while t < secs {
        let mut c = c.clone();
        let mut w = w;
        let e = (hdg0 - v.sim.out.heading).sin().atan2((hdg0 - v.sim.out.heading).cos());
        let yr = v.sim.out.yaw_rate;
        let s = (-e * 3.0 - yr * 2.0).clamp(-1.0, 1.0);
        c.steer = s;
        w.steer = s;
        v.step(DT, &c, w, env);
        t += DT;
    }
}
fn mean(v: &mut Lvtp7, env: &mut Ground, secs: f64, c: &Ctl, w: WaterCtl, f: impl Fn(&Lvtp7) -> f64) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    let mut t = 0.0;
    while t < secs {
        v.step(DT, c, w, env);
        s += f(v);
        n += 1.0;
        t += DT;
    }
    s / n
}
/// the grade's surface: the ROC does not say; dry paved (the port's best grip)
const GRADE_SOIL: usize = soil::PAVED;
pub const JETS: WaterCtl = WaterCtl { jets: true, steer: 0.0, reverse: false };

pub fn rows() -> Vec<Row> {
    use Tol::*;
    let mut r = Vec::new();
    let ada = "ADA111447 (1980)";
    // ---------------------------------------------------------------- afloat, at rest and at full power
    let mut env = sea(0.0, -1e6);
    let mut v = on(&mut env, 0.0, 0.0, Some(-1.0));
    drive(&mut v, &mut env, 30.0, &ctl(0.0, "N"), WaterCtl::default());
    let fb0 = (v.freeboard_bow.unwrap_or(f64::NAN), v.freeboard_stern.unwrap_or(f64::NAN));
    r.push(Row::new(
        "w.fb.bow",
        "afloat",
        "static freeboard, bow (combat loaded; published range 25-37 in)",
        31.0,
        "in",
        Abs(6.0),
        "ADA111447 Table 2",
        Some(fb0.0 / 0.0254),
    ));
    r.push(Row::new(
        "w.fb.stern",
        "afloat",
        "static freeboard, stern (published range 26-38 in)",
        32.0,
        "in",
        Abs(6.0),
        "ADA111447 Table 2",
        Some(fb0.1 / 0.0254),
    ));
    drive(&mut v, &mut env, 60.0, &ctl(1.0, "N"), JETS);
    let spd = mean(&mut v, &mut env, 10.0, &ctl(1.0, "N"), JETS, |v| v.fwd_speed());
    let rpm = mean(&mut v, &mut env, 5.0, &ctl(1.0, "N"), JETS, |v| v.rpm());
    let fbr = v.freeboard_bow.unwrap_or(f64::NAN);
    r.push(Row::new(
        "w.vmax",
        "afloat",
        "top speed, jets at full rack, calm water (cd_x fitted here)",
        7.0,
        "mph",
        Abs(0.3),
        ada,
        Some(spd / MPH),
    ));
    r.push(Row::new(
        "w.rpm",
        "afloat",
        "engine speed at full rack afloat: torque-limited by the jets",
        2700.0,
        "rpm",
        Abs(60.0),
        ada,
        Some(rpm),
    ));
    r.push(Row::new(
        "w.trim",
        "afloat",
        "bow freeboard lost at full speed (the trim and the bow wave; > 0)",
        0.0,
        "in",
        AtLeast,
        ada,
        Some((fb0.0 - fbr) / 0.0254),
    ));
    r.push(Row::new("w.swamp", "afloat", "bow freeboard left at full speed with the bow wave (published: the bow swamps from ~6 mph, water at the driver's hatch at 6.5-7 mph: none left)", 0.0, "in", Abs(3.0), "ADA111447 figs 11, 14", Some(fbr / 0.0254)));
    // ---------------------------------------------------------------- land
    let mut env = flat(soil::PAVED);
    let mut v = on(&mut env, 0.0, 0.0, None);
    drive(&mut v, &mut env, 120.0, &ctl(1.0, "1-4"), WaterCtl::default());
    let vmax = mean(&mut v, &mut env, 5.0, &ctl(1.0, "1-4"), WaterCtl::default(), |v| v.fwd_speed());
    r.push(Row::new(
        "l.vmax",
        "land",
        "top speed on a paved road (the final drive is set to it: by construction)",
        40.0,
        "mph",
        Abs(3.0),
        "ADA148116 4.b(2) (the LVT7A1 PI's requirement)",
        Some(vmax / MPH),
    ));
    let mut v = on(&mut env, 0.0, 0.0, None);
    drive(&mut v, &mut env, 60.0, &ctl(1.0, "R"), WaterCtl::default());
    let vr = -mean(&mut v, &mut env, 5.0, &ctl(1.0, "R"), WaterCtl::default(), |v| v.fwd_speed());
    r.push(Row::new(
        "l.vrev",
        "land",
        "reverse speed on hard level ground",
        8.0,
        "mph",
        AtLeast,
        "ADA148116 4.b(2)",
        Some(vr / MPH),
    ));
    // a 60 % grade from a standing start, forward: the height climbed in 40 s on a 6 m high slope
    let climb = |range: &'static str| {
        let dir = if range == "R" { -1.0 } else { 1.0 };
        let mut env = Ground { slope: 0.6, z0: -6.0 * dir, floor: 0.0, top: 6.0, water: None, soil: GRADE_SOIL };
        if dir < 0.0 {
            // reverse: the slope behind her (rising towards +z)
            env.slope = -0.6;
            env.z0 = 6.0;
        }
        let mut v = on(&mut env, 0.0, 0.0, None);
        drive(&mut v, &mut env, 2.0, &ctl(0.0, "N"), WaterCtl::default());
        let y0 = v.sim.pos[1];
        drive(&mut v, &mut env, 40.0, &ctl(1.0, range), WaterCtl::default());
        v.sim.pos[1] - y0
    };
    r.push(Row::new(
        "l.grade60",
        "land",
        "climbs a 60 % grade from a standing start, forward: height gained (the slope 6 m)",
        5.5,
        "m",
        AtLeast,
        "ADA148116 4.c (the LVT7A1's characteristic)",
        Some(climb("1")),
    ));
    // ---------------------------------------------------------------- the beach: swimming in, climbing out
    let exit = {
        // a 10 % beach (est.: no figure) from z0 = -30
        let mut env = sea(0.10, -30.0);
        let mut v = on(&mut env, 0.0, 10.0, Some(-1.0));
        drive(&mut v, &mut env, 10.0, &ctl(0.0, "N"), WaterCtl::default());
        // jets full and the tracks driving in first range
        drive(&mut v, &mut env, 90.0, &ctl(1.0, "1"), JETS);
        let (x, z) = (v.sim.pos[0], v.sim.pos[2]);
        env.height(x, z)
    };
    r.push(Row::new(
        "beach.exit",
        "beach",
        "swims in and climbs out on a 10 % beach: the ground under her above the water after 90 s",
        1.0,
        "m",
        AtLeast,
        "scenario (no published slope)",
        Some(exit),
    ));
    r
}

fn main() {
    if std::env::args().any(|a| a == "--grade") {
        dbg_grade();
        return;
    }
    if std::env::args().any(|a| a == "--beach") {
        dbg_beach();
        return;
    }
    let md = std::env::args().any(|a| a == "--md");
    let t0 = std::time::Instant::now();
    let rows = rows();
    let n = rows.iter().filter(|r| r.pass()).count();
    if md {
        println!("#### LVTP-7 (ngc_ground::lvtp7): {n} / {} pass\n", rows.len());
        println!("| id | condition | published | tol | model | | source |\n|---|---|---|---|---|---|---|");
    } else {
        println!("== LVTP-7 (ngc_ground::lvtp7): {n} / {} pass", rows.len());
    }
    for r in &rows {
        let m = r.model.map(|x| format!("{x:.2}")).unwrap_or("-".into());
        let ok = if r.pass() { "pass" } else { "FAIL" };
        if md {
            println!("| {} | {} | {} {} | {} | {m} | {ok} | {} |", r.id, r.cond, r.publ, r.unit, r.tol.show(), r.src);
        } else {
            println!(
                "{:<12} {:<80} {:>7} {:<5} {:>5} model {:>8} {ok} [{}]",
                r.id,
                r.cond,
                r.publ,
                r.unit,
                r.tol.show(),
                m,
                r.src
            );
        }
    }
    println!("({} rows in {:.1} s)", rows.len(), t0.elapsed().as_secs_f64());
    info();
}
#[allow(dead_code)]
pub fn dbg_beach() {
    let mut env = sea(0.10, -30.0);
    let mut v = on(&mut env, 0.0, 10.0, Some(-1.0));
    drive(&mut v, &mut env, 10.0, &ctl(0.0, "N"), WaterCtl::default());
    for k in 0..30 {
        drive(&mut v, &mut env, 3.0, &ctl(1.0, "1"), JETS);
        let (x, z) = (v.sim.pos[0], v.sim.pos[2]);
        println!(
            "t {:3} z {:7.1} y {:6.2} spd {:5.2} afloat {} rpm {:5.0} jets {:?} ground {:5.2} pitch {:5.1} range {} flooded {} inside {:.2} load {:?}",
            k * 3,
            z,
            v.sim.pos[1],
            v.fwd_speed(),
            v.sim.water.afloat,
            v.rpm(),
            v.jet_thrust.map(|t| t.round()),
            env.height(x, z),
            v.sim.out.pitch.to_degrees(),
            v.sim.range,
            v.sim.eng.flooded,
            v.sim.water.inside,
            v.sim.load.map(|l| l.round())
        );
    }
}
#[allow(dead_code)]
pub fn dbg_grade() {
    let mut env = Ground { slope: 0.6, z0: -6.0, floor: 0.0, top: 6.0, water: None, soil: GRADE_SOIL };
    let mut v = on(&mut env, 0.0, 0.0, None);
    for k in 0..20 {
        drive(&mut v, &mut env, 2.0, &ctl(1.0, "1"), WaterCtl::default());
        println!(
            "t {:3} z {:7.2} y {:6.2} spd {:5.2} rpm {:5.0} pitch {:5.1} range {} slip {:?} load {:?} conv {:.2}",
            k * 2,
            v.sim.pos[2],
            v.sim.pos[1],
            v.fwd_speed(),
            v.rpm(),
            v.sim.out.pitch.to_degrees(),
            v.sim.range,
            v.sim.slip.map(|x| (x * 100.0).round() / 100.0),
            v.sim.load.map(|l| l.round()),
            v.sim.out.conv_sr
        );
    }
}

/// What the model does where no document gives a figure (printed under the table, not validated).
pub fn info() {
    // 0-20 mph on a paved road, full throttle in drive
    let mut env = flat(soil::PAVED);
    let mut v = on(&mut env, 0.0, 0.0, None);
    let mut t = 0.0;
    while v.fwd_speed() < 20.0 * MPH && t < 60.0 {
        v.step(DT, &ctl(1.0, "1-4"), WaterCtl::default(), &mut env);
        t += DT;
    }
    println!("info: 0-20 mph on a paved road, full throttle: {t:.1} s");
    // a pivot turn on dirt, full steer in first range at half throttle
    let mut env = flat(soil::DIRT);
    let mut v = on(&mut env, 0.0, 0.0, None);
    let mut c = ctl(0.5, "1");
    c.steer = 1.0;
    let mut rate = 0.0;
    for i in 0..(20 * 60) {
        v.step(DT, &c, WaterCtl::default(), &mut env);
        if i >= 10 * 60 {
            rate += v.sim.out.yaw_rate.abs().to_degrees() / (10.0 * 60.0);
        }
    }
    println!("info: pivot turn on dirt, full steer, half throttle, first range: {rate:.1} deg/s");
    // afloat: full bucket at full power from top speed: the turning circle
    let mut env = sea(0.0, -1e6);
    let mut v = on(&mut env, 0.0, 0.0, Some(-1.0));
    drive(&mut v, &mut env, 60.0, &ctl(1.0, "N"), JETS);
    let w = WaterCtl { jets: true, steer: 1.0, reverse: false };
    let (mut rate, mut spd) = (0.0, 0.0);
    for i in 0..(60 * 60) {
        v.step(DT, &ctl(1.0, "N"), w, &mut env);
        if i >= 30 * 60 {
            rate += v.sim.out.yaw_rate.abs() / (30.0 * 60.0);
            spd += v.sim.out.speed / (30.0 * 60.0);
        }
    }
    println!(
        "info: afloat, full right bucket at full power: {:.1} deg/s at {:.1} mph, turning circle diameter {:.0} m",
        rate.to_degrees(),
        spd / MPH,
        2.0 * spd / rate.max(1e-6)
    );
    // afloat astern: both buckets closed
    let mut env = sea(0.0, -1e6);
    let mut v = on(&mut env, 0.0, 0.0, Some(-1.0));
    drive(&mut v, &mut env, 60.0, &ctl(1.0, "N"), WaterCtl { jets: true, steer: 0.0, reverse: true });
    println!(
        "info: afloat astern, buckets closed, full power: {:.1} mph (the LVT7A1 PI's requirement: 3.5)",
        -v.fwd_speed() / MPH
    );
}
