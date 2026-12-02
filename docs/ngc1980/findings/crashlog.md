# crashlog: always-on crash / error log (2026-11-02)

Jay Jay, 2026-11-02 evening: "add logging to the game for purpose of error codes and crash logs, I just had a weird crash and it could only run at 60 fps".

## What
- `game/js/crashlog.js` (classic script, loaded by `game/index.html` before `main.js`, so a failed module load is logged too). Ring buffer of 400 lines, saved to `localStorage.tz_crashlog` every 5 s and on every urgent entry; a `tz_crashlog_live` flag set at boot and cleared on `pagehide` detects a run that died (tab crash, GPU reset, kill, power loss): the next load keeps that log as `tz_crashlog_prev`, logs **E09 UNCLEAN** and prints a red line under the GPU line on the title screen.
- **F9** (any time) downloads current + previous log as `ngc1980-crashlog-<date>.txt` (Opera GX: lands in Downloads).
- Codes: E01 ERROR, E02 REJECT, E03 CONTEXTLOST (E03R restored), E04 CONSOLE (console.error), E05 BOOT (no first frame in 20 s), E06 LONGTASK (>= 500 ms; >= 2 s urgent), E07 LOWFPS (< 20 fps for 5 s), E08 MEMORY (heap > 90 % limit), E09 UNCLEAN, **W01 FPSCAP** (steady 60 or 30 fps at full dynamic resolution for 10 s: GX Control limiter, 60 Hz display, power saving or the integrated GPU), I00 INFO (UA, screen, GPU string + webgl1/2, state changes, fps/heap sample every 5 s).
- `main.js` fps line hands `window.__crashlog.fps(fps, pixRatio, G.state, G.mode)` once a second (one line).
- Urgent entries are also posted to `/__log` when served from loopback: `tools/serve.mjs` appends to `tools/runs/client-log.txt`; `tools/snap.mjs` now answers `/__log` too and keeps the lines in the run folder as `client-log.txt` (before this, headless runs 404ed the post = console error).
- Typing in `game/types/globals.d.ts` (`Window.__crashlog`). Types 553 = baseline, syntax 792/792, smoke 5/5 (`tools/runs/2026-11-02_20-35-20-smoke`, its client-log.txt shows E06/E07 lines from SwiftShader at 2 fps, as expected).

## On the 60 fps crash
Not diagnosed yet (no log existed). Next time: F9 right after, or read the title-screen line after the reload. A hard 60 fps cap with the game not GPU bound is almost always GX Control's FPS limiter or the browser on the integrated GPU; the W01 line plus the I00 GPU line tell which.

## OPEN
- A `?crashlog` page view (in-game list) instead of the download only.
- XR: the F9 key is not reachable in the headset; the pause menu could get a "save log" entry.
