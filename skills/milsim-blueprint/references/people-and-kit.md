# People, uniforms, kit, and hand-held things

Read this when the subject is a soldier, a crew member, clothing, load-carrying equipment, or a weapon in the hands.
It is the pipeline that turned a figure of tubes and slabs into a soldier in a day; the same steps make a pilot, a
deck hand, the other side's infantry, and a rifle.

## Why a headless modelling tool, driven by scripts

Organic shapes, cloth and skinning are what a modelling tool is for, and a script is what makes the result
repeatable: no hand work that cannot be redone, every asset regenerated from its sources by one command, two
rebuilds byte for byte the same. Blender runs without a window as a Python module; one process at a time, renders
on the processor at low sample counts. (The usual causes of rebuilds that differ: subdivision and decimation that
order elements differently each run, and a decimator that breaks ties differently on flat surfaces: sort element
order after such steps, and use a planar dissolve where the surface is flat.)

## The body

- **A licence-clean base with real topology**: quads, edge loops at the shoulder, elbow, knee and wrist, separate
  fingers, a modelled face. Open the file and count before choosing; check the licence of the mesh, of its shape
  targets, of the rig and of the weights separately (they can differ within one project).
- **Fit it to a measurement survey by solving, not by eye**: take the 50th-percentile figures for the population
  and date (stature, segment lengths, breadths, circumferences), measure the same landmarks on the mesh by script,
  and solve the base's own shape targets until they agree. Report a table of model against survey with the
  difference in per cent, and say which measures your method cannot land (breadths need an arms-down pose).
  A squad is not one man copied: keep the solver so the 5th and 95th percentiles and a few faces are parameters.
- **Units and axes once**: metres, the project's up and forward, soles at the ground. Check it in the file you read
  back.

## The skeleton and the skin

- A game skeleton, not a film rig: pelvis, three spine bones, neck, head, clavicles, arms with **twist bones** for
  the upper arm and forearm, hands with **finger bones** that close on a grip, legs, feet, toes; an **eye bone**
  where the camera will sit; **sockets** for what he holds and wears (grip, support hand, cheek, butt against the
  shoulder, each kit item). About sixty joints. Publish the bone list with parents and rest transforms as data
  beside the model: animation, the controller and other outfits are built on it, so **freeze it after the first
  pass**.
- At most four influences a vertex, normalised (a base's own weights can carry a dozen).
- **Prove the skin with stress poses**, rendered and looked at: arms overhead, a deep crouch, prone on the elbows,
  the rifle shouldered. Fix what collapses or pokes through with corrective weights, and count poke-through by
  script so the next pass can show the number falling.
- One skeleton for first and third person and for every tier of distance: the camera in the head that is drawn,
  the hands that are drawn on the weapon, the shadow that is his.

## Uniform and kit

- **Pin the outfit from a dated photograph of that force in that year**, item by item, then find each item's own
  document for its form and size. Say which sizes are still estimates.
- **Garments are shells with thickness** over the body, with folds (a sculpted or simulated bake into a normal
  map), hems, cuffs and collar; kit is **separate objects** (helmet, armour, belt, suspenders, pouches, canteens,
  boots), each bound to its bones, each a row in a list so that another class or another army is a different list,
  not a new model.
- **A camouflage pattern is drawn by your own code from its published description**, checked against the
  photograph for the share and size of each colour; never a photograph of the pattern. Keep a print sharp up close
  by tiling it at its real scale rather than baking it into one stretched atlas.
- The parts that read as "toy" first, in the order they were found: **boots** (a combat boot is a toe cap, a
  welt, eyelets and laces, a lugged sole, creases at the ankle, dull leather), **pouches as boxes** (they are soft,
  with flaps of real thickness and snaps), **a smooth armour shell** (it has plates, a collar, pockets), **a helmet
  that hides the eyes**, **skin without colour**, **a stiff stand with open hands** (nothing looks alive in its bind
  pose: give him a stance and a grip before anyone judges him).
- Materials: every visible layer gets its own roughness (and occlusion where it means something); cloth, webbing,
  leather, steel and skin must not share one shine. Check how the game's own shader will read your maps (a print
  that needs its own texture transform, occlusion packed with roughness) and say so in the report.

## Levels of detail

Argue the budgets from the screen: how tall is a man in pixels at each distance at the real resolution and field
of view (about eight pixels at 200 m), and how many are on screen at once. A near model with everything, a middle
one on fewer joints, a far one a crowd can afford; one material atlas a level where many are drawn. Render each at
its distance, then side by side close up, and say where the far ones fall apart.

## Motion

Licence-clean motion capture covers walking and running; almost nothing open covers handling a rifle, going prone
or crawling. Retarget what exists onto the skeleton (match rest poses, transfer world-rotation deltas, stretch
strides to the game's own speeds, mark foot contacts), key the rest from tables, and say which is which. Judge
motion by numbers that mean "smooth": no joint faster than a stated rate outside impacts, a planted foot that
slips less than two centimetres, hands that stay on the weapon within millimetres, no step in the eye.

## A weapon in the hands

The same pipeline: dimensions and the side view from the weapon's own manuals, a fit of the silhouette to the
drawing, moving parts as separate objects with their travel as data (bolt, selector, magazine, sights), sockets for
the grip, the support hand, the cheek, the butt and **the eye point behind each sight**, three levels (the
first-person weapon is the largest object on the player's screen), and a sheet with every moving part at both ends.
An optical sight is data too (magnification, field of view, eye relief, the reticle and what its marks subtend),
and its picture in a game is a second view of the world drawn into the lens, not a zoomed copy of the first.
