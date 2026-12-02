//! The game's 2D drawings as textures: a recorded drawing (`ngc_canvas::Tape`, what a ported model's
//! `draw_canvas(name, measure)` gives) rasterised by ngc-raster in this machine's fonts and handed to the model
//! adapter as a texture with three's `CanvasTexture` settings.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{Extent3d, TexelCopyBufferLayout};
use bevy::render::renderer::RenderQueue;
use bevy::render::texture::GpuImage;
use bevy::render::{Render, RenderApp, RenderSystems};
use ngc_canvas::{Measure, Tape};
use ngc_geo::model::{Filter, Texture, Wrap};
use ngc_raster::{Fonts, RasterCache, measure_fn, rasterise_cached};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// The fonts found at start and their `measureText`.
#[derive(Resource)]
pub struct Draw2d {
    pub fonts: Arc<Fonts>,
    pub measure: Measure,
    /// what the rasteriser has already said it does not draw (each kind once)
    noted: Mutex<HashSet<String>>,
    /// pictures of canvases other canvases are drawn from (a gauge's static face under its needle), kept between
    /// redraws
    sources: Mutex<RasterCache>,
    /// the faces being drawn again off the main thread (`redraw`, `redrawn`)
    again: Mutex<Again>,
    /// the way to the renderer for a face's new picture (`upload`; `FacesPlugin` opens it)
    uploads: Mutex<Option<Sender<Upload>>>,
}

/// A face's new picture for the GPU texture it already has.
struct Upload {
    id: AssetId<Image>,
    image: Image,
}

/// The renderer's end of the uploads.
#[derive(Resource)]
struct UploadRx(Mutex<Receiver<Upload>>);

/// A redrawn face written into its own GPU texture.
///
/// The first way (model.rs `Spawned::put_image`: a new picture, its handle written into the material) made about
/// 380 GPU textures a second in the Huey's seat and rewrote as many materials: the seat view ran at 8.1 ms a frame
/// against 6.5 with no redraws at all, wherever the pictures were rasterised. Changing the picture under its old
/// handle is what the engine itself would do in place, but it writes only mip level 0 (bevy_render 0.19.1
/// `GpuImage::prepare_asset`), and a gauge on the panel is sampled from the smaller levels: that is why a replaced
/// picture "did not reach the screen" on 2026-11-13. So the levels are written here, all of them, into the texture
/// the material already shows: no asset changes, no material is touched.
pub struct FacesPlugin;
impl Plugin for FacesPlugin {
    fn build(&self, app: &mut App) {
        let (tx, rx) = channel::<Upload>();
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        render
            .insert_resource(UploadRx(Mutex::new(rx)))
            .add_systems(Render, write_faces.in_set(RenderSystems::PrepareResources));
        if let Some(draw) = app.world().get_resource::<Draw2d>()
            && let Ok(mut way) = draw.uploads.lock()
        {
            *way = Some(tx);
        }
    }
}

/// The renderer's side: every level of each waiting picture into its texture. A picture whose texture is not on
/// the GPU yet waits a frame (only the newest of a face waits).
fn write_faces(
    rx: Res<UploadRx>,
    mut waiting: Local<HashMap<AssetId<Image>, Image>>,
    images: Res<RenderAssets<GpuImage>>,
    queue: Res<RenderQueue>,
) {
    if let Ok(rx) = rx.0.lock() {
        while let Ok(u) = rx.try_recv() {
            waiting.insert(u.id, u.image);
        }
    }
    if waiting.len() > 512 {
        // (pictures of faces whose textures never came: a model that was despawned)
        waiting.clear();
    }
    waiting.retain(|id, image| {
        let Some(gpu) = images.get(*id) else { return true };
        let (Some(data), d) = (&image.data, &gpu.texture_descriptor) else { return false };
        let same = d.size == image.texture_descriptor.size
            && d.mip_level_count == image.texture_descriptor.mip_level_count
            && d.format == image.texture_descriptor.format;
        if !same || d.format.block_copy_size(None) != Some(4) {
            return false;
        }
        let (mut w, mut h, mut at) = (d.size.width, d.size.height, 0usize);
        for level in 0..d.mip_level_count {
            let len = (w * h * 4) as usize;
            let Some(bytes) = data.get(at..at + len) else { break };
            let mut to = gpu.texture.as_image_copy();
            to.mip_level = level;
            queue.write_texture(
                to,
                bytes,
                TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4 * w), rows_per_image: Some(h) },
                Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            at += len;
            (w, h) = ((w / 2).max(1), (h / 2).max(1));
        }
        WRITTEN.fetch_add(1, Ordering::Relaxed);
        false
    });
}

/// A face to draw again: whose it is (two models may name a face alike), its name, its drawing, colour or data,
/// repeating across or clamped.
struct Job {
    owner: u32,
    name: String,
    tape: Tape,
    srgb: bool,
    repeat_u: bool,
}

/// A face drawn again: the engine's picture of it with its mip chain, ready to be put on the model.
struct Done {
    owner: u32,
    name: String,
    image: Image,
    notes: Vec<String>,
    seconds: f64,
}

/// The redraws' book: which faces are at a worker, the newest drawing of a face that came in while its older one
/// was still there (one waits at most: an older waiting drawing is replaced, never queued), and what is finished
/// and not yet taken by its owner.
#[derive(Default)]
struct Again {
    jobs: Option<Sender<Job>>,
    done: Option<Receiver<Done>>,
    out: HashSet<(u32, String)>,
    held: HashMap<(u32, String), Job>,
    ready: Vec<Done>,
    /// when each face last went to a worker (`gap`)
    sent: HashMap<(u32, String), Instant>,
}

/// `NGC_FACES` in the environment, for comparisons in the same build: unset = 0, a worker draws the face again and
/// it is written into its own GPU texture; `main` = 1, drawn in the frame on the main thread and replaced by a new
/// picture (the way before 2026-11-14); `off` = 2, not drawn again at all (the faces keep their first drawing);
/// `new` = 3, a worker draws it and it is replaced by a new picture.
fn faces_mode() -> u8 {
    static MODE: std::sync::OnceLock<u8> = std::sync::OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("NGC_FACES").as_deref() {
        Ok("main") => 1,
        Ok("off") => 2,
        Ok("new") => 3,
        _ => 0,
    })
}

/// The shortest time between two drawings of one face (s): `NGC_FACES_HZ=<n>` in the environment caps a face at n
/// drawings a second (0 or unset: no cap but the cockpit's own update rate).
fn gap() -> f64 {
    static GAP: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *GAP.get_or_init(|| {
        let hz = std::env::var("NGC_FACES_HZ").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(FACES_HZ);
        if hz > 0.0 { 1.0 / hz } else { 0.0 }
    })
}

/// The default cap (0: none).
const FACES_HZ: f64 = 0.0;

impl Again {
    /// A face's drawing to a worker now, or held (replacing an older held one) while the face is still at a worker
    /// or went there less than `gap` ago.
    fn send(&mut self, job: Job, now: Instant) {
        let key = (job.owner, job.name.clone());
        let early = self.sent.get(&key).is_some_and(|t| now.duration_since(*t).as_secs_f64() < gap());
        if self.out.contains(&key) || early {
            if self.held.insert(key, job).is_some() {
                REPLACED.fetch_add(1, Ordering::Relaxed);
            }
        } else if self.jobs.as_ref().is_some_and(|tx| tx.send(job).is_ok()) {
            self.sent.insert(key.clone(), now);
            self.out.insert(key);
        }
    }

    /// The held drawings whose turn has come.
    fn release(&mut self, now: Instant) {
        let due: Vec<(u32, String)> = self
            .held
            .keys()
            .filter(|k| {
                !self.out.contains(*k)
                    && self.sent.get(*k).is_none_or(|t| now.duration_since(*t).as_secs_f64() >= gap())
            })
            .cloned()
            .collect();
        for key in due {
            if let Some(job) = self.held.remove(&key)
                && self.jobs.as_ref().is_some_and(|tx| tx.send(job).is_ok())
            {
                self.sent.insert(key.clone(), now);
                self.out.insert(key);
            }
        }
    }
}

/// For the report: faces the workers finished, drawings replaced by a newer one before a worker took them, and
/// the workers' time on the finished ones (ns).
static FACES: AtomicU64 = AtomicU64::new(0);
static REPLACED: AtomicU64 = AtomicU64::new(0);
static WORK_NS: AtomicU64 = AtomicU64::new(0);
/// ... and the pictures the renderer wrote into the textures the faces already had (`write_faces`).
static WRITTEN: AtomicU64 = AtomicU64::new(0);

/// The report's line on the faces drawn again (nothing when none was).
pub fn summary() -> String {
    let n = FACES.load(Ordering::Relaxed);
    if n == 0 {
        return String::new();
    }
    format!(
        "faces drawn again off the main thread: {n} ({} replaced by a newer drawing before a worker took them), \
         {:.2} ms a face on a worker; {} written into the textures they already had\n",
        REPLACED.load(Ordering::Relaxed),
        WORK_NS.load(Ordering::Relaxed) as f64 / n as f64 * 1e-6,
        WRITTEN.load(Ordering::Relaxed)
    )
}

/// Whose faces: one number a model that redraws (two models may name a face alike).
pub mod owner {
    pub const HUEY: u32 = 1;
    pub const JET: u32 = 2;
    pub const TOMCAT: u32 = 3;
    /// plus the vehicle's index (drive.rs)
    pub const CAR: u32 = 16;
    /// plus the tank's index (tanks.rs)
    pub const TANK: u32 = 64;
}

/// How many threads draw faces again. Two keep both seats of the F-14A (about twenty faces a cockpit update) at
/// the cockpit's own rate.
const WORKERS: usize = 2;

fn texture_of(name: &str, r: ngc_raster::Raster, srgb: bool, repeat_u: bool) -> (Texture, Vec<String>) {
    let t = Texture {
        name: name.to_string(),
        width: r.pixels.width,
        height: r.pixels.height,
        srgb,
        data: r.pixels.data,
        wrap_s: if repeat_u { Wrap::Repeat } else { Wrap::ClampToEdge },
        wrap_t: Wrap::ClampToEdge,
        mag_filter: Filter::Linear,
        min_filter: Filter::LinearMipmapLinear,
        generate_mipmaps: true,
        flip_y: true,
        anisotropy: 4,
    };
    (t, r.notes)
}

impl Default for Draw2d {
    fn default() -> Self {
        let fonts = Arc::new(Fonts::system());
        if fonts.is_empty() {
            warn!("2D drawings: no fonts found on this machine: instrument faces and markings will have no lettering");
        } else {
            let pick = |f: &str| fonts.resolve(f).map_or("none".to_string(), |(family, _)| family);
            info!(
                "2D drawings: lettering in {} (sans) and {} (monospace)",
                pick("bold 12px Arial, \"Liberation Sans\", Helvetica, sans-serif"),
                pick("12px Consolas, \"Liberation Mono\", monospace")
            );
        }
        Draw2d {
            measure: measure_fn(fonts.clone()),
            fonts,
            noted: Mutex::new(HashSet::new()),
            sources: Mutex::new(RasterCache::default()),
            again: Mutex::new(Again::default()),
            uploads: Mutex::new(None),
        }
    }
}

impl Draw2d {
    /// Every canvas a model names, drawn and rasterised: the textures to add to the model before it is spawned
    /// (`names` and `draw` are the model's `canvas_names()` and `draw_canvas(name, measure)`). All as colour
    /// pictures, clamped: a model with a data canvas or a repeating one makes that texture itself.
    pub fn textures(&self, names: &[String], draw: impl Fn(&str, &Measure) -> Option<Tape>) -> Vec<Texture> {
        names.iter().filter_map(|n| draw(n, &self.measure).map(|tape| self.texture(n, &tape, true, false))).collect()
    }

    /// A drawing as a texture. three's `CanvasTexture`: clamped (`repeat_u`: repeating across), trilinear with
    /// mipmaps, flipped (the canvas's top row is v = 1), anisotropy 4 as the game's `canvasTex` helpers set it.
    pub fn texture(&self, name: &str, tape: &Tape, srgb: bool, repeat_u: bool) -> Texture {
        let r = match self.sources.lock() {
            Ok(mut cache) => rasterise_cached(tape, &self.fonts, &mut cache),
            Err(_) => rasterise_cached(tape, &self.fonts, &mut RasterCache::default()),
        };
        let (t, notes) = texture_of(name, r, srgb, repeat_u);
        self.note(name, notes);
        t
    }

    fn note(&self, name: &str, notes: Vec<String>) {
        if let Ok(mut noted) = self.noted.lock() {
            for n in notes {
                if noted.insert(n.clone()) {
                    warn!("2D drawings: {name}: {n}");
                }
            }
        }
    }

    /// A face to draw again, off the main thread. A cockpit's update names the faces it changed and records each
    /// one's drawing (`draw_canvas`: cheap); rasterising it and building its mip chain is 0.8 ms a face, which at
    /// eight to twenty faces an update was a 7 to 16 ms frame sixty times a second from every seat (the seat views
    /// ran at 8.5 and 11.3 ms a frame against 6 outside). A worker does that now, and the finished picture is put
    /// on the model a frame or two later (`redrawn`). A departure from the JS, which draws its canvases in the
    /// frame: a needle is at most two frames behind its value.
    ///
    /// `owner` tells one model's faces from another's of the same name. A face asked again while its last
    /// drawing is still at a worker waits (only the newest waits).
    ///
    /// `NGC_FACES` in the environment changes the way (`faces_mode`: comparisons in the same build).
    pub fn redraw(&self, owner: u32, name: &str, tape: Tape, srgb: bool, repeat_u: bool) {
        let mode = faces_mode();
        if mode == 2 {
            return;
        }
        if mode == 1 {
            let image = crate::model::image_of(&self.texture(name, &tape, srgb, repeat_u));
            if let Ok(mut a) = self.again.lock() {
                a.ready.push(Done { owner, name: name.to_string(), image, notes: Vec::new(), seconds: 0.0 });
            }
            return;
        }
        let Ok(mut a) = self.again.lock() else { return };
        if a.jobs.is_none() {
            let (jobs, taken) = channel::<Job>();
            let (finished, done) = channel::<Done>();
            let taken = Arc::new(Mutex::new(taken));
            for i in 0..WORKERS {
                let (taken, finished, fonts) = (taken.clone(), finished.clone(), self.fonts.clone());
                let worker = move || {
                    // (its own pictures of the canvases other canvases are drawn from: a gauge's static face)
                    let mut cache = RasterCache::default();
                    loop {
                        let job = match taken.lock() {
                            Ok(rx) => rx.recv(),
                            Err(_) => return,
                        };
                        let Ok(job) = job else { return };
                        let t = Instant::now();
                        let r = rasterise_cached(&job.tape, &fonts, &mut cache);
                        let (tex, notes) = texture_of(&job.name, r, job.srgb, job.repeat_u);
                        let image = crate::model::image_of(&tex);
                        let seconds = t.elapsed().as_secs_f64();
                        if finished.send(Done { owner: job.owner, name: job.name, image, notes, seconds }).is_err() {
                            return;
                        }
                    }
                };
                if let Err(e) = std::thread::Builder::new().name(format!("faces {i}")).spawn(worker) {
                    warn!("2D drawings: no thread to draw faces again: {e}");
                }
            }
            a.jobs = Some(jobs);
            a.done = Some(done);
        }
        a.send(Job { owner, name: name.to_string(), tape, srgb, repeat_u }, Instant::now());
    }

    /// A face's new picture into the GPU texture `id` already has (`FacesPlugin`). False when there is no way to
    /// the renderer, or with `NGC_FACES=main` / `NGC_FACES=new` (the comparisons: the caller then replaces the
    /// picture the first way).
    pub fn upload(&self, id: AssetId<Image>, image: &mut Option<Image>) -> bool {
        if faces_mode() != 0 {
            return false;
        }
        let Ok(way) = self.uploads.lock() else { return false };
        let Some(tx) = way.as_ref() else { return false };
        match image.take() {
            Some(picture) => tx.send(Upload { id, image: picture }).is_ok(),
            None => false,
        }
    }

    /// The faces of `owner` that have been drawn again since it last asked: name and picture, for
    /// `model::Spawned::put_image`. Call it every frame the model is shown, whether or not it was updated.
    pub fn redrawn(&self, owner: u32) -> Vec<(String, Image)> {
        let mut notes = Vec::new();
        let mut mine = Vec::new();
        if let Ok(mut a) = self.again.lock() {
            let a = &mut *a;
            while let Some(d) = a.done.as_ref().and_then(|rx| rx.try_recv().ok()) {
                a.out.remove(&(d.owner, d.name.clone()));
                FACES.fetch_add(1, Ordering::Relaxed);
                WORK_NS.fetch_add((d.seconds * 1e9) as u64, Ordering::Relaxed);
                a.ready.push(d);
            }
            // the drawings that came in meanwhile go to a worker now
            a.release(Instant::now());
            let mut rest = Vec::with_capacity(a.ready.len());
            for d in a.ready.drain(..) {
                if d.owner == owner {
                    notes.push((d.name.clone(), d.notes));
                    mine.push((d.name, d.image));
                } else {
                    rest.push(d);
                }
            }
            a.ready = rest;
        }
        for (name, n) in notes {
            self.note(&name, n);
        }
        mine
    }
}
