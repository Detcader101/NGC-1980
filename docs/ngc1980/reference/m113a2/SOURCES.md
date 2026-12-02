# M113A2 / M163 VADS (M741A1 carrier) references (ngc/look-armor)

Pinned vehicle: **M113A2, US Army 1980** (2-41 Infantry, bumper C-12), MERDC; the **M163 VADS** on the **M741A1**
carrier (the same hull). One hull model serves both (units/armor/m113model.js, variant 'm741').

| File | Source / URL | Licence | Shows |
|---|---|---|---|
| tm55-2350-224-14-fig1-4-m113a2.jpeg | TM 55-2350-224-14 "Transportability Guidance: M113 Family of Vehicles", HQDA 1993, page 1-5 fig. 1-4 "M113A3 and M113A2 (M113A3 has external fuel tanks as indicated in drawing). All dimensions are in inches." Native page scan 1105 x 1613 from https://www.military-references.com/wp-content/uploads/books/tracked_vehicles/usa/m113/M113_Family_of_Vehicles_TM_55-2350-224-14_1993.pdf | US government work: public domain | side + rear views: 191.5 in hull, 105 in first-to-last roadwheel, 14 + 25.8 in to wheel 1, 98.3 in over the MG, 84 in, 72 in hull (rear), 16 in clearance, 105.8 / 100 / 85 / 15 in widths, 22.5 / 13.5 deg |
| fig1-4-side.png, fig1-4-rear.png, fig1-4-traceable-*.png | crops of the above (tools/blueprint/m113a2/traceable.py: roof stowage frames aft of the cupola, the angle lines and the M113A3 callout whitened) | PD | tracer input, dev overlay (also game/dev/ref/m113a2-tm55-fig1-4-*.png) |
| tm55-2350-224-14-fig1-16-m741a1.png | same manual, page 1-12 fig. 1-16 "M741A1 Vulcan Air Defense Vehicle" (vector line art, rendered at 4x) | PD | side + rear: 194 in, 104.8 in to the turret top, 79.5 in, the turret / gun / radar outline |
| tm55-2350-224-14-fig1-15-m741a1-photo.jpeg | same manual fig. 1-15 photo of the M741A1 / M163 | PD | configuration |

Also read (not committed): TM 9-2300-257-10 (M113A1 / M113A2 family operator's manual, 1978, tabulated data p. 1-x),
TM 9-2350-261-10 (M113A2 operator's manual, 2005), from the same site (PD). The TM 55 fig. 1-3 photo (top-front view
of an M113A2) settles the cupola position (just behind and right of the driver's hatch).

## Calibration notes
- Side: 191.5 in hull = 438 px (native x 204-642) -> 2.287 px/in = 90.04 px/m; 105 in roadwheel span 239 px (-0.5 %),
  98.3 in over the MG 224.8 px (+0.3 %): isotropic, no resample.
- Rear view: 105.8 in = 242 px (2.287 px/in). The 72 in hull height label reads 74 in on the line art (roof line); the
  drawing is kept.
- Low resolution: 1 px = 1.1 cm; fits are limited to ~1 px.
- M741A1 figure: 194 in = 888 px (4.577 px/in), 105 in = 485 px, 104.8 in to the turret top.
