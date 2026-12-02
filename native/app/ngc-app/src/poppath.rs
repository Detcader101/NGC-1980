//! Scripted camera paths for seeing pop without a pilot (a native addition, for measuring: not in the JS).
//!
//! `NGC_PATH=low60,pad,walk,jet300` (or the bench's standing cameras `grass`, `village`, `low`, `air320`: 600 frames
//! each, no motion; or `levels`: the 60 m camera with every card tree forced to its detail, mid and far level in
//! turn, a picture of each; with `--shot <png> --free --frames 100000`; `WSLENV=NGC_PATH` from WSL) flies
//! the camera along those paths one after the other: at each path's start it holds still for [`HOLD`] frames (the
//! clutter and the trees settle), then moves a fixed distance each frame (its speed as at 60 frames a second, so
//! that what streams in per frame is the slow machine's case and every run puts every picture at the same place),
//! and every `every` frames it saves the picture, at half size or less, into one raw sequence beside the shot:
//! `<shot>.seq` (frames of 8-bit RGB, each `w * h * 3` bytes) and `<shot>.seq.txt` (a line a frame: index, path,
//! step, the frame, the camera's place, w, h). `<shot>.frames.txt` has every frame's time along the paths (ms, and
//! whether a picture was taken on it: a picture's read-back lengthens its frame). `NGC_PATH_PICS=0` takes no
//! pictures (for frame times). When the last path is done the run's own report and screenshot follow, as for any
//! `--shot`.
//!
//! `native/tools/pic/pop.mjs` differences adjacent pictures, takes out what the camera's own motion explains (each
//! small block matched within a search window, coarse to fine) and reports the largest local change left: the pop.

use crate::huey::Ground;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use std::io::Write as _;
use std::sync::mpsc;

/// Frames held still at each path's start.
const HOLD: u32 = 240;
/// The frame rate a path's speed is laid out for (a fixed distance a frame).
const FPS: f32 = 60.0;
/// The longest side of a saved picture.
const SAVE_W: u32 = 960;

/// How a path's height is meant.
#[derive(Clone, Copy)]
enum Height {
    /// above the sea
    Abs,
    /// above the ground under the camera, eased towards the highest ground in the next `look` metres (a pilot's
    /// terrain following)
    Agl { look: f32 },
}

/// Where a path looks.
#[derive(Clone, Copy)]
enum Look {
    /// along the path, this many degrees down
    Ahead(f32),
    /// at a point (x, z; on the ground)
    At([f32; 2]),
    /// at a point (x, y, z)
    Point([f32; 3]),
}

#[derive(Clone)]
struct Path {
    name: &'static str,
    /// (x, z, height, speed m/s) at each point
    pts: Vec<[f32; 4]>,
    height: Height,
    look: Look,
    /// a picture every this many frames
    every: u32,
    /// a standing camera instead (the bench's views): this many frames measured at the first point, looking at
    /// [`Look::Point`]; no pictures but the first
    still: u32,
    /// a standing camera that draws every card tree at one level after the other (nature.rs `ForceLevel`): the
    /// detail, the mid and the far level for [`LEVEL_FRAMES`] each, a picture at the end of each
    levels: bool,
}

/// Frames each forced level is held in the `levels` camera.
const LEVEL_FRAMES: u32 = 150;

impl Path {
    fn named(name: &str, pad: [f32; 2]) -> Option<Path> {
        // the open grass by the pad (bench.sh `grass`) and its direction
        let (gx, gz) = (-1543.0f32, 1478.0f32);
        let (dx, dz) = {
            let l = (13.0f32 * 13.0 + 14.0 * 14.0).sqrt();
            (-13.0 / l, -14.0 / l)
        };
        // the approach to the pad from the north-west, over the island's woods
        let (ax, az) = (-0.6f32, 0.8f32);
        Some(match name {
            // the helicopter's low pass: 60 m above the ground at 50 m/s, south-east across HOME ISLAND
            "low60" => Path {
                name: "low60",
                pts: vec![[-1800.0, 1830.0, 60.0, 50.0], [-1200.0, 1170.0, 60.0, 50.0]],
                height: Height::Agl { look: 150.0 },
                look: Look::Ahead(15.0),
                every: 3,
                still: 0,
                levels: false,
            },
            // the approach to the pad: from 800 m out at 100 m, 45 m/s, slowing to a hover 40 m short of it at 12 m
            "pad" => {
                let p = |d: f32, h: f32, v: f32| [pad[0] - ax * d, pad[1] - az * d, h, v];
                Path {
                    name: "pad",
                    pts: vec![
                        p(-800.0, 100.0, 45.0),
                        p(-400.0, 60.0, 32.0),
                        p(-150.0, 25.0, 18.0),
                        p(-40.0, 12.0, 3.0),
                    ],
                    height: Height::Agl { look: 60.0 },
                    look: Look::At(pad),
                    every: 4,
                    still: 0,
                    levels: false,
                }
            }
            // a walk at eye height through the open grass by the pad, 60 m at 3 m/s, a picture every 10 cm
            "walk" => Path {
                name: "walk",
                // (8 m to the side of the grass camera's line, which runs into a pine at 37 m)
                pts: vec![
                    [gx - dx * 10.0 + 5.84, gz - dz * 10.0 - 5.44, 1.7, 3.0],
                    [gx + dx * 50.0 + 5.84, gz + dz * 50.0 - 5.44, 1.7, 3.0],
                ],
                height: Height::Agl { look: 0.0 },
                look: Look::Ahead(5.0),
                every: 2,
                still: 0,
                levels: false,
            },
            // a jet's pass at 300 m and 250 m/s, south-east over the island
            "jet300" => Path {
                name: "jet300",
                pts: vec![[-2600.0, 2600.0, 300.0, 250.0], [-400.0, 400.0, 300.0, 250.0]],
                height: Height::Abs,
                look: Look::Ahead(18.0),
                every: 2,
                still: 0,
                levels: false,
            },
            _ => {
                // the bench's standing cameras (tools/bench/views.tsv), 600 frames each
                // `levels`: the 60 m camera, each level forced in turn
                if name == "levels" {
                    let c = [-1700.0f32, 60.0, 1850.0, -1350.0, 5.0, 1500.0];
                    return Some(Path {
                        name: "levels",
                        pts: vec![[c[0], c[2], c[1], 0.0], [c[0] + 0.01, c[2], c[1], 0.0]],
                        height: Height::Abs,
                        look: Look::Point([c[3], c[4], c[5]]),
                        every: 1,
                        still: 4 * LEVEL_FRAMES,
                        levels: true,
                    });
                }
                let c: [f32; 6] = match name {
                    "grass" => [-1543.0, 11.2, 1478.0, -1556.0, 10.5, 1464.0],
                    "village" => [-1405.0, 13.5, 1512.0, -1375.0, 12.5, 1492.0],
                    "low" => [-1700.0, 60.0, 1850.0, -1350.0, 5.0, 1500.0],
                    "air320" => [-1900.0, 320.0, 2000.0, -1350.0, 0.0, 1350.0],
                    _ => return None,
                };
                Path {
                    name: match name {
                        "grass" => "grass",
                        "village" => "village",
                        "low" => "low",
                        _ => "air320",
                    },
                    pts: vec![[c[0], c[2], c[1], 0.0], [c[0] + 0.01, c[2], c[1], 0.0]],
                    height: Height::Abs,
                    look: Look::Point([c[3], c[4], c[5]]),
                    every: 1,
                    still: 600,
                    levels: false,
                }
            }
        })
    }

    /// The place (x, z), the height's meaning aside, the speed and the direction at `s` metres along.
    fn at(&self, s: f32) -> ([f32; 2], f32, f32, [f32; 2]) {
        let mut left = s;
        let n = self.pts.len() - 1;
        for (i, w) in self.pts.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
            let len = (ex * ex + ez * ez).sqrt();
            if left <= len || i + 1 == n {
                let t = (left / len).clamp(0.0, 1.0);
                // speed: v^2 linear in distance (a steady slowing), height linear
                let v = (a[3] * a[3] + (b[3] * b[3] - a[3] * a[3]) * t).max(0.0).sqrt();
                return ([a[0] + ex * t, a[1] + ez * t], a[2] + (b[2] - a[2]) * t, v, [ex / len, ez / len]);
            }
            left -= len;
        }
        unreachable!("a path has two points or more")
    }

    fn length(&self) -> f32 {
        self.pts.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum()
    }
}

/// One picture on its way to the file.
struct Pic {
    line: String,
    image: Image,
}

#[derive(Resource)]
struct Run {
    paths: Vec<Path>,
    /// the path flown now, the frame within it (0 .. HOLD held), the metres along it
    cur: usize,
    frame: u32,
    s: f32,
    /// the camera's eased height above the sea
    y: f32,
    pics: bool,
    sent: u32,
    tx: Option<mpsc::Sender<Pic>>,
    writer: Option<std::thread::JoinHandle<()>>,
    /// every frame along the paths: path, frame, ms, picture taken
    times: Vec<(usize, u32, f32, bool)>,
    last: Option<std::time::Instant>,
    picture_last: bool,
    done: bool,
    shot: String,
}

pub struct PathPlugin;

impl Plugin for PathPlugin {
    fn build(&self, app: &mut App) {
        let Ok(spec) = std::env::var("NGC_PATH") else { return };
        let names: Vec<String> = spec.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        if names.is_empty() {
            return;
        }
        let pics = !std::env::var("NGC_PATH_PICS").is_ok_and(|v| v == "0");
        app.insert_resource(Pending(names, pics))
            .init_resource::<crate::nature::ForceLevel>()
            .add_systems(Update, fly.after(crate::fly_camera).before(crate::clutter::update))
            .add_systems(
                PostUpdate,
                crate::nature::force_level.before(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
            );
    }
}

#[derive(Resource)]
struct Pending(Vec<String>, bool);

/// Moves the camera along the paths and asks for the pictures.
fn fly(
    mut commands: Commands,
    pending: Option<Res<Pending>>,
    run: Option<ResMut<Run>>,
    ground: Res<Ground>,
    mut args: ResMut<crate::Args>,
    mut force: ResMut<crate::nature::ForceLevel>,
    mut cam: Single<&mut Transform, crate::MainCam>,
) {
    let ground_h =
        |x: f32, z: f32| -> f32 { ground.0.lock().map_or(0.0, |mut z0| z0.exact(x as f64, z as f64).max(0.0) as f32) };
    let Some(mut run) = run else {
        let Some(p) = pending else { return };
        let pad = ground.0.lock().map_or([-1530.0, 1490.0], |z| [z.pads[0].x as f32, z.pads[0].z as f32]);
        let paths: Vec<Path> = p
            .0
            .iter()
            .filter_map(|n| {
                let p = Path::named(n, pad);
                if p.is_none() {
                    error!(
                        "NGC_PATH: no path named {n} (low60, pad, walk, jet300, grass, village, low, air320, levels)"
                    );
                }
                p
            })
            .collect();
        let shot = args.shot.clone().unwrap_or_else(|| "path.png".into());
        let (tx, writer) = if p.1 { writer(&shot) } else { (None, None) };
        let total: u32 = paths
            .iter()
            .map(|p| HOLD + p.still + if p.still > 0 { 0 } else { (p.length() / avg_step(p)).ceil() as u32 })
            .sum();
        info!(
            "path: {} ({} frames or so at 60 a second; pictures {})",
            paths.iter().map(|p| format!("{} {:.0} m", p.name, p.length())).collect::<Vec<_>>().join(", "),
            total,
            if p.1 { "on" } else { "off" }
        );
        commands.remove_resource::<Pending>();
        commands.insert_resource(Run {
            paths,
            cur: 0,
            frame: 0,
            s: 0.0,
            y: f32::NAN,
            pics: p.1,
            sent: 0,
            tx,
            writer,
            times: Vec::new(),
            last: None,
            picture_last: false,
            done: false,
            shot,
        });
        return;
    };
    if run.done {
        return;
    }
    // this frame's time (the frame before, measured from this system to this system)
    let now = std::time::Instant::now();
    if let Some(last) = run.last {
        let ms = (now - last).as_secs_f32() * 1e3;
        let (cur, frame, pic) = (run.cur, run.frame, run.picture_last);
        run.times.push((cur, frame, ms, pic));
    }
    run.last = Some(now);
    run.picture_last = false;

    let path = run.paths[run.cur].clone();
    let len = path.length();
    if run.frame >= HOLD && path.still == 0 {
        let (_, _, v, _) = path.at(run.s);
        run.s += v.max(0.5) / FPS;
    }
    let s = run.s.min(len);
    let ([x, z], h, _, dir) = path.at(s);
    let y = match path.height {
        Height::Abs => h,
        Height::Agl { look } => {
            let mut top = ground_h(x, z);
            let mut k = 10.0;
            while k <= look {
                top = top.max(ground_h(x + dir[0] * k, z + dir[1] * k));
                k += 10.0;
            }
            let want = top + h;
            // a pilot's easing: at once at the start, then a tenth of the way each frame (rising faster than sinking)
            if run.y.is_nan() || run.frame == 0 || look <= 0.0 {
                want
            } else if want > run.y {
                run.y + (want - run.y) * 0.1
            } else {
                run.y + (want - run.y) * 0.03
            }
        }
    };
    run.y = y;
    let eye = Vec3::new(x, y, z);
    **cam = match path.look {
        Look::Ahead(down) => {
            let d = Vec3::new(dir[0], 0.0, dir[1]);
            let f = d * down.to_radians().cos() - Vec3::Y * down.to_radians().sin();
            Transform::from_translation(eye).looking_to(f, Vec3::Y)
        }
        Look::Point(p) => Transform::from_translation(eye).looking_at(Vec3::from_array(p), Vec3::Y),
        Look::At([tx, tz]) => Transform::from_translation(eye).looking_at(Vec3::new(tx, ground_h(tx, tz), tz), Vec3::Y),
    };

    // the `levels` camera: each level forced for LEVEL_FRAMES, a picture on the last frame of each
    let mut level_pic = false;
    if path.levels && run.frame >= HOLD {
        let k = (run.frame - HOLD) / LEVEL_FRAMES;
        let want = crate::nature::ForceLevel(if k < 3 { Some(k as u8) } else { None });
        if *force != want {
            *force = want;
        }
        level_pic = k < 3 && (run.frame - HOLD) % LEVEL_FRAMES == LEVEL_FRAMES - 1;
    }
    // a picture every `every` frames while moving (and the first, held, one)
    let moving = run.frame >= HOLD;
    let step = run.frame.saturating_sub(HOLD);
    if run.pics
        && run.frame + 1 >= HOLD
        && (run.frame + 1 == HOLD || level_pic || (moving && path.still == 0 && step % path.every == 0))
        && s < len
    {
        let index = run.sent;
        run.sent += 1;
        let (yaw, pitch, _) = cam.rotation.to_euler(EulerRot::YXZ);
        let line = format!(
            "{index} {} {} {} {:.3} {:.3} {:.3} {:.4} {:.4} {:.2}",
            path.name,
            step,
            run.times.len(),
            x,
            y,
            z,
            yaw,
            pitch,
            s
        );
        if let Some(tx) = run.tx.clone() {
            commands.spawn(Screenshot::primary_window()).observe(move |c: On<ScreenshotCaptured>| {
                let _ = tx.send(Pic { line: line.clone(), image: c.image.clone() });
            });
            run.picture_last = true;
        }
    }
    run.frame += 1;
    let finished = if path.still > 0 { run.frame >= HOLD + path.still } else { s >= len && moving };
    if finished {
        // the next path, or the end: the run's own report and screenshot follow (main.rs `bench`)
        run.cur += 1;
        run.frame = 0;
        run.s = 0.0;
        run.y = f32::NAN;
        if run.cur >= run.paths.len() {
            run.done = true;
            run.tx = None;
            write_times(&run);
            if let Some(w) = run.writer.take() {
                // (every picture asked for has been captured or is a frame or two away: wait for the writer)
                std::thread::spawn(move || {
                    let _ = w.join();
                });
            }
            args.frames = 0;
            info!("path: done; {} pictures", run.sent);
        }
    }
}

/// The mean step of a path (m a frame), for the log's estimate.
fn avg_step(p: &Path) -> f32 {
    let n = 64;
    let len = p.length();
    (0..n).map(|i| p.at(len * (i as f32 + 0.5) / n as f32).2.max(0.5)).sum::<f32>() / n as f32 / FPS
}

/// The pictures' writer: a thread that shrinks each picture and appends it to the sequence.
fn writer(shot: &str) -> (Option<mpsc::Sender<Pic>>, Option<std::thread::JoinHandle<()>>) {
    let (tx, rx) = mpsc::channel::<Pic>();
    let (seq, idx) = (format!("{shot}.seq"), format!("{shot}.seq.txt"));
    let h = std::thread::spawn(move || {
        let (Ok(mut f), Ok(mut t)) = (std::fs::File::create(&seq), std::fs::File::create(&idx)) else {
            error!("path: cannot write {seq}");
            return;
        };
        let _ = writeln!(t, "# index path step frame x y z yaw pitch s w h (frames in order of the index; RGB8)");
        // (they arrive in order; a missing one would show as a gap in the index)
        for pic in rx {
            let Ok(img) = pic.image.try_into_dynamic() else { continue };
            let rgb = img.to_rgb8();
            let (w, h) = (rgb.width(), rgb.height());
            let k = w.div_ceil(SAVE_W).max(1);
            let (sw, sh) = (w / k, h / k);
            let src = rgb.as_raw();
            let mut out = vec![0u8; (sw * sh * 3) as usize];
            for y in 0..sh {
                for x in 0..sw {
                    for c in 0..3 {
                        let mut sum = 0u32;
                        for dy in 0..k {
                            for dx in 0..k {
                                sum += src[(((y * k + dy) * w + x * k + dx) * 3 + c) as usize] as u32;
                            }
                        }
                        out[((y * sw + x) * 3 + c) as usize] = ((sum + k * k / 2) / (k * k)) as u8;
                    }
                }
            }
            let _ = f.write_all(&out);
            let _ = writeln!(t, "{} {sw} {sh}", pic.line);
        }
    });
    (Some(tx), Some(h))
}

fn write_times(run: &Run) {
    let mut s = String::from("# path frame ms picture\n");
    for &(p, f, ms, pic) in &run.times {
        s.push_str(&format!("{} {f} {ms:.3} {}\n", run.paths[p].name, u8::from(pic)));
    }
    let file = format!("{}.frames.txt", run.shot);
    if let Err(e) = std::fs::write(&file, s) {
        error!("path: cannot write {file}: {e}");
    }
}
