# NGC-1980: the native Rust version (public snapshot)

This branch is a snapshot of the native Rust port of NGC-1980 as it stood on 2026-11-23 (development commit
`9a574fec`), published on 2026-12-02 as a single commit without the development history.

- The Rust workspace is in `native/`: engine-free crates that reproduce the JavaScript game's simulation and are
  proven against recorded traces (`native/golden/`), and the program `native/app/ngc-app` (Bevy 0.19.1, built for
  Windows: `cargo build -p ngc-app --release --target x86_64-pc-windows-gnu`). The contract of the port is
  `docs/ngc1980/NATIVE.md`; the state of each area is in `docs/ngc1980/findings/`.
- The JavaScript game in `game/` is the reference the port is measured against.
- Third-party material and its licences: `docs/ngc1980/CREDITS.md` and the `SOURCES.md` file of each folder in
  `docs/ngc1980/reference/`.

**Left out of this snapshot, on purpose:**

- `docs/ngc1980/evidence/` (about 1.3 GB of working pictures: proof sheets, before / after pairs). Links to it from
  the README and from the findings do not resolve here.
- `game/img/sr71/` (the JavaScript game's SR-71 cockpit panel pictures), because they were made from a flight
  manual whose cover limits its distribution. The JavaScript SR-71 cockpit shows blank panels without them; the Rust
  program does not use them (its cockpit is built as geometry from public-domain museum photographs).

Some dimensions and panel layouts in the code were first measured from manuals that turned out to carry a
distribution limit (the F/A-18 front cockpit layout, parts of the SR-71, the AH-1T's outline). No page of those
manuals is in this snapshot; the affected data is marked in the sources files and is being re-measured from open
drawings and photographs.
