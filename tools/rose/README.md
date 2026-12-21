# Rose fits for the bilayer petal

Fits the bilayer model's inputs to real roses: the outline to 3,138 photo
petals, the 3D form to the RIKEN CT rose. Everything comes out of model
inputs (the blade growth field, face-difference and dome growth terms); no
per-petal handles. Scenarios written from the fits are
`studies/scenarios/bilayer-rose-*.json`.

| script | what it does |
|---|---|
| `shapes.py` | outline maths ported from core (`efd.rs`, the bilayer's `outline.rs`, `blade::field`), rose data loaders, typicality |
| `fit_outlines.py OUT.json [K]` | fits the blade field (K harmonics + extension) to every clean photo petal and the 49 flattened CT petals (about 7 minutes on 4 cores) |
| `population.py FITS.json OUT.json` | scores before and after against the photos; the fitted mean and covariance become the Blade term's `jitter` |
| `grow_population.py POP.json OUT.json [N]` | grows the fitted mean and N jittered petals in the sandbox |
| `form3d.py` | cuts CT and bilayer petals across at six heights: cup, margin turn, bend, width |
| `fit_form.py OUT.json [group ...]` | fits cup, reflex, bend, arch and dome to the CT rose's outer, middle and inner petals (Levenberg-Marquardt on sandbox runs, about 15 minutes per group) |
| `fig_outlines.py`, `fig_form.py` | the before/after figures |
| `runs.py` | writes scenarios, runs `bilayer_sandbox` (path in `AMB_SANDBOX`), reads frames |

Data: `references/measured/rose-photo-datasets/` and
`references/raw/riken-ct-rose/` in the project files. Build first:
`cargo build --release --examples` from the repository root.

## Results (2026-12-21)

**Outline.** Typicality is the share of real rose petals that are more
unusual (mean distance to their 10 nearest roses, 8-harmonic descriptors in
the petal frame); 50% is a typical rose.

| | typical | nearest real petal |
|---|---|---|
| real roses | 50% | 0.049 |
| before: hand-set rose preset | 28% | 0.069 |
| after: fitted mean, grown | 98% | 0.022 |
| after: fitted spread, 16 grown petals | 55% | 0.049 |

Fitted to each photo petal on its own, the field lands a median 0.035 from
it, closer than the petal's nearest other rose (0.049): the bilayer's
outline family covers the photos. Rose claws are narrow, which needs an
extension of about 11 primordium radii. At the default 6 frames that
crumples (the relaxation can't follow steps that large); 48 steps and 12
frames grow it to within 0.006 of the target.

**3D form against the CT rose.** Cost is the squared error of the cup and
bend profiles (six cuts each). Fitted inputs:

| group | cup | reflex | bend | arch | dome | cost start | cost fitted |
|---|---|---|---|---|---|---|---|
| outer (10) | 0.029 | 0.045 | -0.015 | 0.004 | -0.031 | 0.143 | 0.093 |
| middle (16) | 0.021 | -0.010 | -0.023 | -0.019 | 0.071 | 0.102 | 0.020 |
| inner (16) | 0.007 | 0.011 | -0.011 | 0.005 | 0.112 | 0.043 | 0.008 |

- The spoon of middle and inner petals is curved both ways, which bending
  alone can't make: the fit only closed once the dome term (less
  tangential growth toward the margin) was added.
- Outer petals' reflexed tips want the opposite, a saddle (negative dome).
  The fit gets the bend and the cup at the base but not the sign change of
  the cup toward the tip: one smooth face difference can't cup the base and
  roll back the tip that strongly at once. A term that changes sign along
  the petal is the next thing to try.
- The CT petals are wider for their length than the fitted ones; the
  outline used is the mean of the CT petals' fitted fields, which is
  narrower than their mean shape.
- These are free single petals. In the flower, inner petals are also held
  by their neighbours, so part of their cup may be packing, not growth.
