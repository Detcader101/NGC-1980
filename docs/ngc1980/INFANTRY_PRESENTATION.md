# Infantry weapon presentation — 2026-11-02

This document describes the infantry presentation after integrating `ngc/shader-library` at `511c05f63ba169578ea06f0536b1b3685ed6a6ed`. The incoming RenderKit geometry and material pipeline are retained. The earlier infantry pass is recorded separately below; its screenshots, costs and Phong materials do not describe this merged build.

The work remains original procedural art. Modern Warfare 2019 and Arma Reforger inform the intended handling and consistency; this is not a claim of parity with their scanned or motion-captured assets.

## Current implementation

- With RenderKit figures enabled (`FIG`, from `RK.on('figures')`), weapons retain the shader-library's rounded geometry, authored smooth/crease normals, separate furniture where supplied, and cached `MeshStandardMaterial` surface roles. `Kit` retains `figCoord` rest coordinates and `figSurface` paint/finish tags. The existing figure detail shader uses its shared data tile; `rkdetail` controls that shader detail separately from the figure geometry switch.
- M16/M203, M60, M72 and M1911 retain the incoming detailed models, sights, anchors and mechanical hierarchy. The incoming rounded boxes and physical surfaces supersede this branch's older `bevelBox` and Phong substitutions. Those substitutions are not applied over RenderKit materials.
- M16 seated and loose magazines share the incoming `m16MagFig` builder, with small exposed-edge wear added at high detail. M1911 magazines now share `m1911MagFig`, with high-detail witness marks. The M1911 loose-item origin remains 6 mm forward of its seated pivot, preserving the incoming hand/item fit; their geometry agrees after accounting for that origin offset.
- Additional magazine detail stays merged into the existing part meshes and uses the existing physical material. This merge adds no rigid weapon meshes relative to the shader-library baseline. Sight transparency, reticle materials and the independent M60 heat glow remain intact.
- `?rk=0` retains the shader-library's classic geometry and Lambert materials. It does not receive the new magazine details or winding correction. `buildItemModel(fit, options)` accepts existing callers' options, while preserving shader-library's existing loose-item detail selection: FIG items use their detailed builder, and classic items keep their old inexpensive shape.

## Reflected geometry correction

An XY extrusion mapped onto ZY or XZ by an axis swap has a reflection with determinant -1. The old `Kit.prism` remap did not reverse its triangles. The pre-merge flat-normal fixture exposed inward faces; in the incoming smooth pipeline, winding and the retained normal attributes can instead disagree. Either case can hide exterior surfaces under front-face culling.

The merged correction runs **only when FIG is enabled**. `reverseTriangleWinding` swaps every vertex attribute together, retaining normal/UV correspondence, before any bevel crease normals are recomputed. `sectionBar`, a FIG-only helper for tapered weapon parts, also reverses winding after its `z0 - z` reflection and before crease smoothing. The correction changes orientation, not primitive bounds or triangle counts. It applies to reflected Kit extrusions wherever the enabled figure pipeline uses them, including low-detail figure parts.

The disabled path deliberately retains the baseline's historical winding to meet the requested `rk=0` preservation contract. Do not make this correction unconditional without updating that requirement and its baseline evidence.

## Current geometry costs

These counts come from the merged production constructors with `?rk=figures`. Most of the increase over the earlier infantry pass comes from the incoming shader-library models. These are complete mesh counts, including potentially hidden parts; they are not observed rendered draw calls or frame-time measurements.

| Model | Low-detail triangles / meshes | High-detail triangles / meshes | High triangle ceiling |
| --- | ---: | ---: | ---: |
| M16A1 | 1,956 / 11 | 7,672 / 11 | 8,000 |
| M16A1 + M203 | 4,016 / 16 | 10,660 / 16 | 11,000 |
| M60 | 5,520 / 17 | 17,404 / 24 | 18,000 |
| M72A2 | 2,276 / 9 | 5,624 / 9 | 6,000 |
| M1911A1 | 1,712 / 6 | 5,492 / 6 | 5,800 |

Low-detail counts and mesh counts are pinned in the presentation bench. The M60 high model's extra belt links are inherited. Geometry budgets do not establish acceptable whole-game or headset performance; those require separate rendered measurements.

## Merge validation and preservation evidence

```sh
node tools/infantrypresentationbench.mjs
node tools/infantrypresentationbench.mjs --legacy
```

The merged presentation suite passes **33/33 top-level checks**. Its final check runs **20 additional exact classic-output contracts**: five weapons at low/high detail plus ten loose-item types. The recorded SHA-256 fingerprints were generated directly from shader-library commit `511c05f63ba169578ea06f0536b1b3685ed6a6ed` with `rk=0`, rather than from the merged output.

Those fingerprints cover constructor/rest-state geometry attribute bytes and indices, node order/names/transforms/visibility, anchors, sight values, part keys and selected material properties. They establish unchanged output for these constructors in the disabled path. They **do not establish rendered pixel identity**, every animated state, or full-game behavior. The [integration findings](findings/infantry-fidelity.md) separately record 12 byte-identical fixed classic PNGs against 511c05f; that bounded rendered comparison does not cover every gameplay state. Earlier infantry images and timing samples remain evidence of their original source versions only.

The FIG checks cover outward winding and front-face ray hits on rotated concave profiles, preserved openings, rounded-box bounds, finite attributes and physical surface tags, high/low anchor parity, mechanical transforms/reset, magazine geometry with its retained origin convention, cached materials, sight transparency and independent heat glow. This scoped run does not replace the incoming `figuresurfacebench.mjs` detail-mode checks or rendered sights/reload review.

## Pre-merge history

Before shader-library integration, this branch added modest receiver/slide bevels, pins, surface wear, handguard/M203 details, M72 inspection bars, shared magazine geometry and two restrained Phong materials. It repaired reflected winding in both detail variants. That implementation passed **32 checks** and had the following geometry counts:

| Model | Earlier low triangles / meshes | Earlier high triangles / meshes |
| --- | ---: | ---: |
| M16A1 | 832 / 10 | 2,172 / 10 |
| M16A1 + M203 | 1,116 / 14 | 3,192 / 14 |
| M60 | 976 / 15 | 2,156 / 22 |
| M72A2 | 572 / 8 | 1,192 / 8 |
| M1911A1 | 316 / 5 | 1,360 / 5 |

These historical values describe neither the current FIG models nor the requested shader-library `rk=0` baseline. The incoming richer surfaces replace the older Phong approach; compatible winding and magazine consistency improvements were ported into that pipeline.

## Research and decisions

- [Infinity Ward / Activision, July 2019: animation and authenticity](https://blog.activision.com/cn/zh/call-of-duty/2019-07/Modern-Warfare-Initial-Intel-Detailing-Advancements-in-Animation-and-Authenticity). Mark Grigsby's interview connects physical weapon detail, continuous handling and class-specific weight. The design lesson used here is that close-up mechanical surfaces and the object held during a reload should agree. No Call of Duty assets were extracted.
- [Bohemia Interactive: Reforger weapon asset preparation](https://community.bohemia.net/wiki/Arma_Reforger%3AWeapon_Creation/Asset_Preparation). The reference motivated consistent weapon/magazine surfaces. This procedural implementation does not reproduce Reforger's complete asset pipeline.
- [Three.js: MeshPhongMaterial](https://threejs.org/docs/pages/MeshPhongMaterial.html). This was the reference for the earlier bounded Phong pass. It is retained as historical rationale, not as a description of the merged FIG materials.

## Notes for Codex and Claude

Keep `meshkit.js`'s RenderKit material, normal and paint contracts intact. New visible detail belongs behind the appropriate FIG/detail gate; classic output must continue to match the pinned shader-library baseline. Keep anchors, sight heights, eye relief and the mechanical part hierarchy stable unless matching animation/gameplay contracts intentionally change.

Edit `m16MagFig` or `m1911MagFig` for shared magazine detail. Preserve the explicit M1911 loose-item offset. Do not reintroduce a separate viewmodel geometry copy or replace tagged Standard materials with Phong. Keep per-frame posing free of new geometry/material allocation.

Run the presentation and figure-surface benches, core infantry checks, sight fixture and representative reload/inspect captures after relevant changes. Inspect actual screenshots and decoded clip frames. Geometry tests cannot establish hand contact, pleasant surface response, animation quality or headset comfort.
