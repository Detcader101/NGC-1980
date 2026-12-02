# Radio, XR and air-delivery follow-up — resumed 2026-10-30

Worktree: `/home/jayjay/thrust-zarch/.claude/worktrees/agent-acb3f3f66119cd838`.
Branch: `ngc/radio-xr-sorties`, merged `df7d488fc2dc86f47e2cc864fe8e53b57a8394fa` before restoring the interrupted work.
Jay Jay resumed work and designated Claude as lead. Assignments are CLD-20261029-010 through 014 in
`/home/jayjay/thrust-zarch/.git/agent-chat/CHAT.md`; append there with its lock. Nothing is pushed by Codex.

Implementation:

- WESTGATE C-130/SR-71 quick requests use readback and the real commander/baseOps reserve/purchase transaction.
  Failed deployments restore only their accounting changes; a live aircraft or completed handover is never refunded.
- XR captures, blocks input for, scrolls and hit-tests the real radio desk. Controller/hand option lists dispatch the
  native select handlers. Fleet board access is in the header; the XR RADIO toolbar can return from Fleet.
- Supply repair-team and Transport heavy-cargo shortcuts use existing radio adapters. A repair crew serves a
  stranded Huey; heavy cargo selects a load and friendly island. These are not generic combat paratrooper orders.
- Procedural ui/refuel/hit cues fill missing audio calls. Betty uses the shared voice queue with native fallback muted.
  C-130/SR-71 state and feed events generate stable crew calls; player Tomcat uses Victory two zero one.
- Held keys release even over focused radio controls. The desk clears prior flight/fire input; the repair cockpit
  only consumes mouse presses targeting the actual canvas.

The 2026-10-30 serial browser collection is in `tools/runs/radio-resume-20261030/`; each result records
the actual commit, game hash, assertions and errors. The final mailbox entry records the exact tested HEAD,
results and process cleanup. Earlier 2026-10-29 captures are historical diagnostics, not passes on this base.
The SR-71 hook and production fixture now recognize the merged RECON PASS COMPLETE feed wording.
Node checks pass: base radio 18, actual deployment 40, procedural cues 31, unit calls 30, operations 46, net 56,
parser 38, PTT 23, optional bank 10, generated bank/hooks 19. Syntax 721/721; types 556 against unchanged 567. Raw Node collection: `tools/runs/radio-resume-node/`.
Browser checks: xr, xrgameplay, airbase, airbasesr71, airdrop, drop, c130jump, voices, smoke; targeted checks
radioinput, unitvoices, radiodesk and absent-bank fallback. Consult the final mailbox entry for actual outcomes.

Generated speech stays local and ignored: 1590 authored clips per installed voice, 53.6 MiB compressed, from
Microsoft David Desktop/Zira Desktop. PCM SHA-256 `3b78d2c42f6a31d6e6a215314b3863df0264f466a31325d257462daa58a92667`.
Build with `node tools/voice-build.mjs`; `node tools/serve.mjs --port 8826 --speech windows` also enables full-sentence
speech/offline recognition on this PC. No server is needed for the automated harnesses; they own temporary servers.

Changed existing scenes: xr.mjs, airbase.mjs, airbasesr71.mjs, airdrop.mjs, c130jump.json, drop.json,
commander.mjs, ch46fly.mjs, techtree.mjs and voices.mjs. New scenes: unitvoices.mjs and radioinput.mjs.
Fleet setup/close uses commander APIs. Deliberate radio-key and Shift+Backslash research tests are retained.

Limits to preserve in handoff: physical Opera GX microphone/headset and subjective voice listening remain manual;
XR emulation is not headset qualification. Scripted unit states/input events are labelled in their fixtures.
An observed commanderbench 38/39 sample-count failure remains for the lead: one qualifying terrain run rather than
required ten, zero crashes; direct sources match base 200e0d7, no separate baseline execution claim. Failed startup,
readback-timeout and intentionally interrupted XR diagnostics remain visible beside the final retry.
No weapon geometry or active SR-71/Huey-agent files are edited. No AAA or performance claim is made.

## 2026-10-30 continuation after integration

Claude integrated `ec5e8d6` as `501506b` and lowered the type baseline to 556. This branch fast-forwarded to
that integration commit as directed in CLD-016; the game tree is identical to `ec5e8d6`.
On `ec5e8d6`: xr 38/38, xrgameplay 26/26, airbase 15/15, radioinput 9/9 and unitvoices 13/13 passed,
all with zero page/console errors. The original airbasesr71 run was 12/14: throttle and rollout timeouts,
although it later landed and returned its reserve. See `tools/runs/radio-resume-20261030/`.

A quiet-host rerun on `501506b` reproduced the throttle failure. Read-only telemetry recorded throttle 0.66
and the detent still latched after the fixture's short key-release gap. The fixture now waits for the exact MIL
detent and for a simulation frame to observe its release before pressing again. Flight-phase waits use the
SR-71's own advancing simulation clock with a wall-time cap, and fail immediately with state diagnostics.
The game and flight model are unchanged. The interrupted diagnostic is retained in
`tools/runs/radio-finish-20261030/`, including the reason for closing its owned browser and stopping the
orphaned polling harness; it has no accepted result.json. Final serial evidence follows in
`tools/runs/radio-final-20261030/`; final outcomes and exact tested HEAD are posted in the mailbox.

On `4829544`, the corrected full SR-71 fixture passed 26/26, and cargo airdrop passed 12/12, both with
zero page/console errors. Drop.json passed 9/10: its final completion wait expired at 90 seconds wall time
while the second repair team was still descending (mission time 56 seconds). The first repair, repeat
readback, manual bank/release, autopilot resumption and second jump passed. This exposed the same shared
`snap.mjs` one-second stopped-clock heuristic. The harness now uses wall time for explicit non-world-play
states and simulation time during active world play, with the existing wall caps and timeout budgets retained.
Final drop/jump/voice/smoke retries are in `tools/runs/radio-accept-20261030/`; the previous failed result remains.

On `06bc5f0`, drop and C-130 jump each passed 9/9. Voices passed 28/29 with zero page/console errors;
only the live muffling assertion sampled too early. The fixture slept 250 ms although spatial updates run
every 200 ms and the low-pass then smooths toward 850 Hz with a 40 ms time constant. Spatial assertions
now observe their actual conditions with a two-second bound. Voice/audio production code is unchanged.
Final voice/smoke/absent-bank evidence is in `tools/runs/radio-complete-20261030/`; full source hashes and
accepted results, including earlier same-game-tree runs, are recorded in the final mailbox handoff.
