
## Sound, second pass (crate `ngc-audio`, which exists)

Worktree `/home/jayjay/thrust-zarch/.claude/worktrees/native-audio2`, branch `ngc/native-audio2` (created from the current `ngc/native`). Findings file: continue `docs/ngc1980/findings/native-audio.md` (read it first, whole: the recorder, the renderer, the A/B numbers against Chrome, the hand-over between the threads, "what the next agent should do first"). Exporters: `tools/golden/audio/<module>.mjs` on `_support/script.mjs`; goldens: `native/golden/audio/`.

**State.** The engine is merged and the UH-1H is heard in the program (`native/app/ngc-app/src/sound.rs`: the renderer on the default output device, the context at the device's rate). Ported: audio.js `Sfx`, rotorsound, airsound, tomcatsound, sr71sound, c130audio. Against Chrome the UH-1H is at -115 dB; ramp-driven oscillators are only at about -80 dB, a constant source started after its ramp at -19 dB, the compressor at -27 dB.

**Goal, in order:**
1. **The renderer's ramps as Chromium computes them** (`ProcessLinearRamp`, `ProcessExponentialRamp`, as `ProcessSetTarget` already is; read Chromium's source, BSD-3, and say which file and revision): the sweeps, the one-shots and the Tomcat should come to about -115 dB. Then Chrome's "a source's params are computed only while it plays" if the remaining modules need it.
2. **The remaining sound modules**, each with its tape golden and its A/B number: `units/wheeled/wheeledaudio.js` (126 lines), `units/armor/armoraudio.js` (151), `rwaudio.js` (124), `units/defence/sound.js` (70), `airliftaudio.js` (67), the audio inside `lcm8.js` and `interiors.js`. For each, the struct the program fills each frame and from which simulation state (name the `ngc-ground` / `ngc-war` / `ngc-naval` fields).
3. **The compressor**, as close to Chrome's as its use in the game needs (the infantry's audio uses it and the convolver: that module is another agent's, but the nodes are yours). State the A/B number before and after.
4. **What the program asks for:** a way to change the sample rate's assumptions nowhere (the program makes the context at the device's rate: check every module for a hidden 48,000 and list any), a master volume the program can set, and a listener-relative gain and pan helper if the JS has one (the program has only the Huey's own sound, at full volume, wherever the camera is).

`voice/**`, the speech bank and `infantryaudio.js` are another agent's: do not touch them. Engine-free as before: no audio device.

**Report additionally:** the A/B table again, whole, with the first pass's numbers beside the new ones; anything in the renderer that changed the samples of a tape already checked.
