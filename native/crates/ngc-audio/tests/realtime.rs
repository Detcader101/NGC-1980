//! The renderer as the program runs it: on its own thread, pulled in device-sized blocks, while the game thread drives
//! the UH-1H every frame and fires one-shots (nodes made and freed). It must never allocate or free on the audio
//! thread (counted with a counting allocator), keep up with real time with a wide margin, and give back the slots of
//! the one-shots it has finished with.

use ngc_audio::sfx::{HueyIn, Sfx};
use ngc_audio::{AudioCtx, Limits};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct Counting;
thread_local! {
    static WATCH: Cell<bool> = const { Cell::new(false) };
}
static AUDIO_ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if WATCH.with(|w| w.get()) {
            AUDIO_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if WATCH.with(|w| w.get()) {
            AUDIO_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if WATCH.with(|w| w.get()) {
            AUDIO_ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static A: Counting = Counting;

#[test]
fn audio_thread_never_allocates_and_keeps_up() {
    let (ctx, mut r) = AudioCtx::with_renderer(48000.0, Limits::default(), true);
    let mut ctx = Some(ctx);
    let mut sfx = Sfx::new();
    sfx.init(|| {
        let mut c = ctx.take().unwrap();
        c.record = false;
        c
    });
    let done = Arc::new(AtomicBool::new(false));
    let d2 = done.clone();
    // the audio thread: 512-frame device blocks, as fast as it can (the time it takes is measured)
    let audio = std::thread::spawn(move || {
        let mut buf = vec![0.0f32; 1024];
        let mut busy = std::time::Duration::ZERO;
        let mut blocks = 0u64;
        let mut peak = 0.0f32;
        WATCH.with(|w| w.set(true));
        while !d2.load(Ordering::Acquire) || blocks < 4000 {
            let t = std::time::Instant::now();
            r.render(&mut buf);
            busy += t.elapsed();
            blocks += 1;
            peak = buf.iter().fold(peak, |p, v| p.max(v.abs()));
            if blocks > 6000 {
                break;
            }
        }
        WATCH.with(|w| w.set(false));
        (busy, blocks, peak, r.stale, r.dropped_events, r.live_nodes())
    });
    // the game thread: 60 frames a second of the Huey, a one-shot every few frames
    let mut created_max = 0usize;
    for k in 0..400 {
        let x = k as f64 / 400.0;
        sfx.run_timers();
        sfx.huey(&HueyIn {
            nr: (x * 2.0).min(1.0),
            n1: (x * 3.0).min(0.95),
            load: 1.0,
            torque: 40.0,
            vib: 0.2,
            horn: k % 50 < 10,
            inside: k % 100 < 50,
            spd: x * 50.0,
            on: 1.0,
        });
        match k % 7 {
            0 => sfx.shot(),
            3 => sfx.boom(1.0),
            5 => {
                sfx.hit();
            }
            _ => {}
        }
        if k % 40 == 0 {
            sfx.alarm();
        }
        sfx.ctx.as_mut().unwrap().poll();
        created_max = created_max.max(k);
        std::thread::sleep(std::time::Duration::from_micros(2000));
    }
    done.store(true, Ordering::Release);
    let (busy, blocks, peak, stale, dropped, live) = audio.join().unwrap();
    sfx.ctx.as_mut().unwrap().poll();
    let audio_s = blocks as f64 * 512.0 / 48000.0;
    println!(
        "rendered {audio_s:.1} s of sound in {:.3} s ({:.1}x real time), {blocks} blocks, peak {peak:.3}; \
         {} allocations on the audio thread; stale commands {stale}, dropped events {dropped}, {live} nodes live",
        busy.as_secs_f64(),
        audio_s / busy.as_secs_f64(),
        AUDIO_ALLOCS.load(Ordering::Relaxed)
    );
    assert_eq!(AUDIO_ALLOCS.load(Ordering::Relaxed), 0, "the audio thread allocated or freed");
    assert!(audio_s / busy.as_secs_f64() > 20.0, "the renderer is not well ahead of real time");
    assert!(peak > 0.01 && peak.is_finite(), "no sound ({peak})");
    assert_eq!(dropped, 0);
    // the one-shots have been given back: the Huey's and the bus's nodes, the noise loops and little else remain
    assert!(live < 60, "{live} nodes still live: one-shots are not freed");
    let _ = created_max;
}

/// The infantry's sound on the audio thread (the reverb's convolution and the compressor included): a magazine on
/// automatic, impacts, footsteps and the breath every frame, then the tails; nothing allocated or freed there, ahead of
/// real time, the one-shots given back.
#[test]
fn infantry_never_allocates_on_the_audio_thread() {
    use ngc_audio::infantryaudio::{BodyIn, InfantryAudio, ShotIn};
    let (ctx, mut r) = AudioCtx::with_renderer(48000.0, Limits::default(), true);
    let mut ctx = Some(ctx);
    let mut sfx = Sfx::new();
    sfx.init(|| {
        let mut c = ctx.take().unwrap();
        c.record = false;
        let mut g = ngc_core::rng::Mulberry32::new(7);
        c.random = Box::new(move || g.next_f64());
        c
    });
    let mut a = InfantryAudio::new(sfx.master);
    a.init(sfx.ctx.as_mut().unwrap());
    let done = Arc::new(AtomicBool::new(false));
    let d2 = done.clone();
    let audio = std::thread::spawn(move || {
        let mut buf = vec![0.0f32; 960];
        let (mut busy, mut blocks, mut peak) = (std::time::Duration::ZERO, 0u64, 0.0f32);
        WATCH.with(|w| w.set(true));
        while !d2.load(Ordering::Acquire) || blocks < 3000 {
            let t = std::time::Instant::now();
            r.render(&mut buf);
            busy += t.elapsed();
            blocks += 1;
            peak = buf.iter().fold(peak, |p, v| p.max(v.abs()));
            if blocks > 5000 {
                break;
            }
        }
        WATCH.with(|w| w.set(false));
        (busy, blocks, peak, r.dropped_events, r.live_nodes())
    });
    let own = ShotIn { weapon: "M16A1", dist: 0.0, pan: 0.0, crack: None, echo: true };
    for k in 0..300u32 {
        let c = sfx.ctx.as_mut().unwrap();
        a.body(c, &BodyIn { phase: k as f64 * 0.1, depth: 0.9, rate: 38.0, held: false, hr: 175.0 });
        if k < 150 && k % 5 == 0 {
            a.shot(c, &own);
        }
        if k % 20 == 7 {
            a.impact(c, "steel", 30.0, 0.3, "ricochet");
            a.footstep(c, "metal", "run", 30.0, "stand");
        }
        c.poll();
        std::thread::sleep(std::time::Duration::from_micros(2000));
    }
    done.store(true, Ordering::Release);
    let (busy, blocks, peak, dropped, live) = audio.join().unwrap();
    sfx.ctx.as_mut().unwrap().poll();
    let audio_s = blocks as f64 * 480.0 / 48000.0;
    println!(
        "infantry: {audio_s:.1} s of sound in {:.3} s ({:.1}x real time), peak {peak:.3}, {live} nodes live",
        busy.as_secs_f64(),
        audio_s / busy.as_secs_f64()
    );
    assert_eq!(AUDIO_ALLOCS.load(Ordering::Relaxed), 0, "the audio thread allocated or freed");
    assert!(audio_s / busy.as_secs_f64() > 5.0, "the renderer is not well ahead of real time");
    assert!(peak > 0.01 && peak.is_finite(), "no sound ({peak})");
    assert_eq!(dropped, 0);
    assert!(live < 60, "{live} nodes still live: one-shots are not freed");
}
