# Findings: ngc/native-appsound (the program's sound: weight, space, blades that chop the air)

Branch `ngc/native-appsound` off `ngc/native` fd20d1c7. Brief: `docs/ngc1980/native-briefs/common.md` +
`app-sound.md`. Program work and sound design, not a port: every change here is a **native departure** on top of the
ported modules (`ngc-audio`'s tapes, goldens and A/B are untouched), listed under "Native departures".

**Nobody has listened to any of this.** The agent cannot hear. Every statement below about how something sounds is a
statement about a number or a picture that was made and looked at; whether it sounds right is the user's to say (the
listening script at the end).

### State (rewritten at every commit)

- Done and committed: the instruments (7c0ec879); the rotor (ddb64706, merged into ngc/native by the orchestrator);
  this commit: the rotor's band edges and 3rd harmonic (the orchestrator's note), the weight and space layers wired
  (own guns, tanks, trucks, jets, the Huey's door gun and rockets), the war heard (`field.rs`: RwAudio with the
  m16 / m60 / m203 remap and one rule of distance, the war's blasts, AirSound, rotor voices), `--soundtest` and the
  board, one `tick` system (the sweep's 27 / 28 / 29, S6), the after table, the listening script.
- In progress: nothing uncommitted.
- Next (for a successor): a `--shot --sound --volume 0 --war` run to read the report's device line (worst render,
  late callbacks) on the user's PC; the user's answers to the listening script; then the Improvements list.
- Do not trip over: the lab renders in `--release` (`cargo run -j 6 --release -p ngc-audio --example lab -- <dir>
  [js|native] [filter]`, `LAB_SKIP` for the busy scenario's parts); the references are in native/tools/audio/src
  (gitignored: `fetch.mjs`, then `decode.mjs` with CHROME_PATH); Chromium's compressor reports ~20 dB of reduction for
  its first second whatever the input (its own start-up): the lab skips the first 2 s; cost numbers were taken at load
  average 7-15.

## 1. The instruments

`native/tools/audio/`:

| Tool | What it does |
|---|---|
| `analyze.mjs <wav>` | peak / RMS (dBFS), crest (dB), loudness (ITU-R BS.1770 K-weighting and gating: integrated LUFS and the loudest 400 ms), the level of five bands (20-60, 60-250, 250-2k, 2k-8k, 8k+ Hz) from a Welch spectrum, the decay (from the loudest 5 ms to 20 dB below it), and the **modulation spectrum** (the spectrum of the RMS envelope in 2.5 ms steps, 0-60 Hz, as a modulation depth: a pure `1 + m cos` reads `m`), of the whole and of the 400 Hz - 4 kHz band (the air), with the depth at a blade rate and its 2nd and 3rd harmonics; `--png`: a spectrogram (log frequency, dB; 8192-point below 300 Hz and 1024-point above, so that both the thump's harmonics and the chop's striations show) with the two modulation spectra under it (grey whole, orange air, blue ticks at the blade harmonics). Checked on noise amplitude-modulated at 10.8 Hz by 0.5: reads 0.47-0.48. |
| `table.mjs <dir>` | `analyze.mjs` over every WAV of a directory, one Markdown table (the tables below) |
| `fetch.mjs`, `refs.mjs` | the reference recordings from Wikimedia Commons (User-Agent `texture-tools/1.0`, nothing about the project in any request), with their licence, author and date from the Commons API, into `src/ref/` (gitignored) |
| `decode.mjs <in> <out.wav>` | a recording (Ogg / WebM / a video's sound track) to a 48 kHz float WAV through headless Chrome's `decodeAudioData` (no ffmpeg on this machine) |
| `ngc-audio/examples/lab.rs` | renders the game's sound scenarios through the crate's own renderer as the program plays them (a real-time context, 10 ms device blocks of 480 frames, the game's update at 60 Hz) to WAV; `js` = the ported modules as the program plays them today, `native` = with this branch's departures; prints each scenario's worst and mean 10 ms block on the audio thread, the most nodes alive, the deepest limiting |

The scenarios (29): `heli-start` (50 s from cold: N1 first, the rotor from 5 s, 30 m away), `heli-hover-seat`,
`heli-hover-30m` (in front, to the left, below the disc), `heli-pass` (55 m/s, 30 m to the side, 25 m up),
`heli-descend-turn` (in the seat: 25 m/s, sinking 3 m/s, 1.35 g), `heli-approach-out` (a descending approach towards
the listener), `ch46-hover-30m`, `ch46-pass`; `m16-own`, `m16-own-town`, `m60-own-burst`, `rifle-300m` (the
infantry module's own and far shots); `war-rifle-150m`, `war-mg-150m`, `war-blast-40m`, `war-blast-600m`,
`war-tankgun-800m` (RwAudio's); `explosion-40m`, `explosion-600m` (the infantry module's); `huey-rocket-boom`
(`Sfx::boom`); `tank-gun-out`, `tank-gun-in`, `m60a3-idle`, `m60a3-drive` (ArmorAudio); `m35-idle`, `m35-drive`
(WheeledAudio); `hornet-cat`, `hornet-pass` (`Sfx::jet`, `cat_shot`); `tomcat-ab` (TomcatSound).

## 2. The references

All from Wikimedia Commons, every one public domain or CC0 as its file page states; **none ships in the game** (they
are references to measure against: no row in CREDITS.md is needed, and none was added). Downloaded by `fetch.mjs`
(its `refs.mjs` lists them; `native/tools/audio/SOURCES.md` has URL, licence, author, date).

| Id | File (Commons) | Licence | Author / unit, date | Used for |
|---|---|---|---|---|
| uh1-helibucket | 2024-01-29 Huey Helibucket.webm | Public domain | Philippine Air Force (505th SRG), 2024 | **the UH-1's rotor**: two-bladed, near, outside, low wind; segment 2-18 s |
| ch46-spie | U.S. Marine Corps CH-46 Sea Knight SPIE rig over St. Louis, Missouri.ogv | Public domain | USMC, 2013 | the CH-46's tandem rotors overhead; segment 20-60 s |
| heli-lake | Helicopter over a lake.ogg | Public domain | ezwa (PDSounds), 2008 | a pass at distance (type not stated): the band shape only |
| m240-range | M240 Machine Gun range (955234).webm | Public domain | US Army (173rd Airborne), 2025 | 7.62 mm bursts on a range (the M60's cartridge): the report's bands and the place's tail; segment 17.5-21.5 s |
| abrams-practice | Australian M1 Abrams tank conducting target practice in May 2017.webm | Public domain | USMC, 2017 | a 120 mm main gun at a range: **music under it**: only the shots' high bands are usable (no 105 mm recording found) |
| detroit62 | Detroit62.ogg | CC0 | Sixthstar, 2011 | a GM 6.2 L diesel V8 at idle (the CUCV's): firing-pulse harmonics; segment 7-9.9 s |
| x47b-launch | X-47B Completes First Carrier-based Launch (Short) 1.ogv | Public domain | US Navy, 2013 | a catapult launch with a turbofan on deck (no F-14 / F/A-18 launch that decodes was found); segment 10-19.6 s |
| explosion10 | Explosion 10.ogg | Public domain | tcpp (PDSounds) | an explosion of unstated origin: **weak** (it may be a made sound) |

Rejected: `UH–1 Iroquois.ogv` (a 1960 film: narration and music over it), `Gunshots 8.ogg` (its page says it was made in
Audacity from popped balloons), `F-14A Tomcat supersonic flyby, 1986.ogv` (Chrome cannot decode its sound track).
Not found as a usable public-domain or CC0 recording: a 105 mm tank gun, an F/A-18 or F-14 launch in afterburner, an
M35 or other military diesel truck, a distant explosion with its rolling boom. Where there is no reference, the
design works from published figures (blade counts and rotor speeds give the blade rates exactly) and the physics
named in each module's notes.

### The references measured

| Sound | Peak dBFS | RMS dBFS | Crest dB | LUFS (max) | Bands 20-60 / 60-250 / 250-2k / 2k-8k / 8k+ Hz, dB re the whole | Decay -20 dB, s | Modulation: largest (Hz), air band | at blade rate x1/x2/x3 (air) |
|---|---|---|---|---|---|---|---|---|
| uh1-helibucket (2:16) | -1.3 | -18.5 | 17.2 | -17.2 (-13.6) | -7.7 / -2.6 / -5.6 / -24.5 / -59.9 | - | 0.62 at 11.3 | 0.62 / 0.31 / 0.26 |
| ch46-spie (20:40) | -3.2 | -20.1 | 17.0 | -18.5 (-16.8) | -11.5 / -2.9 / -3.9 / -23.0 / -26.9 | 12.62 | 0.20 at 26.2 | 0.18 / 0.20 / 0.10 |
| heli-lake | -14.1 | -30.8 | 16.7 | -31.4 (-26.3) | -25.2 / -7.1 / -1.1 / -15.9 / -37.5 | - | 0.05 at 2.5 | 0.04 / 0.03 / 0.03 |
| m240-range (17.5:4) | 1.1 | -20.3 | 21.4 | -16.3 (-11.7) | -16.9 / -7.4 / -3.3 / -5.1 / -16.4 | 0.49 | 0.54 at 1.2 |  |
| abrams-practice (14:3) | -0.1 | -12.7 | 12.6 | -9.7 (-6.5) | -14.5 / -2.5 / -5.4 / -9.6 / -19.1 | - | 0.24 at 1.4 |  |
| detroit62 (7:2.9) | -19.8 | -32.1 | 12.3 | -31.7 (-30.6) | -5.5 / -2.5 / -8.0 / -24.5 / -90.9 | - | 0.06 at 15.0 |  |
| x47b-launch (10:9.6) | 0.1 | -13.5 | 13.6 | -10.2 (-4.7) | -23.5 / -6.5 / -2.1 / -8.4 / -19.9 | - | 0.05 at 3.7 |  |
| explosion10 | 0.7 | -14.4 | 15.0 | -13.5 (-8.5) | -24.8 / -4.9 / -1.9 / -15.8 / -34.4 | 1.44 | 0.12 at 1.4 |  |

The UH-1's blade rate in the recording is 11.3 Hz (10.8 at the UH-1H's 324 rpm; the "Super Huey" conversion, a
camera's clock or Doppler can each account for 5 %). Absolute levels of a recording mean nothing (the camera's gain);
the band shape (dB re the whole), the crest, the decay and the modulation are what is compared.

## 3. Before: every sound the game makes today, as the program plays it

`lab <dir> js` (the ported modules exactly as sound.rs feeds them; `rifle-300m` is the infantry module's far shot;
the war's Marines' own `m16` / `m60` are silent in the JS: see section 6):

| Sound | Peak dBFS | RMS dBFS | Crest dB | LUFS (max) | Bands 20-60 / 60-250 / 250-2k / 2k-8k / 8k+ Hz, dB re the whole | Decay -20 dB, s | Modulation: largest (Hz), air band | at blade rate x1/x2/x3 (air) |
|---|---|---|---|---|---|---|---|---|
| busy | -7.8 | -33.4 | 25.5 | -28.7 (-26.8) | -12.2 / -4.2 / -7.2 / -5.8 / -9.8 | 0.26 | 0.97 at 2.0 |  |
| ch46-hover-30m | -27.4 | -44.2 | 16.7 | -38.8 (-38.6) | -21.1 / -12.8 / -6.7 / -2.5 / -7.9 | - | 0.08 at 13.3 | 0.08 / 0.07 / 0.07 |
| ch46-pass | -27.7 | -45.8 | 18.0 | -40.4 (-38.9) | -21.3 / -12.8 / -6.6 / -2.5 / -7.9 | - | 0.05 at 47.1 | 0.02 / 0.01 / 0.01 |
| explosion-40m | -17.0 | -45.1 | 28.0 | -33.3 (-32.3) | -11.7 / -1.2 / -9.3 / -12.5 / -33.8 | 0.24 | 0.20 at 1.2 |  |
| explosion-600m | -39.1 | -66.2 | 27.1 | -55.3 (-53.5) | -13.7 / -1.1 / -8.3 / -14.4 / -61.6 | 0.18 | 3.15 at 1.2 |  |
| heli-approach-out | -30.0 | -49.1 | 19.1 | -42.9 (-39.1) | -4.9 / -7.4 / -9.4 / -7.5 / -6.9 | - | 0.04 at 43.2 | 0.04 / 0.04 / 0.04 |
| heli-descend-turn | -25.3 | -43.9 | 18.6 | -41.8 (-41.2) | -5.3 / -6.2 / -4.5 / -9.7 / -33.6 | - | 0.20 at 21.7 | 0.19 / 0.20 / 0.19 |
| heli-hover-30m | -27.4 | -42.3 | 14.9 | -40.5 (-40.3) | -3.5 / -5.6 / -8.0 / -9.2 / -33.5 | - | 0.24 at 55.3 | 0.16 / 0.18 / 0.17 |
| heli-hover-seat | -27.8 | -45.5 | 17.7 | -44.1 (-43.5) | -4.6 / -5.3 / -5.0 / -13.7 / -55.4 | - | 0.21 at 43.2 | 0.18 / 0.20 / 0.19 |
| heli-pass | -21.4 | -37.9 | 16.4 | -29.4 (-26.3) | -13.7 / -16.0 / -11.7 / -5.5 / -2.4 | 3.56 | 0.04 at 24.0 | 0.02 / 0.02 / 0.03 |
| heli-start | -32.1 | -48.6 | 16.5 | -44.3 (-42.9) | -5.2 / -7.4 / -10.5 / -3.7 / -38.6 | - | 0.06 at 55.3 | 0.01 / 0.01 / 0.01 |
| hornet-cat | -16.4 | -29.5 | 13.0 | -24.9 (-23.8) | -14.9 / -8.6 / -4.3 / -4.7 / -9.3 | - | 0.03 at 2.0 |  |
| hornet-pass | -19.4 | -39.9 | 20.4 | -27.4 (-24.6) | -18.2 / -11.8 / -9.1 / -4.9 / -3.2 | 1.02 | 0.09 at 1.2 |  |
| huey-rocket-boom | -15.3 | -43.9 | 28.6 | -32.0 (-30.9) | -17.9 / -9.4 / -0.9 / -12.0 / -34.3 | 0.23 | 0.09 at 1.6 |  |
| m16-own-town | -6.4 | -36.0 | 29.5 | -27.2 (-25.3) | -26.1 / -3.2 / -10.0 / -5.3 / -9.0 | 0.06 | 1.60 at 1.4 |  |
| m16-own | -6.4 | -36.0 | 29.5 | -27.2 (-25.3) | -26.1 / -3.2 / -10.0 / -5.3 / -9.0 | 0.06 | 1.60 at 1.4 |  |
| m35-drive | -14.5 | -28.7 | 14.2 | -28.8 (-27.8) | -3.1 / -6.5 / -5.4 / -23.2 / -35.5 | - | 0.04 at 25.0 |  |
| m35-idle | -20.9 | -31.0 | 10.1 | -38.3 (-38.1) | -4.8 / -3.2 / -7.4 / -24.2 / -34.4 | - | 0.85 at 35.0 |  |
| m60-own-burst | -5.3 | -30.3 | 25.0 | -21.1 (-19.7) | -21.8 / -2.7 / -8.4 / -6.2 / -11.9 | 0.78 | 0.24 at 10.0 |  |
| m60a3-drive | -26.3 | -35.6 | 9.2 | -33.9 (-32.8) | -11.7 / -1.4 / -7.6 / -15.8 / -25.0 | - | 0.12 at 23.0 |  |
| m60a3-idle | -31.1 | -39.4 | 8.3 | -41.1 (-40.7) | -1.0 / -11.3 / -9.3 / -22.5 / -33.7 | - | 0.28 at 8.0 |  |
| rifle-300m | -37.2 | -67.3 | 30.0 | -57.5 (-56.5) | -25.9 / -1.7 / -7.5 / -8.7 / -32.9 | 0.06 | 1.88 at 2.5 |  |
| tank-gun-in | -8.7 | -30.5 | 21.9 | -30.8 (-21.9) | -3.9 / -3.2 / -9.5 / -27.9 / -24.7 | - | 0.12 at 5.1 |  |
| tank-gun-out | -6.8 | -33.6 | 26.7 | -31.8 (-21.7) | -5.6 / -3.7 / -8.1 / -9.7 / -15.1 | 0.37 | 0.17 at 8.0 |  |
| tomcat-ab | -17.4 | -30.8 | 13.4 | -27.2 (-26.2) | -12.0 / -6.5 / -3.6 / -6.3 / -14.4 | - | 0.04 at 58.0 |  |
| war-blast-40m | -17.9 | -45.2 | 27.3 | -33.0 (-31.2) | -15.9 / -10.3 / -1.0 / -10.9 / -21.5 | 0.42 | 0.09 at 1.2 |  |
| war-blast-600m | -36.1 | -62.1 | 26.0 | -50.7 (-48.3) | -15.8 / -9.8 / -1.0 / -11.2 / -21.6 | 0.53 | 0.09 at 1.2 |  |
| war-m16-150m | -240.0 | null | null | null (null) | -Infinity / -Infinity / -Infinity / -Infinity / -Infinity | - | 0.00 at null |  |
| war-mg-150m | -29.8 | -57.1 | 27.3 | -45.8 (-44.5) | -21.2 / -17.0 / -3.8 / -3.1 / -12.0 | 0.04 | 0.50 at 10.0 |  |
| war-rifle-150m | -30.8 | -63.5 | 32.8 | -50.3 (-49.9) | -49.2 / -34.0 / -4.1 / -2.7 / -11.4 | 0.04 | 0.81 at 2.0 |  |
| war-tankgun-800m | -240.0 | null | null | null (null) | -Infinity / -Infinity / -Infinity / -Infinity / -Infinity | - | 0.00 at null |  |

What the numbers say:
- **The JS's UH-1H barely chops.** At 30 m the air band's modulation at the blade rate is 0.16 (the recording: 0.62),
  and it is flat across the harmonics (0.16 / 0.18 / 0.17: noise gated by a pulse train, the same depth at every
  harmonic, where a real rotor's falls off); from the seat 0.18. Its spectrum is bright and thin: 2-8 kHz only 9 dB
  under the whole at 30 m (the recording: 24.5 dB under), the 60-250 Hz band where a rotor's weight is 5.6 dB under
  the whole (the recording: 2.6). It is also quiet: -40 LUFS at 30 m, -44 in the seat, against -27 for the player's
  own rifle.
- **The JS's CH-46 hardly chops at all** (0.08 / 0.07 / 0.07; the recording 0.18 / 0.20 / 0.10) and is brightest in
  the 2-8 kHz band (the recording's 2-8 kHz is 23 dB under the whole).
- **A far gun is the same sound as a near one, only quieter, and on time.** The war's rifle at 150 m keeps its 2-8 kHz
  band (-64.9 dBFS against -66.3 for 250-2k) and no low end at all (20-60 Hz at -111 dBFS); RwAudio's shot range ends
  at 500 m (the tank gun at 800 m is silent); nothing is late by distance.
- **No place answers.** The own M16's decay to -20 dB is 0.06 s, in town or in the open alike (the infantry module's
  echoes are there but quiet); the M240 recording's tail is 0.49 s.
- **Explosions have no weight and no roll.** The war's blast at 40 m has 20-60 Hz at -16 dB under the whole and decays
  in 0.42 s; at 600 m it is the same shape, quieter.

## 4. The rotor (goal 2)

`ngc_audio::rotor` (new, native): `RotorVoice` on the same graph (oscillators with periodic waves, filtered noise,
gains under automation), `Spec`s for the UH-1H, the CH-46E, the MV-22B and the WASP, `HeliIn` (the flight model's
state and the listener's place) each frame. The module's notes say how each part is made; in short:

- **The thump**: per disc one oscillator at the rotor's *revolution* rate whose periodic wave holds one pressure
  pulse per blade (a dip with a lobe either side, zero area, on a broader dip: its energy in the harmonics from about
  5 to 30 times the blade rate, the felt fundamental under it); the blades a little different (the track split: the
  1/rev sub-harmonic is in the spectrum).
- **The slap**: an N-shaped pulse per blade (energy ~200 Hz to 2 kHz) and noise gated by a narrow pulse on the same
  revolution, scaled by the slap computed from the state: blade-vortex interaction (sinking 0.5-6 m/s at 6-55 m/s, a
  load factor over 1.08 while sinking, the model's vibration) and the advancing tip's Mach number (`(Omega R + V) /
  c`, from 0.80 to 0.93); heard where it radiates (BVI ahead and below, HSI ahead in the disc's plane).
- **The wash**: noise through one gentle low-pass (1.2 kHz, Q 0.5) on a 60 Hz high-pass, with a faint band above
  2.5 kHz (the air's hiss), through a gain modulated by a pulse on the same revolution: 78 % deep outside, 65 % in the
  seat. The four oscillators of a disc get identical automation and are
  started together: the chop and the crack sit on the thump's pulses.
- **Turbulence**: one slow noise (4 Hz) moves every disc's revolution rate by 1.2 % RMS and its thump's level by 15 %.
- **Tail rotor** (55 Hz, its own pulse waves), **gearbox** (mesh tones near 535 Hz and 2.5 kHz: estimated, no tooth
  counts were at hand), **turbine** (a triangle at the 7th order of N1, band-passed; the exhaust's low-passed noise
  with torque), each with its directivity (the exhaust behind, the intake whine ahead, the tail rotor to the side
  and behind, the gearbox and the structure in the seat).
- **Inside**: the thump through a structure path (low-passed at 150 Hz, +6 dB shelf at 70 Hz), everything airborne
  through the canopy (low-pass 1.9 kHz); **outside**: inverse distance from 30 m, the air's absorption (a low-pass
  where `2e-9 f^2 d` = 3 dB: 7 kHz at 30 m, 2 kHz at 330 m), the pan from the camera, Doppler per disc (a tandem's two
  rotors beat on a pass), each disc's own distance.

**Driven by** (program, `sound.rs` `huey_voice`): `HueySim`'s rotor speed, N1, torque (psi / 50), thrust over
weight, horizontal airspeed, vertical speed, `nz`, `vib`; the camera's position in the aircraft's frame (its
quaternion conjugated), the aircraft's velocity against the listener's (the camera's, smoothed), the camera's right
vector for the pan; `inside` and `on` as the JS computes them for the flown Huey; a parked Huey is on within 1.2 km
(its own distance law replaces `huey_on`'s 220 m fade). The JS's low rotor rpm horn is kept (a small square
oscillator in the program, the JS's pattern). `NGC_SOUND=js` plays `Sfx::huey` instead, exactly as before.

### The proof

`lab <dir> native` against the recordings (bands in dB re the whole; modulation of the 400 Hz - 4 kHz band). The
rows marked "first" are the rotor commit (ddb64706); the others are after the orchestrator's note (the chopped band's
edges rolled off, the chop above 3 kHz, the 3rd harmonic):

| | Bands 20-60 / 60-250 / 250-2k / 2k-8k / 8k+ | Air modulation at x1 / x2 / x3 | LUFS |
|---|---|---|---|
| UH-1 recording, hover (2-18 s) | -7.7 / -2.6 / -5.6 / -24.5 / -59.9 | **0.62 / 0.31 / 0.26** | (camera) |
| JS, hover 30 m | -3.5 / -5.6 / -8.0 / -9.2 / -33.5 | 0.16 / 0.18 / 0.17 | -40.5 |
| native first, hover 30 m | -7.2 / -1.9 / -7.9 / -22.7 / -49.6 | 0.65 / 0.30 / 0.08 | -25.4 |
| **native, hover 30 m** | -7.0 / -1.7 / -9.2 / -20.4 / -34.9 | **0.59 / 0.44 / 0.26** | -25.7 |
| JS, seat | -4.6 / -5.3 / -5.0 / -13.7 / -55.4 | 0.18 / 0.20 / 0.19 | -44.1 |
| native, seat | -4.6 / -2.4 / -11.8 / -22.7 / -64.2 | 0.33 / 0.26 / 0.15 | -25.6 |
| native, seat, descending turn | -4.7 / -2.4 / -10.6 / -26.7 / -66.8 | 0.58 / 0.51 / 0.41 | -21.8 |
| CH-46 recording (20-60 s) | -11.5 / -2.9 / -3.9 / -23.0 / -26.9 | 0.18 / **0.20** / 0.10 (13.2 / 26.4 / 39.6 Hz) | (camera) |
| JS CH-46, 30 m | -21.1 / -12.8 / -6.7 / -2.5 / -7.9 | 0.08 / 0.07 / 0.07 | -38.8 |
| native CH-46, 30 m | -6.8 / -1.2 / -16.5 / -16.8 / -43.4 | 0.05 / **0.24** / 0.03 | -26.7 |

- **The UH-1H's chop matches the recording** at the blade rate and its 3rd harmonic (0.59 and 0.26 against 0.62 and
  0.26), the 2nd is deeper (0.44 against 0.31); the JS's was a quarter as deep and the same at every harmonic. The
  band shape is within 3.6 dB of the recording's in the four bands that carry energy (the JS's was 15 dB too bright
  in 2-8 kHz); the native voice has more above 8 kHz (-34.9 against -59.9: the recording's camera and codec cut
  there, the native's air hiss does not; the user's ears decide).
- **The orchestrator's note** (two ruled edges in the first picture, near 250 Hz and 3 kHz): the wash is now one
  gentle low-pass (1.2 kHz, Q 0.5, 12 dB an octave) on a 60 Hz high-pass, with a faint band above 2.5 kHz chopped by
  the same gate, so the striations reach 10 kHz in `rotor-native-hover-30m.png` and no edge is left at 3 kHz but the
  gearbox's thin 2.5 kHz line. The edge near 300 Hz that remains in both pictures, the recording's too, is the
  analyser's: its spectrogram joins an 8192-point transform below 300 Hz to a 1024-point one above.
- **The CH-46's tandem**: the interleave puts the chop at twice the blade rate (0.24 against the recording's 0.20);
  the recording also has the single rotor's 13.2 Hz (0.18) where the native voice has 0.05.
- **The slap follows the disc** (tests/native.rs, `HeliOut`): hover 0.12; descending turn 0.79 (BVI 1.00); 60 m/s at
  the listener 1.17 (HSI 0.92, Doppler 1.21). In the seat the descending turn lifts the air chop from 0.33 to 0.58 and
  the whole by 4 dB.
- **Distance and inside**: 1 km away the voice is 29 dB under 30 m and low-passed to 1.2 kHz; `on = 0` silences it
  (tests/native.rs). The pass (`rotor-native-pass.png`) shows the whine's Doppler drop from 3.0 to 2.5 kHz and the
  slap's broadband striations while it comes at the listener, gone once it has passed.
- What it does not do: the whole-band envelope is sharper than the recording's (0.91 / 0.84 / 0.72 against 0.51 /
  0.38 / 0.21: a real rotor's pulses arrive smeared by the ground's reflection, not modelled); the gear-mesh tones are
  estimates.

Pictures (evidence/native-app-sound/): `rotor-ref-uh1-hover.png` (the recording, 3 s), `rotor-js-hover-30m.png`,
`rotor-native-hover-30m.png`, `rotor-native-hover-seat.png`, `rotor-native-start.png`, `rotor-native-pass.png`,
`rotor-native-descend-turn.png`, `rotor-ref-ch46.png`, `rotor-native-ch46-hover-30m.png`.

## 5. Weight and space (goal 3)

`ngc_audio::weight` (new) and `ngc_audio::mix` (new), on top of the ported modules (never inside them):

- **The master** (`mix::Master`, installed by the program unless `NGC_SOUND=js`): `Sfx`'s master bus +6 dB into
  Chromium's compressor set as a peak limiter (threshold -4 dBFS, no knee, ratio 20, 1 ms attack, 150 ms release, its
  6 ms look-ahead; its fixed make-up gain taken back by the trim), and **the space**: one convolver on an open
  ground's response made at start (a slap-back off a treeline at 0.41 s, a second at 0.93 s, a diffuse tail that
  darkens as it decays, 1.6 s). Every scenario's peak is under full scale (table: -0.9 dBFS at most; the deepest
  limiting 2.7 dB in `busy`; tests/native.rs fires everything at once: peak 0.88).
- **A gun's report** (`Weight::report`): the body (a falling sine and low-passed noise at the weapon's frequency: 95
  Hz for the M16A1, 78 the M60, 62 the M2, 38 the 105 mm), your own weapon's chest thump, the crack dulled by the air
  with distance, the sound **late by distance / 340**, and the place answering where the shooter is: open ground (two
  dull copies at 0.38 and 0.86 s and the space's tail), between buildings (five early reflections 12-80 ms), a steel
  deck (three ringing resonances). A tank gun outside adds a 22-32 Hz pressure push.
- **An explosion** (`Weight::blast`): the ground wave first (a 20-28 Hz rumble at distance / 1500 s, ahead of the
  air), then late by distance / 340 the pressure (52 to 26 Hz), the body (low-passed noise sweeping down to 70 Hz),
  the crack within 250 m, the **rolling boom** beyond 120 m (five copies of the body off the terrain, each later and
  duller), the debris falling within 120 m.
- **Diesels and tracks** (`weight::Engine`): one pressure pulse per cylinder per camshaft turn, each cylinder a
  little different (the half-orders: real sub-harmonics), the exhaust chopped by them, the knock; on tracks the links'
  clatter at speed / pitch and its irregular pattern. Specs: the M35A2's LDT-465 (six, four-stroke), the M60A3's
  AVDS-1790 (V12), the M113's 6V53 (V6 two-stroke).
- **Jets** (`weight::Jet`): the roar behind (peaking ~140 degrees off the nose), the afterburner's crackle (an
  irregular train of pops per engine, gating broadband noise), the fan's whine ahead, Doppler, distance; the
  catapult's stroke (the shuttle's thud, the run's rising rumble, the water brake's bang, the steam).
- **Budget**: the layers count the one-shots they started in the last second; above 120 they leave out the optional
  parts (a far report's copies, a blast's debris, most of its rolling).

### After: every scenario with the native sound

| Sound | Peak dBFS | RMS dBFS | Crest dB | LUFS (max) | Bands 20-60 / 60-250 / 250-2k / 2k-8k / 8k+ Hz, dB re the whole | Decay -20 dB, s | Modulation: largest (Hz), air band | at blade rate x1/x2/x3 (air) |
|---|---|---|---|---|---|---|---|---|
| busy | -1.3 | -22.3 | 20.9 | -19.8 (-16.6) | -7.5 / -2.1 / -10.3 / -10.7 / -14.9 | 0.08 | 0.41 at 2.0 |  |
| ch46-hover-30m | -11.7 | -29.5 | 17.8 | -26.7 (-25.2) | -6.8 / -1.2 / -16.5 / -16.8 / -43.4 | - | 0.30 at 10.2 | 0.05 / 0.24 / 0.03 |
| ch46-pass | -9.2 | -38.1 | 28.9 | -35.3 (-27.6) | -8.0 / -1.0 / -15.5 / -18.8 / -49.5 | 0.01 | 0.21 at 11.9 | 0.13 / 0.08 / 0.05 |
| explosion-40m | -3.0 | -26.8 | 23.7 | -19.3 (-15.4) | -1.5 / -9.7 / -8.0 / -15.3 / -35.8 | 0.74 | 0.09 at 1.2 |  |
| explosion-600m | -25.8 | -45.2 | 19.4 | -43.6 (-39.3) | -0.4 / -14.4 / -13.3 / -23.5 / -47.9 | 0.30 | 1.50 at 1.2 |  |
| heli-approach-out | -11.0 | -38.7 | 27.7 | -35.6 (-28.4) | -7.1 / -1.5 / -10.5 / -23.4 / -51.4 | - | 0.55 at 11.7 | 0.06 / 0.03 / 0.03 |
| heli-descend-turn | -3.0 | -21.6 | 18.6 | -21.8 (-19.5) | -4.7 / -2.4 / -10.6 / -26.7 / -66.8 | 0.01 | 0.58 at 10.7 | 0.58 / 0.51 / 0.41 |
| heli-hover-30m | -8.6 | -28.2 | 19.6 | -25.7 (-24.2) | -7.0 / -1.7 / -9.2 / -20.4 / -34.9 | 0.01 | 0.59 at 10.7 | 0.59 / 0.44 / 0.26 |
| heli-hover-seat | -6.7 | -25.4 | 18.7 | -25.6 (-23.9) | -4.6 / -2.4 / -11.8 / -22.7 / -64.2 | 0.01 | 0.33 at 10.7 | 0.33 / 0.26 / 0.15 |
| heli-pass | -10.0 | -36.7 | 26.7 | -34.2 (-27.2) | -7.1 / -1.7 / -9.4 / -21.5 / -41.9 | 0.01 | 0.28 at 12.7 | 0.23 / 0.12 / 0.06 |
| heli-start | -11.6 | -36.0 | 24.3 | -31.4 (-28.4) | -6.8 / -2.1 / -8.2 / -17.3 / -33.9 | 0.01 | 0.27 at 10.7 | 0.27 / 0.17 / 0.10 |
| hornet-cat | -1.4 | -19.0 | 17.6 | -15.5 (-12.9) | -7.5 / -8.6 / -3.1 / -8.2 / -13.6 | - | 0.04 at 58.0 |  |
| hornet-pass | -13.3 | -33.3 | 20.0 | -22.2 (-18.5) | -18.4 / -11.8 / -7.0 / -5.3 / -3.8 | 1.99 | 0.07 at 1.2 |  |
| huey-rocket-boom | -10.2 | -35.8 | 25.7 | -29.9 (-24.6) | -4.7 / -11.6 / -2.6 / -13.8 / -35.7 | 0.42 | 0.16 at 1.4 |  |
| m16-own-town | -1.4 | -27.3 | 25.8 | -19.5 (-18.5) | -15.8 / -1.4 / -13.1 / -8.5 / -12.5 | 0.04 | 1.31 at 1.4 |  |
| m16-own | -1.4 | -27.3 | 25.9 | -19.6 (-18.6) | -15.8 / -1.3 / -13.2 / -8.7 / -12.4 | 0.04 | 1.13 at 2.9 |  |
| m35-drive | -6.0 | -18.4 | 12.4 | -17.3 (-16.0) | -7.2 / -1.9 / -8.1 / -26.7 / -39.5 | - | 0.03 at 50.2 |  |
| m35-idle | -11.4 | -22.9 | 11.5 | -27.0 (-26.8) | -3.0 / -3.4 / -14.1 / -31.1 / -40.7 | - | 0.75 at 35.0 |  |
| m60-own-burst | -1.0 | -21.7 | 20.8 | -14.3 (-12.9) | -7.8 / -1.6 / -12.9 / -11.2 / -16.9 | 0.70 | 0.18 at 10.4 |  |
| m60a3-drive | -8.9 | -20.6 | 11.7 | -18.5 (-17.2) | -21.1 / -2.5 / -3.7 / -23.7 / -32.6 | - | 0.03 at 1.6 |  |
| m60a3-idle | -16.2 | -25.9 | 9.7 | -25.1 (-24.9) | -8.8 / -0.8 / -15.0 / -29.7 / -40.6 | - | 0.23 at 8.0 |  |
| rifle-300m | -31.0 | -58.7 | 27.7 | -49.3 (-48.3) | -31.1 / -0.9 / -10.5 / -10.1 / -35.3 | 0.04 | 1.74 at 2.5 |  |
| tank-gun-in | -0.9 | -21.9 | 21.0 | -24.0 (-14.7) | -1.5 / -6.4 / -12.5 / -32.8 / -30.2 | 0.36 | 0.12 at 5.1 |  |
| tank-gun-out | -0.9 | -21.4 | 20.4 | -16.3 (-11.7) | -2.3 / -4.5 / -14.4 / -16.7 / -22.2 | 0.89 | 0.17 at 8.0 |  |
| tomcat-ab | -7.3 | -21.7 | 14.3 | -17.9 (-16.6) | -15.4 / -8.4 / -2.4 / -6.4 / -17.4 | - | 0.04 at 19.9 |  |
| war-blast-40m | -3.1 | -26.2 | 23.0 | -19.3 (-15.4) | -1.5 / -12.5 / -6.8 / -15.2 / -32.1 | 0.77 | 0.08 at 1.2 |  |
| war-blast-600m | -25.8 | -44.6 | 18.8 | -44.1 (-40.1) | -0.3 / -19.4 / -13.5 / -25.2 / -47.8 | 0.30 | 1.20 at 1.2 |  |
| war-m16-150m | -24.9 | -56.1 | 31.1 | -43.4 (-43.1) | -27.3 / -6.6 / -5.4 / -3.5 / -13.3 | 0.04 | 1.52 at 2.0 |  |
| war-mg-150m | -23.0 | -48.7 | 25.7 | -38.5 (-37.1) | -20.3 / -4.0 / -5.9 / -5.2 / -14.3 | 0.60 | 1.05 at 10.0 |  |
| war-rifle-150m | -24.9 | -56.1 | 31.1 | -43.4 (-43.1) | -27.3 / -6.6 / -5.4 / -3.5 / -13.3 | 0.04 | 1.52 at 2.0 |  |
| war-tankgun-800m | -23.4 | -43.7 | 20.3 | -42.3 (-39.0) | -0.1 / -18.1 / -37.0 / -57.3 / -76.8 | 0.51 | 1.34 at 1.2 |  |

What changed (against section 3):
- **Your own M16A1**: 60-250 Hz from -3.2 to -1.3 dB of the whole (the body), integrated loudness -27.2 to -19.6 LUFS
  with the peak held at -1.4 dBFS; the reference M240 burst has its 250 Hz - 8 kHz bands a little louder than its
  body (-3.3 / -5.1 against -7.4): **the native report is the more "boomy" of the two by design; the user's ears
  decide whether by too much**. An M60 burst's decay 0.78 s to 0.70 s (the reference: 0.49 s).
- **Far fire**: a rifle at 150 m (the war's, now `m16` too: `war-m16-150m` was silent) and at 300 m is a thump with
  a tail: 20-60 Hz up, the crack's highs taken by the air, late by 0.44 / 0.88 s. The tank gun at 800 m, silent
  before (RwAudio's 500 m range), is now a 2.4 s-late thud (-0.1 dB in 20-60 Hz, -57 dB in 2-8 kHz).
- **Explosions**: at 40 m the decay goes from 0.24-0.42 s to 0.74-0.77 s, the 20-60 Hz band from -11.7 to -1.5 dB
  of the whole; at 600 m the ground wave arrives 0.4 s after the flash and the boom 1.76 s, rolling (picture:
  `weight-native-blast-600m.png` beside `weight-js-blast-600m.png`).
- **Vehicles**: the M35A2's idle from -38.3 to -27.0 LUFS with its firing pulses; the M60A3 idle -41.1 to -25.1, its
  60-250 Hz from -11.3 to -0.8 dB of the whole. **No reference of these engines was found** (the GM 6.2 L diesel's
  idle reads -5.5 / -2.5 / -8.0 / -24.5: the M35's native idle -3.0 / -3.4 / -14.1 / -31.1 is darker).
- **Jets**: the Hornet on the cat (afterburner, then the stroke) -24.9 to -15.5 LUFS, its 20-60 Hz from -14.9 to
  -7.5 dB of the whole; against the X-47B's launch (-23.5 / -6.5 / -2.1 / -8.4): the native has more low end (the
  stroke's thud and the run) and as much 250 Hz - 2 kHz.

Pictures: `weight-js-m16-own.png` / `weight-native-m16-own.png`, `weight-js-blast-600m.png` /
`weight-native-blast-600m.png`, `weight-native-war-m16-150m.png`, `weight-native-busy.png`.

## 6. What is wired (goal 4)

| Source | Before (sound.rs at fd20d1c7) | Now |
|---|---|---|
| The flown UH-1H | `Sfx::huey` | the rotor voice (native) / `Sfx::huey` (js); the low rpm horn kept; door gun and rocket hits with weight |
| The parked UH-1H, from a vehicle or a jet | `Sfx::huey` with `huey_on` | the rotor voice, its own distance law within 1.2 km (native) |
| The M151 / M35A2 driven | WheeledAudio `own` | the same + the M35A2's diesel layer (native) |
| Another running wheeled vehicle (motorpool.js's `near` voice) | not made | **not wired** (no other vehicle runs in the program) |
| The M60A3 / M113 (driven, or running within 350 m) | ArmorAudio | the same + the diesel and track layer per tank, the 105 mm and the machine guns with weight (native) |
| The F/A-18A, the F-14A (flown, parked) | `Sfx::jet` / TomcatSound | the same + the jet layer and the cat's stroke (native); the camera's distance to a parked jet is taken from the JS's own fade, not measured |
| **The war's ground fight** | silent | `ngc_audio::field::Field` over RwAudio, CDX-034's binding (events in order, steps within 45 m, the listener at the camera); native: `m16` -> `rifle`, `m60` -> `mg`, `m203` -> `InfantryAudio::shot("M203")`, every event late by distance, shots and blasts with weight, far shots to 2 km (tank guns 4 km) |
| **The war's own explosions** (air war, ships: `WarFx::Blast`) | silent | `Weight::blast` at their place (native only; the JS's `war.js boomAt` is not ported, so `NGC_SOUND=js` keeps them silent) |
| **The war's jets** | silent | AirSound (the JS's module, both ways) from `Sim::aircraft()` |
| **The war's rotorcraft** (CH-46E, MV-22B, WASP) | silent | native: a rotor voice each for the nearest three within 2 km (their rotor speed from `RotaryView::rotor`, collective, N1, the camera in their frame by heading); js: RotorSound |
| The RUNAWAY's machines' loops (striders, hover tanks, MBTs: `RwAudio::loops`) | silent | **not wired**: `MachineView` does not hand over the servo / fan / drive speed and engine the module reads; asked of the war's agent below |
| The ships' engines and guns, the deck's crew, the voices and radio | silent | **not wired** (no module for ships' engines; the voices are Sol's and the radio's) |
| The player on foot | (no man on foot) | **driven** since ngc/native-footsound: `ngc_audio::onfoot` (CDX-034's whole binding: shots with weight and the place, impacts, mechanics, footsteps, the body each frame...); see docs/ngc1980/findings/native-footsound.md |

**What the program needs from others.** From the war's agent (`war.rs` / ngc-sim): a `MachineView` field per machine
with what `RwAudio::loops` reads (`servo`, `fan`, `charge`, the MBT's `drive.speed` / `engine`, its type), so the
machines can be heard; the war's projectiles passing the camera for `incomingCracks` (CDX-034). From the on-foot
agent: his `MarineSim` events and the body state each frame, in CDX-034's order, to call `OnFoot` (and through it the
rest of the infantry module's calls: impacts, footsteps, mech, aid, body).

## 7. The sound board (goal 5)

`--soundtest <name>` plays one scenario over and over on the running program's own context, native or the JS's
(`NGC_SOUND=js`); `sound::soundtests()` hands the same list to the test menu (one function, ready for
`testui::entry`). The scenarios (`ngc_audio::board::LIST`): `rotor-hover-30m`, `rotor-seat`, `rotor-pass`,
`rotor-descend-turn`, `rotor-start`, `ch46-pass`, `m16-open`, `m16-town`, `m16-deck`, `m60-burst`, `war-rifle-300m`,
`war-mg-150m`, `blast-40m`, `blast-600m`, `tank-gun`, `m35-diesel`, `hornet-cat`; each line of the list says what it
plays. (`--soundtest` turns the sound on in a `--shot` run.)

## 8. Costs on the audio thread

Lab, release build, 10 ms device blocks at 48 kHz, **on this machine shared with other agents' builds (load average
7-15 during the runs)**:

| Scenario | Nodes at most | Mean / worst per 10 ms block, native | The JS's sound, same scenario |
|---|---|---|---|
| UH-1H hover, from the seat | 84 | 0.23 / 1.4 ms | 0.07 / 0.2 ms (33 nodes) |
| own M16A1, four shots | 206 | 1.39 / 5.3 ms | 0.67 / 2.2 ms |
| the war: MG bursts at 150 m | 195 | 0.70 / 2.4 ms | 0.06 / 0.5 ms |
| explosion 600 m | 137 | 1.11 / 3.3 ms | 0.62 / 5.5 ms |
| **busy**: the Huey at 30 m, own M16 twice a second, the war's MG at 150 m continuously and a blast every second for 10 s | 487 | **3.4-3.6 / 7.7-11.3 ms** | 0.8-1.3 / 2.1-5.4 ms (128 nodes) |

In `busy` the families cost about the same each (left out one at a time: the rotor 0.2 ms, own fire 1.1, the MG 1.1,
the blasts 0.6 of the mean); the master's convolver ~0.3 ms while anything feeds it. **The worst block in `busy`
reaches the block's own length on this loaded machine**: on the user's PC, idle but for the game, it should be about
half. **The program, run** (`--war --warp 120 --sound --volume 0 --autofly --shot ... --frames 600 --priority high`, NGC_DEST=NGC-1980-native-sound, 8c436715): `sound: Speakers, 48000 Hz, 2 channels; 10.31 s played, loudest master peak 0.451`; `device callbacks 1030, worst render 1.85 ms, late 0, device errors 0, reopened 0`; `native; limiter -0.3 dB; UH-1H rotor voice: 20 m, slap 0.32 (BVI 0.23, tip Mach 0.70)`; the war was quiet near the pad in that picture (0 rounds, 0 machines in its census), so the war's sound was not exercised there; the report now has a line for it. It is the first thing to measure again in a run where the war fights near the camera (the report now says the device's
callbacks, the worst render and how many were late: the sweep's S6). Cut already: filters sweep only when the sweep
is wider than 3x (Chromium's biquad recomputes its coefficients every frame under automation), one-shots start on
whole frames (the buffer source's fast path), no panner when centred, the space's response 1.6 s, the war's M203
module made at the first M203, the budget above. tests/native.rs: no allocation on the audio thread (rotor, master,
layers).

## 9. What changed where

**In `ngc-audio`** (additions only; no existing tape goes through any of them; `cargo test -p ngc-audio` and `node
tools/golden/all.mjs audio/` (15/15) unchanged, nothing in native/golden modified): `src/rotor.rs`, `src/mix.rs`,
`src/weight.rs`, `src/field.rs`, `src/board.rs` (new modules, registered in `src/lib.rs`), `examples/lab.rs`,
`tests/native.rs`. No new node kind: the limiter is the crate's compressor, the distance delays are start times, the
Doppler is the oscillators' frequency and the buffer sources' rate.

**In the program**: `src/sound.rs` (the native set, the rotor voice, the war's sound, the board, one `tick` system
that keeps the clock and takes the device, the device reopened when lost, the callbacks' costs in the report);
`src/main.rs` (registration lines: `tick` / `board` / `war` before the other sound systems, `--soundtest`, the sound
on with `--soundtest`). No craft file was touched: every value used is already public (`HueySim`'s fields,
`Flight::sim`, `JetGame::voice`, `TomcatGame::voice`, the tanks' `fm`, `drive::sim_for_sound`, `WarHost::sim`).

**The sweep's items** (docs/ngc1980/SWEEP.md): 27 (S5) **done**: the error callback marks the stream lost, the device
thread drops it and reopens the default device at the context's rate, every 2 s until it can (not exercised: an
unplug is not scriptable here); 28 **done**: the device opens on its thread, the game starts silent and `tick` takes
the context when it comes; 29 (S4, the clock) **done**: `sound::tick` before every other sound system, none of the
craft systems keeps the clock any more; S4's other half (every source in earshot whatever the player sits in): the
parked Huey, both jets, the tanks within 350 m and the whole war are heard from any seat; a running jeep left behind
is not (no `near` voice). S2 (one rule of distance) **done for the war** (section 6) and for the layers; the ported
modules keep their own. S6 **done** (the report's `device callbacks, worst render, late, errors, reopened` line). S1
(a sample layer): **not done**: see Improvements. S7 (the cockpit as a room) partly: the Huey's inside / outside is
the rotor voice's; canopy and doors are not read.

## Native departures

| What the JS does | What the native build does | Why | The JS's way back |
|---|---|---|---|
| `Sfx::huey`: noise gated by a pulse train, a low "wop" of low-passed noise, the T53's whine and its harmonic, exhaust, wind, a sawtooth tail rotor, all through one low-pass in the cockpit; level by `huey_on` (0 beyond 220 m), no direction, no Doppler | `ngc_audio::rotor::RotorVoice` (section 4) for the flown and the parked UH-1H | the user asked for blades that chop the air; the JS's chop is a quarter of a real Huey's | `NGC_SOUND=js` |
| no master processing: `Sfx`'s master (0.5) to the device, which clips at full scale | `mix::Master`: +6 dB, Chromium's compressor as a limiter, the shared space (section 5) | headroom for weight without clipping; a place for reports to answer in | `NGC_SOUND=js` |
| a gun is its module's synthesis, on time at any distance (RwAudio), or its own delay (the infantry's) | the weight layer on every own and war shot: body, chest, air, late by distance, the place; far shots to 2 km | "boomy and realistic"; one rule of distance (S2) | `NGC_SOUND=js` |
| explosions: a burst, on time, no low end | the weight layer: ground wave, pressure, body, rolling boom, debris | the same | `NGC_SOUND=js` |
| diesels and tracks: the modules' oscillators | plus the firing-pulse layer with sub-harmonics and the track clatter | the same | `NGC_SOUND=js` |
| jets: `Sfx::jet` / TomcatSound | plus the roar / crackle / whine layer and the cat's stroke | the same | `NGC_SOUND=js` |
| the war's Marines' `m16` / `m60` / `m203` are silent (rwaudio.js knows no such ammo) | `rifle` / `mg` in RwAudio; the M203 through the infantry module | decided by the orchestrator (findings native-audio section 5) | `NGC_SOUND=js` |
| the war's ground fight in the JS plays every event at once | held until distance / 340 s; a shot's or blast's RwAudio burst beyond 150 m left out (the weight layer alone) | one rule of distance | `NGC_SOUND=js` |
| the war's rotorcraft: RotorSound | the rotor voice for the nearest three within 2 km | the rotor for every helicopter | `NGC_SOUND=js` |
| the parked Huey fades to 0 at 220 m | the rotor voice's own distance law to 1.2 km | a helicopter is heard far | `NGC_SOUND=js` |

## Improvements

**Done here**: the rotor that chops (section 4) for the UH-1H and the war's CH-46E / MV-22B / WASP; weight and space
on every gun, blast, diesel, track and jet the program plays; the war heard (ground fight, explosions, jets,
rotorcraft); a master that cannot clip; one clock and a device that comes back; a sound board; instruments that
measure sound against recordings.

**Seen and not done**, with what each would take:
- **A sample layer for the transients** (S1): the M240 range video (public domain, US Army) has clean single bursts at
  close range; cut into a few one-shots with their tails it would be a licence-clean sample layer for the 7.62 mm, and
  DVIDS has others. It needs a sample player (a buffer source per shot is already in the graph), a curation pass with
  ears, and rows in CREDITS.md: a day's work once the user has said what the synthesis lacks.
- **The ground's reflection** for every outside source (a delayed, filtered copy by the heights of source and
  listener: the comb that makes a far helicopter "phase"): a delay line node in ngc-audio (a new kind) or a second
  voice per source; it would also smear the rotor's pulses as the recording's are (section 4's "what it does not do").
- **Priority and voice stealing** across all one-shots (today a per-layer budget): one count of live nodes from the
  renderer (`live_nodes()` is the renderer's; the context would need it published) and a rule for what goes first.
- **The machines' loops and the ships**: the war's views do not hand over what RwAudio reads (section 6); no module
  exists for a ship's engines, its guns firing or the carrier's deck noise: each would be a new native voice.
- **Canopy, doors, hatches** (S7): the Tomcat's canopy, the Huey's doors, a tank's hatch are states the crafts have;
  each is a gain and a filter in the inside path.
- **The camera's distance to a parked jet** is taken from the JS's fade, not measured: the jet modules' callers in
  jet.rs / tomcat.rs would need to publish the aircraft's position (one getter each).
- **The gear-mesh tones** are estimates: the UH-1H's transmission tooth counts (TM 55-1520-210-23) would give them
  exactly.
- **Loudness between scenes**: the seat at -25.6 LUFS, own fire at -19.6, an F/A-18 on the cat at -15.5; whether the
  jets should sit lower is for the user's ears (the listening script asks).

## 10. For his ears: the listening script (ten minutes)

Start each from the desktop build (`ngc1980.exe` with the arguments given), headphones or speakers at a fixed volume.
After each, say for each sound: **too much / too little / wrong character** (and what it reminds you of). Then the
same with the JS's sound: set `NGC_SOUND=js` before starting (`set NGC_SOUND=js` in the command prompt) and run it
again.

1. **The rotor, outside** (2 min): `ngc1980.exe --soundtest rotor-hover-30m`, then `--soundtest rotor-pass`. You
   should hear a deep, even "wop-wop-wop" about eleven times a second, the air itself chopped (not a hiss behind a
   thump), the tail rotor's buzz under it, the turbine's whine from the front; on the pass a crack ahead of the
   helicopter as it comes, the pitch dropping as it goes by. Tell us: is the chop the right speed and weight; is the
   crack too sharp or too soft; is the hiss on top too much.
2. **The rotor, in the seat** (2 min): `--soundtest rotor-seat`, then `--soundtest rotor-descend-turn` (8 s hover,
   then the descending turn). You should feel the thump more than hear it, the whine of the gearbox above you, and
   in the turn the blades starting to slap. Then fly the Huey (`ngc1980.exe`: Shift raises the collective; a fast pass,
   a descending turn, a flare). Tell us: does the slap tell you what the disc is doing; is the cabin too dull.
3. **Guns** (2 min): `--soundtest m16-open`, `m16-town`, `m16-deck`, `m60-burst`. You should hear a report with body
   (a punch in the chest, not just a crack), and the place answering: a slap-back about 0.4 s later in the open, a
   tight flutter between buildings, a ring on the deck. Tell us: too boomy, too thin; is the echo believable.
4. **Distance** (1 min): `--soundtest war-rifle-300m`, `war-mg-150m`, `blast-40m`, `blast-600m`. Far shots should be
   thumps with a tail, late; the near blast a push then debris; the far blast a felt rumble first, then a rolling
   boom 1.8 s later.
5. **Machines** (2 min): `--soundtest tank-gun`, `m35-diesel`, `hornet-cat`; then drive the M60A3 (`ngc1980.exe
   --drive m60`). The tank gun should be felt; the diesel should knock and pulse, not hum; the Hornet's afterburner
   should crackle behind, and the cat stroke end in a bang.
6. **The war** (1 min): `ngc1980.exe --war`, fly towards the fighting. The Marines' rifles and machine guns should now
   be heard, late by distance; explosions should boom; helicopters in the war should chop like yours.
7. **The man on foot** (2 min; docs/ngc1980/findings/native-footsound.md): first `--soundtest foot-walk-grass`, then
   `foot-walk-deck`, then `foot-mag`. Then `ngc1980.exe --foot`: move (W; Caps Lock for the quick-time walk) 20 steps
   along the road, sprint (Shift+W) a few, crouch (C), go prone (Z), stand (X), aim (right button; Shift holds the
   breath), fire five single shots (left button), switch the selector (B), work the charging handle (O), reload (R).
   You should hear: each footstep, about two a second at a walk (a soft scuff on grass or dirt, a sharper tap on the
   road, a ring on the ALBATROSS's deck), and running the kit rattling with them; a rustle and clink at each stance
   change; your breath (a soft in-and-out, louder and faster after running, gone while you hold it down the sights)
   and, when you are blown, your heart; each shot with a punch in the chest, the buffer spring's twang after it and the
   open ground answering about 0.4 s later (between buildings a tight flutter, on the deck a ring); where your
   rounds land, a dull thud on soil, a crack on concrete, a ring on steel; the reload as clicks in order: the magazine
   out, the old one dropped, the new one in, the bolt released (or the charging handle); the selector a small click. Getting into a vehicle (F1 -
   F5) the breath should stop. Tell us: are the steps too loud or too quiet against the shots; does the breath get
   in the way; is anything missing from the reload.

What to tell us: for each step, the one thing that sounds most wrong, and whether `NGC_SOUND=js` sounds better
anywhere.
