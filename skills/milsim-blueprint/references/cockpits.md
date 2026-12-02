# Cockpits: research, trace, build as instruments

Read this when the subject is a cockpit, a crew station, a turret interior or any panel a player sits in front of.

## What a finished instrument is

A cockpit fails in one of three ways, and an audit names which (count them per panel):

- **a flat still picture** standing in for a panel (a crop of a manual figure, a drawing of knobs): the worst case: nothing moves, nothing has depth, and the picture is often derived from a document that may not be reused;
- **a flat face with a live drawn reading** (a disc with a dial painted on it): it reads, but it is a sticker;
- **built but dead** (geometry that never moves or reads).

The standard: an instrument is a **bezel, a recessed face, a needle or drum that is geometry and moves with the simulation, and a glass**; a switch is a body with a lever in its real position; a placard is lettering drawn by our own code. An instrument the simulation has no value for sits at a stated rest value and is listed with what it would need. No picture file is loaded anywhere in a cockpit; a test should check that.

Museum airframes are the usual open source for cockpit photographs: check the date and the fit, measure from a square-on photograph against known case sizes (3.25 in, 2 in and 5 in instrument cases agree on a scale), and say which panels no open photograph settles instead of filling them from memory.

## The process

The cockpit is where a sim player spends their time, and where a look-alike shows first. Treat the whole cockpit
(not just the main panel) as its own blueprint job, with its own research pass, configuration table and proof.

**a. Research the cockpit specifically** (several queries at once, same licence rules as section 2):
- The flight manual's cockpit figures: main panel, left and right consoles, pedestal, overhead, rear/second-crew
  station, canopy and windscreen, the seat, and the "cockpit arrangement" or "interior arrangement" figure that shows
  how they sit together. Note the figure number and manual date for each.
- Maintenance manuals for panel part numbers, lighting, seat and canopy frame drawings.
- Dated cockpit photos of the exact period and configuration (NASA, DoD/DVIDS, NMUSAF and other museums with open
  licences). Museum airframes are often a later fit: check the date and note every difference.
- Instrument references: the real face of each gauge (scales, needles, colour bands, fonts), usually in the manual's
  instrument descriptions.

**b. Cockpit configuration table** (like section 1b): every panel, console, instrument, switch group, placard,
handle, seat part and canopy frame, with its source figure, period-correct fit (a 1980 jet has 1980 avionics),
and status (done / partial / not fitted / todo). Report the share of rows done.

**c. Proportions first:** before detailing, fix the cockpit's volume from the sources: design eye position, seat
reference point, panel distance and height from the eye, canopy/windscreen frame positions, console widths, the
sight lines over the nose. Compare a render from the design eye with a photo taken from the seat (match the field of
view) before placing any instrument.

**d. Trace every panel figure:** an even grid of same-size gauges on a rectangular slab is a look-alike tell.
1. **Trace the panel outline** as a polygon, and **each numbered item** (centre plus diameter, or a rectangle).
   Scale from a known bezel size (3.125 in / 2.25 in standard dials) and verify against the figure's legend.
2. **Save a panel table (JSON)** with the item numbers and legend names.
3. **Build the panel face from that outline** with real bezel cut-outs, and place every instrument at its traced
   centre and size. The glare shield follows the traced top edge.
4. **Check with a straight-on orthographic render** of the panel overlaid on the figure. Each centre should be within
   ~1 cm and each size within ~5%; report the worst items.
5. **Keep existing interactive ids and hit boxes,** mapped to the item numbers.

Do the same for consoles, pedestals, overhead and side panels, and the second crew station.

**e. Faces, materials and lighting:** instrument faces drawn from the real scales (not generic dials), period panel
paint (e.g. black or dark gull grey per the manual), switch and guard shapes, placards with the real legends,
worn edges where crews touch, the period lighting (red/white flood, edge-lit panels) by night.

**f. Controls that move must match the input:** stick, throttles, pedals, collective, levers and switches animate in
the same direction as the player's input and the flight model (stick forward = nose down, right = right roll,
throttle forward = more power, right pedal = nose right), for keyboard, gamepad and HOTAS. Check each sign once with
a scripted input and a screenshot. Also check the cockpit camera: pointer lock, look limits, and that the view starts
at the design eye looking forward after every entry and seat change.

**g. Prove it:** a seat-view side-by-side with a dated cockpit photo (same eye point and FOV), the panel overlays,
and the configuration table's share of rows done, in the findings.
