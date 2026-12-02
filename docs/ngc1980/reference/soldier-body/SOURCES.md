# Sources: the soldier body (soldier-body1)

Downloads are fetched by `native/tools/soldier/fetch.py` from `native/tools/soldier/sources.json` (URL, licence,
SHA-256) into the gitignored `native/tools/blueprint/src/soldier-body/`. Only CC0 / CC BY / MIT / public domain.

## Assets that enter the model

| File(s) | Source | Licence (where the text is) | What it gives |
|---|---|---|---|
| `mh/base.obj` (hm08 base mesh) | https://github.com/makehumancommunity/makehuman `makehuman/data/3dobjs/base.obj` | CC0 1.0: `LICENSE.md` part C in that repository (fetched as `mh/LICENSE.md`) | the body: 13,380 vertices of the `body` group, all quads, UVs; 125 joint marker cubes that place the bones |
| `mh/targets/*.target` (caucasian-male-young, universal male young muscle/weight, height max/min, ideal proportions) | same repository, `makehuman/data/targets/macrodetails/` | CC0 1.0 (same) | the young male shape; height solved to ANSUR 50th stature |
| `mpfb/rig.game_engine.json`, `mpfb/weights.game_engine.json` | https://github.com/makehumancommunity/mpfb2 `src/mpfb/data/rigs/standard/` | CC0 1.0 for the data: `LICENSE.ASSETS.md` in that repository (fetched as `mpfb/LICENSE.ASSETS.md`); MPFB2's code (GPL-3) is not used | the 53-bone game skeleton (UE-style names) and its skin weights for this mesh |
| `sa/skins/young_caucasian_male/*` | MakeHuman system asset pack `makehuman_system_assets_cc0.zip`, https://mirror1.makehuman.net/asset_packs/makehuman_system_assets/ (single members by HTTP range) | CC0 1.0 (pack name; MakeHuman `LICENSE.md` part C covers textures and MHCLO assets) | the skin's colour texture (2048² painted, eyebrows-free face) |
| `sa/eyes/high-poly/*`, `sa/eyes/materials/brown_eye.png` | same pack | CC0 1.0 (same; the .mhclo headers say "explicitly released as CC0 in september 2020") | eyeballs fitted to the head by their mhclo |
| `sa/eyebrows/eyebrow001/*`, `sa/eyelashes/eyelashes01/*` | same pack | CC0 1.0 (same) | eyebrow and eyelash cards with alpha |
| `sa/clothes/male_casualsuit03/*` (obj, mhclo, normal, ao) | same pack | CC0 1.0 (same; header in the .mhclo) | the shells of the coat-outside-the-trousers cut, re-made into the utility uniform (see findings) |
| `sa/clothes/shoes02/*` | same pack | CC0 1.0 (same) | first pass: the foot of the boot; second pass: only its list of the foot's skin to cull (the boot is now built by `boots.py`) |
| `mh/targets/measure-hips-circ-*.target`, `measure-bust-circ-*.target` (second pass) | MakeHuman repository, `makehuman/data/targets/measure/` | CC0 1.0 (MakeHuman `LICENSE.md` part C; header of each file: "explicitly released as CC0 in september 2020") | hips (and the waist again) fitted to ANSUR on the skin only; bust measured, not used |
| `ph/stretch_poplin_*_1k.jpg` | https://polyhaven.com/a/stretch_poplin | CC0 1.0 (https://polyhaven.com/license) | cotton poplin weave detail (the utilities were cotton/nylon rip-stop poplin) |
| `ph/fabric_leather_02_*_1k.jpg` | https://polyhaven.com/a/fabric_leather_02 | CC0 1.0 (same) | leather grain for the boots |

## Reference (shape, dates, measures; not in the model)

| File | Source | Licence / cover | What it shows |
|---|---|---|---|
| `usmc-tbs-1980-06-10.jpg` | https://commons.wikimedia.org/wiki/File:A-close-view-of-a-combat-ready-marine-officer-candidate-as-he-checks-the-backpack-a9513d.jpg (from picryl / NARA DoD series) | Public domain (USMC photograph, work of the US government); dated "Taken on 10 June 1980" | two Marine officer candidates of The Basic School, Quantico, in the field: ERDL green-dominant utilities, M1 helmet with the Mitchell cover green side out and a band, M1955 armor vest, ALICE nylon suspenders and ammunition cases (LC-1), canteen in cover, angle-head flashlight on the suspender, ALICE pack, M16A1 with web sling, black leather gloves, face paint |
| ANSUR 1988 men (`ansurMen.csv`) | https://tools.openlab.psu.edu/publicData/ansurMen.csv (Gordon et al. 1989, US Army Natick) | Public domain | the body's measures (table computed by the soldier0 job, `findings/native-soldier.md` part 3c) |
| FM 21-15 (15 Feb 1977), Care and Use of Individual Clothing and Equipment (second pass: cover and title page read again, no distribution restriction; pp. 18, 90-92 used for the DMS boot, the LC-1 layout and items) | https://ciehub.info/ref/FM/21-15_1977.pdf (soldier0 copy: `native/tools/blueprint/src/soldier/refs/fm21-15-1977.pdf`) | Public domain (US Army); cover and title page read by soldier0: no distribution restriction printed | the LC-1 equipment figures (pp. 89-91), helmet and cover, boots |

Values taken from copyrighted pages (none so far) would be listed here with the URL and the numbers only.
