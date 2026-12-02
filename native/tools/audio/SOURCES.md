# native/tools/audio: the reference recordings

References to measure the native sound against (docs/ngc1980/findings/native-app-sound.md, section 2). **None ships in
the game.** `fetch.mjs` downloads them into `src/ref/` (gitignored) with the User-Agent `texture-tools/1.0`; `decode.mjs`
turns each into a 48 kHz WAV in `src/wav/` through headless Chrome. The files are data: nothing in `src/` is ever run.

| Id | File page | Licence | Author / unit | Date | Description (from the file page, cut) |
|---|---|---|---|---|---|
| abrams-practice | https://commons.wikimedia.org/wiki/File:Australian_M1_Abrams_tank_conducting_target_practice_in_May_2017.webm | Public domain | U.S. Marine Corps video by Lance Cpl. Damion Hatch Jr. | 2017-05-06 | MOUNT BUNDEY TRAINING AREA, Australia An Australian Army M1A1 Abrams tank assigned to the 1st Armoured Regiment conducting target practice w |
| ch46-spie | https://commons.wikimedia.org/wiki/File:U.S._Marine_Corps_CH-46_Sea_Knight_SPIE_rig_over_St._Louis,_Missouri.ogv | Public domain | USMC | 2013 | USMC Sea Knight SPIE rig over Missouri: Footage of Marines demonstrating SPIE (Special Patrol Insertion/Extraction) rigging, after fast-ropi |
| detroit62 | https://commons.wikimedia.org/wiki/File:Detroit62.ogg | CC0 | Sixthstar (talk) | 2011-01-02 21:39 | Detroit 6.2L Diesel Sound |
| explosion10 | https://commons.wikimedia.org/wiki/File:Explosion_10.ogg | Public domain | tcpp | about two years ago | I made this two years ago. |
| f14-flyby | https://commons.wikimedia.org/wiki/File:F-14A_Tomcat_supersonic_flyby,_1986.ogv | Public domain | US-Gov | circa 1986 | A rerun (previous sparsely documented MOTD) of a flyby of an F-14A Tomcat (9.3s). |
| gunshots8 | https://commons.wikimedia.org/wiki/File:Gunshots_8.ogg | Public domain | aradlaw | 2009-01-17 | Title gunshots 8 Artist aradlaw Original mp3 data Length:0:06 minutes (95.34 KB) Format:MP3 Mono 44kHz 128Kbps (CBR) User tags Noise Type Si |
| heli-lake | https://commons.wikimedia.org/wiki/File:Helicopter_over_a_lake.ogg | Public domain | ezwa | 2008-11-12 | Title Helicopter over a lake Artist ezwa Original mp3 data Length:0:28 minutes (440.86 KB) Format:MP3 Mono 44kHz 128Kbps (CBR) User tags boa |
| m240-range | https://commons.wikimedia.org/wiki/File:M240_Machine_Gun_range_(955234).webm | Public domain | U.S. Army TSAE by Vincenzo Vitiello | Taken on 13 March 2025 | Paratroopers assigned to 173rd Airborne Brigade use a M240 machine gun to aim at targets during live-fire exercise conducted at Gasinci trai |
| uh1-helibucket | https://commons.wikimedia.org/wiki/File:2024-01-29_Huey_Helibucket.webm | Public domain | Philippine Air Force (PAF) | 2024-01-29 | Utilizing two Super Huey helicopters, Personnel from the 505th Search and Rescue Group, Philippine Air Force continue to battle the Wildfire |
| uh1-iroquois | https://commons.wikimedia.org/wiki/File:UH%E2%80%931_Iroquois.ogv | Public domain | Department of Defense | 1960 | Korai Huey változat bemutatása 1960-ban |
| x47b-launch | https://commons.wikimedia.org/wiki/File:X-47B_Completes_First_Carrier-based_Launch_(Short)_1.ogv | Public domain | U.S. Navy | 2013-05-14 | An X-47B Unmanned Combat Air System (UCAS) demonstrator launches from the aircraft carrier USS George H.W. Bush (CVN 77), May 14. George H.W |

Rejected after measuring or reading the file page: `UH–1 Iroquois.ogv` (narration and music over it), `Gunshots 8.ogg` (made in
Audacity from popped balloons, its page says), `F-14A Tomcat supersonic flyby, 1986.ogv` (its sound track does not decode
in Chrome).

```sh
node native/tools/audio/fetch.mjs
for f in native/tools/audio/src/ref/*.{webm,ogv,ogg}; do CHROME_PATH=... node native/tools/audio/decode.mjs $f native/tools/audio/src/wav/$(basename ${f%.*}).wav; done
node native/tools/audio/table.mjs <dir of WAVs> --png <dir>
```
