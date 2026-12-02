# M14 / M21 / ART references (arms1; findings `docs/ngc1980/findings/native-arms.md`)

Every manual's cover and distribution block was read before it was stored or measured (the rule in
`reference-distribution-statements`). Downloads that are not committed are in `native/tools/blueprint/src/arms/`
(gitignored); fetched with a generic User-Agent.

## Manuals (US government works, public domain)

| Document | Where from | Cover / distribution statement | Used for |
|---|---|---|---|
| TM 9-1005-223-10, *Operator's Manual, Rifle 7.62-mm M14 and M14A1, Bipod M2*, HQ DA, March 1972 (reprint with C1, C2) | Wikimedia Commons `File:TM-9-1005-223-10.pdf` (tagged public domain) | No restrictive statement, no export-control warning; "Distribution: To be distributed in accordance with DA Form 12-40 ..." (the ordinary pinpoint distribution of the time) | tabulated data 1-6a (length 44.3 in, barrel 22 in, 9.1 lb, 20 rounds, 750 rpm); controls 2-2 (selector, safety, rear sight's pinion) |
| TM 9-1005-223-20, *Organizational Maintenance Manual*, 2 August 1972 | Commons `File:TM-9-1005-223-20.pdf` (public domain) | as above (DA Form 12-40, block 140) | parts figures (photographs; the exploded views: magazine, bolt, firing mechanism) |
| TM 9-1005-223-12P, *Repair Parts ... Rifle 7.62MM M14 (National Match) and M14(M)*, 23 February 1968 | Commons `File:TM-9-1005-223-12P.pdf` (public domain) | as above (DA Form 12-40) | the National Match rifle's parts list (the M21 is an accurized NM M14) |
| FM 23-8, *U.S. Rifle 7.62mm, M14 and M14E2*, HQ DA, May 1965 | archive.org `MManuals/UsArmyVietnam7.62mmM14M14e21965.pdf` (also Commons) | No restrictive statement; distribution list (Active Army, NG, USAR); printed by the GPO | para 3 (flash suppressor's bottom rib), para 4 general data (44 1/4 in; rear sight one click = 0.7 cm at 25 m); fig. 1 nomenclature. Pages stored: `fm23-8-1965-p2-fig1-m14.jpg`, `fm23-8-1965-p4-general-data.jpg` |
| TC 23-14, *Sniper Training and Employment*, HQ DA, 14 June 1989 | archive.org `MManuals/Tc23-14SniperTrainingAndEmployment_text.pdf` | "DISTRIBUTION RESTRICTION: Approved for public release; distribution is unlimited." | 2-3 the Auto-Ranging Telescope: ART I / ART II, 3-9x commercial scope, MgF2 coating, 0.5 MOA dials, the reticles (figs 2-16, 2-17), the cam's 300-900 m, zero at 300 m, the mounts (figs 2-14, 2-15, 2-18, 2-19). Pages stored: `tc23-14-1989-p2-16-17-art-scopes.jpg`, `tc23-14-1989-p2-18-19-art2-reticle-mount.jpg` |
| FM 23-10, *Sniper Training*, 1994, Appendix B "M21 Sniper Weapon System" (extract) | archive.org `MManuals/UsArmyM21SniperWeaponSystem.pdf` | The extract carries no cover; FM 23-10 (17 Aug 1994) is "Approved for public release; distribution is unlimited" (its cover, as listed by the Army's publication indexes; not seen in this extract: noted) | B-1 the M21's differences (walnut epoxy-impregnated stock, trigger 4.5-4.75 lb, NM parts); B-8 the ART reticles' subtensions in words |

## Photographs and drawings

| File (committed) | Source URL | Licence / author | What it shows |
|---|---|---|---|
| `m14-armemuseum-pd.jpg` | https://commons.wikimedia.org/wiki/File:M14_rifle_-_USA_-_7,62x51mm_-_Arm%C3%A9museum.jpg | Public domain; Armémuseum (the Swedish Army Museum), via DigitaltMuseum | an M14, right side (top) and left side (bottom), square on, on a grey card: **the silhouette traced** (`native/tools/arms/trace.json`) |
| `m21-army-1980s-1-pd.jpg`, `m21-army-1980s-2-pd.jpg` | https://commons.wikimedia.org/wiki/File:Rifle_M21_1.jpg , `File:Rifle_M21_2.jpg` | Public domain; US Army (tri.army.mil), 1980s | the M21 with its telescope and mount, right rear and left front, labelled (telescope and mount, windage knob, pinion assembly, sling) |
| `m21-army-1980s-side-pd.jpg` | https://commons.wikimedia.org/wiki/File:Rifle_M21_3.jpg | Public domain; US Army, 1980s | the M21's right side: the telescope's length and place measured from it (low resolution: +-10 mm) |
| `m14-receiver-top-spar-pd.jpg` | https://commons.wikimedia.org/wiki/File:Eisenhower_M14_receiver_from_top.jpg | Public domain; Springfield Armory NHS, US NPS | the receiver from above: widths, the heel's markings' layout |
| (not committed: 1.7 MB) | https://commons.wikimedia.org/wiki/File:U.S._Army_snipers,_March_1971,_Vietnam_War._Left_and_right_views_of_XM-21_sniper_rifles_mounted_with_off_the_shelf_civilian_Redfield_3x9_power_adjustable_range_finder_daylight_rifle_scopes.jpg | Public domain; US soldier, March 1971 | two snipers with XM21s and the Redfield 3-9x ART: the dated photograph of the configuration's beginning |

## Not stored, measured only, or not found

- The telescope's optical figures other than its magnification and clicks (field of view, eye relief, exit pupil,
  objective) are in none of the manuals found. Taken as estimates typical of the period's commercial 3-9x40 (the ART
  was "a commercially procured 3 to 9 variable power telescopic sight", TC 23-14): 40 mm objective (secondary
  sources on the Redfield 3-9x40 of the M40 and the XM21), FOV 34 / 13 ft at 100 yd at 3x / 9x and eye relief 3.3 in
  (no period catalogue found; the modern Redfield 3-9x50 lists 33-13.1 ft: https://www.greentoe.com/product/Redfield_3-9x50_Revolution_Riflescope__Accu-Range__67105 ,
  measured only). Marked "est." in the tables.
- The USMC's 1980 sniper rifle (M40A1, Unertl 10x from about 1980): American Rifleman "Long-Range Warriors: The USMC
  M40 Rifles" (2019), Shooting Illustrated "Classic Guns: USMC M40A1" (2019), Rock Island Auction lot notes
  (measured only: copyrighted).
- Nothing from any game.
