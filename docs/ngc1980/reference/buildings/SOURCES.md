# Building references (ngc/look-buildings-2)

Subject: the 1980 built world of the archipelago: village houses, the home base's HQ bunker / fuel farm / depot /
radar site, the barracks huts, and WESTGATE AFB's permanent buildings and revetments. No image was downloaded or
committed; the table holds the pages read and the measurements taken from them. The air base's own standards and
dimensions are in `../airbase/SOURCES.md` (FAA / DoD public-domain standards, the SAC double-cantilever hangar type).

| # | Source | Licence | What it gave |
|---|---|---|---|
| 1 | War Department TM 5-9601 "Barracks, Portable, Sectional, All Wood, Insulated, 20 by 48 ft" (June 1944), govinfo.gov GOVPUB-W-9663b81993c671984e41e06932946b4b | US government work, public domain | The 20 x 48 ft theatre-of-operations hut footprint (6.1 x 14.6 m) the depot quonsets and the barracks huts use (`interiors/rooms.js QUONSET`, `structures.js quonsetF`) |
| 2 | Naval History and Heritage Command, Seabee Museum online reading room: "Quonset Hut Manuals" (US Navy Steel Arch Rib Hut 20' x 48', northern and tropical designs, 1944-1952 erection manuals) | US Navy publications, public domain (page could not be fetched on 2026-11-02, ECONNREFUSED; cited from the search listing) | The Stran-Steel arch-rib hut: 20 ft span, 48 ft length, corrugated sheet in lapped courses on arch ribs, plywood end walls; the later type on 4 ft knee walls (the game's 1.2 m knee, `QUONSET.knee`) |
| 3 | Rogers, "Quonset Huts" (Missouri S&T course notes, web.mst.edu) and Wikipedia "Quonset hut" (CC BY-SA, text only) | Course notes copyright (measurements only); CC BY-SA text | The original 16 x 36 ft hut on an 8 ft radius; the standard 20 x 48 ft hut; a semicircular section of 10 ft radius at the standard span (the game's R = 3.05-3.1 m) |
| 4 | FM 5-15 Field Fortifications (1968 edition scan, ciehub.info/ref/FM/5-15_1968.pdf; the 1972 edition, superseded by FM 5-103 in 1985) | US Army, public domain | Sandbag walls in stretcher bond, header courses, the bags laid with the choke to the inside; a filled bag ~0.56 x 0.36 x 0.15 m (the game's `bagWall`: 0.56 m bags on 0.15 m courses) |
| 5 | Wikipedia "Hesco bastion" and HESCO company history (CC BY-SA text; company pages copyright) | text only | **HESCO Concertainer was invented in 1989 and first used militarily in the 1991 Gulf War.** It does not exist in 1980: the plan's "HESCO with soft bulges" is replaced by filled sandbag walls (the pillow shading is `renderkit/detail.js` BAG / the bag geometry in `structures.js`) and earth-filled corrugated-steel bin revetments |
| 6 | USAF / US Army Vietnam-era bin-type aircraft revetments (TM 5-302 Construction in the Theater of Operations series, the Armco "Bin-Type Revetment" as built at Bien Hoa / Da Nang / Phu Cat 1966-70; public-domain USAF photographs on af.mil and the National Museum of the USAF) | US government, public domain (measurements from the author's reference knowledge of the type) | Two corrugated-steel skins 3-4 ft apart filled with earth, 12 ft high, in a U round one aircraft bay; the game's `airbasemesh.js revetment`: 1.2 m bins, 3.6 m high, 20 x 24 m bays, three in a transient row behind WESTGATE's ramp |
| 7 | 1950s-60s USAF permanent construction (base operations, squadron operations, fire stations): Air Force Civil Engineer Center historic building context studies and HABS/HAER records (LoC, public domain) | PD | Concrete-block / brick masonry with steel horizontal-slider windows on concrete sills, flat roofs with parapets, concrete canopies over double glazed doors; fire stations with four apparatus bays under roller doors and a hose-drying tower. The game's `blockF / fireF / shedF / towerF` |

## Dimension table (as built)

| Item | Real (source) | Built |
|---|---|---|
| Quonset / barracks hut | 20 x 48 ft, 10 ft radius arch (#1-#3) | 6.1 x 14.6 m, R 3.05 m (huts: on a 1.2 m knee wall), 16 strips in 8 lapped courses, 28 mm laps |
| Sandbag | ~22 x 14 in filled, 6 in course (#4) | 0.56 x 0.36 x 0.15 m, stretcher bond, every bag a six-sided pillow with tucked ends |
| Bin revetment | 12 ft walls, 3-4 ft bins (#6) | 3.6 m walls, 1.2 m bins, earth tops, stiffeners every 3 m |
| Base offices | two floors, 3.4 m window pitch, steel sliders 1.8 x 1.5 m on concrete sills (#7) | the same, every window in a 0.16 m reveal (arch.js WD), frames 0.10 m back, glass 0.13 m |
| Apparatus bay door | 20 ft wide, 16-17 ft high roller doors (#7) | 6.2 x 5.2 m, recessed 0.35 m, 0.33 m slats |
| Village house (unchanged sizes) | models.js: eaves 2.8 m a floor | the same footprints and door positions as rooms.js (the interiors line up) |
