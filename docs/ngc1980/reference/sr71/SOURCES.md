# SR-71A references (ngc/look-sr71)

## The cockpit re-sourced from photographs (ngc/native-sr71cockpit1, 2026-11-23)

**The SR-71A-1 manual's release status, as found.** I looked for a statement by a releasing authority that lifts the
cover's export-control warning and limited-distribution statement: none found. The archive.org item and sr-71.org call
it "declassified" (sr-71.org: acquired June 2001, put online July 2001; its "about" page was down, HTTP 503, when
read); a facsimile publisher is quoted as saying some pages "were never declassified" and left them out. Declassified
is not the same as released for unlimited distribution: no government reading-room record, release notice or later
printing with distribution statement A was found (searched: the Air Force FOIA reading room and af.mil, which refuse
automated requests; DTIC and NASA's image and report servers returned nothing for the manual). **Status: unverified;
the manual stays unused.** The decision is the orchestrator's with the user.

**Photographs used for the native cockpit** (`native/crates/ngc-models-air/src/sr71pit*.rs`). Downloaded for
measuring only into `native/tools/blueprint/src/sr71cockpit/` (gitignored); none is committed or shipped. Fetched with
a generic User-Agent from Wikimedia Commons (licences as Commons states them, read from each file's page metadata).

| Id | File (Wikimedia Commons) | Licence | Author | Airframe, date | What it settles |
|---|---|---|---|---|---|
| **p11** | Lockheed SR-71A Blackbird, National Museum of the United States Air Force, ... forward cockpit, instrument panel detail.png (1920 x 1080) | Public domain (NMUSAF website, Cockpit360) | National Museum of the USAF, imagery by Lyle Jansma, Aerocapture Images | 61-7976, NMUSAF, 2015 | **The pilot's instrument panel, square-on: every centre and size in the new panel table** (scale 2165 px/m, see the findings) |
| p10 | ... cockpit, forward view.png | Public domain (same) | same | same | the panel's wings, the glare shield, the throttle quadrant and its EGT / inlet by-pass panels, the STAB AUG and AUTOPILOT panels |
| p12 | ... forward cockpit, left side.png | Public domain (same) | same | same | the left console's layout (quadrant, control panels, breaker panels) |
| p13 | ... forward cockpit, right side.png | Public domain (same) | same | same | the right console's layout (autopilot, comm panels, AC breaker panels) |
| p9 | Rear cockpit of SR-71A Blackbird '17975' (27262512962).jpg | CC BY-SA 2.0 (measure and credit, not shipped) | Alan Wilson | 61-7975, March Field Air Museum, 28 Feb 2016 | the RSO's forward panel: viewsight hood, display, the left column of dials and controls; the right console's lighting panel |
| p8 | Front cockpit of SR-71A Blackbird '17975' (27360035925).jpg | CC BY-SA 2.0 | Alan Wilson | 61-7975, 2016 | cross-check of the pilot's panel on a second airframe |
| p2 | SR-71 Systems operators cockpit, controls, instruments, ejection seat (4527964406).jpg | CC BY-SA 2.0 | Bill Abbott | museum airframe, 2010 | the RSO's tub, seat and consoles (sensors removed) |
| p3 | SR-71 Pilots cockpit, instruments, stick, ejection seat (4527966172).jpg | CC BY-SA 2.0 | Bill Abbott | museum airframe, 2010 | stick, seat, tub colours |
| p5 | SR-71 Cockpit (48927333707).jpg | CC BY 2.0 | Jonathan Cutrer | 61-7972, Udvar-Hazy Center, 2019 | cross-check (a third airframe) |
| p1 | SR-71 flight instruments.triddle.jpg | "Copyrighted free use" | Triddle (en.wikipedia) | 61-7971, Evergreen Aviation Museum | cross-check |
| p14 | 61-7975 Lockheed Blackbird SR-71A b Cockpit.jpg | CC BY 2.0 | kitmasterbloke (Flickr) | 61-7975, 2023 | cross-check |
| p6 | SR71 closeup.jpg (NASA EC94-42883-1) | Public domain (NASA Dryden) | NASA | SR-71B 61-7956 in flight, 1994 | the canopies and crew in flight (no panel detail) |

Not found: a US-government photograph of either cockpit square-on other than the NMUSAF set (NASA's image library has
no SR-71 interior; af.mil pages refuse automated fetches). The RSO's sensor panels are removed or blanked on every
museum airframe photographed, so **the RSO's consoles and the panels around the viewsight cannot be settled from open
photographs** (the findings mark each such row).

> **2026-11-17: the eleven figures of the SR-71A-1 flight manual (31 October 1986, change 2 1989) and the dev page's copy `game/dev/ref/sr71-panel.jpg` are no longer stored here.** A reference audit read the document's front matter:
> an export-control warning under the Arms Export Control Act and "Distribution authorized to U.S. Government agencies and their contractors" (22 November 1988). The manual is widely reported to have been declassified and published since; nobody here has verified a release that lifts those two notices: if one is found and cited, the figures may be stored again.
> The file list below called it public domain because it is openly hosted. This project's rule is that a document
> carrying a distribution statement other than unlimited release, or an export-control warning, is neither stored nor
> measured. The rows below are kept as the record of where earlier work came from; **the cockpit panel and console layouts (`tools/blueprint/sr71/panel-pilot.json`, `consoles.json` and the numbers ported from them) are to be re-sourced or the release verified** (NASA TM-104330's figures, the USAF three-view and the photographs in this folder are clean).


Files are public domain (US government works) or public-domain-marked, except the cockpit photos marked CC BY / CC BY-SA
(attribution per row; reference only, not shipped in the game). Fetched with a generic User-Agent.

| File | Source (URL) | Licence | Author / agency | What it shows |
|---|---|---|---|---|
| `usaf-sr71a-3view.svg` | https://commons.wikimedia.org/wiki/File:Lockheed_SR-71A_3view.svg (original: af.mil art gallery, "Blackbird 3-view", http://www.af.mil/News/Art.aspx?igphoto=2000791546) | Public domain (USAF) | United States Air Force | Vector three-view (top, front, side): the shape master for the trace |
| `usaf-sr71a-3view-2x.png` | the SVG above rasterised at 2x (3708 x 2838) by `tools/blueprint/sr71/rasterize.mjs` | Public domain | (derived) | The traced image (`tools/blueprint/sr71/*.config.json`) |
| `sr71a-1-fig1-1-general-arrangement.jpg` | https://archive.org/details/0003756-lockheed-sr-71-03 (vol. 01, leaf 21, p. 1-5) | Public Domain Mark 1.0 (declassified USAF T.O.) | USAF / Lockheed, SR-71A-1 flight manual, 31 Oct 1986, change 2 31 Jul 1989 | Fig. 1-1 general arrangement and bay locator (sensor bays, antennas, the drag chute receptacle, bypass doors) |
| `sr71a-1-fig1-3-takeoff-thrust.jpg` | same item, leaf 23 (p. 1-7) | Public Domain Mark 1.0 | same | Fig. 1-3 take-off thrust per engine (J58 max AB vs KIAS and temperature); the J58 text |
| `sr71a-1-fig1-12-center-panel-forward.jpg` | same item, leaf 39 (p. 1-23) | Public Domain Mark 1.0 | same | Fig. 1-12 centre instrument panel, forward cockpit: TRACED for the pilot's panel (`tools/blueprint/sr71/panel-pilot.json`) |
| `sr71a-1-fig-aft-cockpit-panel.jpg` | same item, leaf 44 (p. 1-28) | Public Domain Mark 1.0 | same | Instrument panel, aft (RSO) cockpit: the layout reference |
| `nasa-tm104330-fig3-general-arrangement.png` | NASA TM-104330, T. R. Conners, "Predicted Performance of a Thrust-Enhanced SR-71 Aircraft with an External Payload", Dryden 1997, https://ntrs.nasa.gov/citations/19970019923 (page 6) | NASA, public use permitted | NASA Dryden | Fig. 3: length 107 ft 5 in, width 55 ft 7 in, minimum distance between tails 22 ft 9 in |
| `nasa-tm104330-fig10-accel-time.png` | same, page 11 | NASA, public | NASA Dryden | Fig. 10: time to Mach 3 / 70,000 ft from refuelling on the 450 / 500 KEAS schedules (FM validation) |
| `nasa-tm104330-fig11-envelope.png` | same, page 12 | NASA, public | NASA Dryden | Fig. 11: flight envelope with the 450 KEAS climb path; the max weight / dry weight / reserve text |
| `photo-61-7964-beale-1981-08-02.jpg` | https://commons.wikimedia.org/wiki/File:SR-71A_in_flight_near_Beale_AFB_1981.JPEG (DoD DF-ST series, 2 Aug 1981) | Public domain (US DoD) | US Air Force | 61-7964, 9th SRW, near Beale AFB: THE configuration and markings pinned (U.S. AIR FORCE, insignia on the fuselage and left upper wing, 17964 on the fin, 964 on the nacelle) |
| `photo-61-7979-takeoff-beale-1981-08-02.jpg` | https://commons.wikimedia.org/wiki/File:SR-71A_taking_off_from_Beale_AFB_1981.JPEG | Public domain (US DoD) | US Air Force | 61-7979 taking off, Beale, 2 Aug 1981: afterburners, gear, markings of the period |
| `photo-61-7974-kc135q-1983.jpg` | https://commons.wikimedia.org/wiki/File:Boeing_KC-135Q_refueling_SR-71.JPEG | Public domain (US DoD) | US Air Force | 61-7974 approaching a KC-135Q (59-1513), 1983: the refuelling receptacle area, left side |
| `sr71a-1-fig1-13-side-panels-forward.jpg` | same SR-71A-1 item (vol. 01), leaf 40 (p. 1-24) | Public Domain Mark 1.0 | USAF / Lockheed SR-71A-1 | Fig. 1-13 instrument side panels, forward cockpit: panel art (ngc/sr71-fix) |
| `sr71a-1-fig1-14-left-console-forward.jpg` | same item, leaf 41 (p. 1-25) | Public Domain Mark 1.0 | same | Fig. 1-14 left console, forward: throttle quadrant, panel art |
| `sr71a-1-fig1-15-right-console-forward.jpg` | same item, leaf 42 (p. 1-26) | Public Domain Mark 1.0 | same | Fig. 1-15 right console, forward: panel art |
| `sr71a-1-fig1-18-left-console-aft.jpg` | same item, leaf 45 (p. 1-29) | Public Domain Mark 1.0 | same | Fig. 1-18 left console, aft cockpit: panel art |
| `sr71a-1-fig1-19-right-console-aft.jpg` | same item, leaf 46 (p. 1-30) | Public Domain Mark 1.0 | same | Fig. 1-19 right console, aft cockpit: panel art, the OBC panel's place |
| `sr71a-1-fig1-83-ejection-seat.jpg` | same item, leaf 211 | Public Domain Mark 1.0 | same | SR-1 ejection seat text: D-ring, headrest, inertia reel |
| `sr71a-1-fig4-29-obc-control-panel.jpg` | same archive.org item, vol. 03, leaf 70 | Public Domain Mark 1.0 | same | Fig. 4-29 NOSE optical bar camera control panel (FILM REMAIN, POWER, OPERATE, MODE, FILM DRIVE, SELF TEST): the live RSO panel |
| `photo-cockpit-shul-pd.jpg` | Wikimedia Commons, Brian Shul in the SR-71 cockpit (USAF photo) | Public domain (USAF) | USAF / Brian Shul | Pilot in flight: black canopy interior, side windows, pressure suit |
| `photo-cockpit-pilot-abbott-ccbysa.jpg`, `-pilot-vertical-`, `-pilot-canopy-`, `photo-cockpit-rso-abbott-ccbysa.jpg` | Wikimedia Commons / Flickr, Bill Abbott, SR-71 cockpits (museum, canopies open) | CC BY-SA 2.0 (attribution: Bill Abbott); reference only, not shipped | Bill Abbott | Grey tub and consoles, black panel faces, V of centre + side panels, stick, seat; RSO cockpit; the side-by-side reference |
| `photo-cockpit-udvarhazy-cutrer-ccby.jpg` | Wikimedia Commons / Flickr, Jonathan Cutrer, SR-71 at the Udvar-Hazy Center | CC BY 2.0 (attribution: Jonathan Cutrer); reference only | Jonathan Cutrer | Canopy close-up: the pilot's trapezoid side window |

Text sources (read, not stored as images):
- SR-71A-1 flight manual (the archive.org item above, the OCR text of vols. 01-03): section I "Dimensions" (length 107.4 ft,
  height 18.5 ft, span 55.6 ft, wing area 1605 ft2, tread 16.67 ft), gross / zero-fuel weights, J58 thrust (34,000 lb
  uninstalled SL static, min AB ~85 % SL / ~55 % at high altitude, AB fill time 3 s SL / 7 s at altitude, bypass at CIT
  85-115 C = Mach 1.8-2.0), fig. 1-4 military thrust; section II normal procedures (210 KIAS take-off, 8-10 deg take-off
  attitude, gear up by 300 KEAS, 400 KEAS climb to Mach 0.9, refuelling at 25,000 ft, 450 KEAS supersonic climb, 175 KIAS
  final, 155 KIAS touchdown +1 kt per 1,000 lb over 10,000, drag chute limit 210 KIAS); section V limits (Mach 3.2 design,
  3.17 max scheduled cruise, 3.3 if CIT <= 427 C, 310 KEAS minimum supersonic, 450 KEAS climb).
- Mach 0.9 at 30,000 ft = 324 KEAS / 347 KIAS (SR-71A-1 sec. II) - used as an atmosphere check in the bench.

Not used: commercial blueprint sites (copyrighted); no game files of any kind (DCS / Arma are off limits and were not
touched).
