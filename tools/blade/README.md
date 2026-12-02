# Petals grown from Fourier growth fields (prototype)

The petal outline is grown by a cellular automaton whose growth rate around
the margin is a Fourier series. The coefficients are inputs to the flower,
like any other trait. The outline is never drawn: it is wherever the tissue
got to. Code: `core/src/blade.rs` (automaton), `core/src/efd.rs` (elliptic
Fourier descriptors), `core/examples/blade_study.rs` (experiments),
`core/tests/blade.rs`. Not wired into the bud yet.

## The automaton

A flat lattice; the blade starts as a small claw at the base point B. Each
sweep, an empty cell touching the tissue becomes tissue with probability

```
p = rate * G(psi) * polarity * Markov noise * logistic instability * (2 s)^(1 + cohesion)
```

| Term | What it is | Parameters |
|---|---|---|
| `G` | Growth field: `1 + sum a_n cos(n theta) + b_n sin(n theta)` with `theta = 2 psi`, `psi` the cell's angle seen from B (0 = up the petal). Low harmonics set the overall shape, high ones notches and lobes, `b_n` asymmetry. | `harmonics` |
| polarity | Growth runs mostly along the proximodistal axis (radial from B). Sideways growth is slowed. Without it, fast sectors spill into slow ones and every blade comes out round. | `polarity` (0.95) |
| Markov noise | AR(1) per angular sector, smoothed across sectors: a sector that grows fast keeps doing so for a while. | `noise_sigma`, `noise_persistence`, `noise_corr` |
| instability | Logistic map `x -> r x (1 - x)` iterated along the margin, one value per sector, fading from apex to base. r below 3: nothing. 3 to 3.57: period 2, 4 (regular teeth, siblings alike). Above: chaos (irregular lobes, siblings differ). | `instab_r`, `instab_amp`, `instab_sectors` |
| cohesion | `s` is the tissue fraction around the cell (1/2 on a flat front). Higher cohesion slows protrusions and fills pockets, like surface tension. | `cohesion` (2) |

A species is mean parameters plus per-plant jitter of the coefficients
(`BladeSpecies`). Five hand-set presets: rose (obovate, apical notch), peony
(chaotic apex), tulip (elliptic), carnation (period-2 teeth), pinwheel
(asymmetric).

## Measuring outlines

Every outline, grown or real, goes through the same code: rasterised on the
lattice, traced, put in a **petal frame** (start at the base, counter-clockwise,
base-to-centroid axis up, unit area) and described by 12 elliptic Fourier
harmonics (Kuhl and Giardina 1982), 48 numbers. The petal frame uses anatomy
(the base) instead of the first harmonic's ellipse, so similar petals never
flip by 180 degrees. Radial harmonics seen from the base are also measured,
since those are directly comparable with the growth field's coefficients.

Real rose outlines come from the RIKEN Flower CT rose (Ijiri et al. 2014,
academic use with citation): two photos of single flat petals, and the 42
petals of the CT mesh flattened with a least-squares conformal map (local
area distortion mostly within 10 to 20%). The five outermost mesh organs
(petF_0 to petF_4) are sepals and are left out. `real_outlines.py` does this.

## Results (figures/)

Five species x 10 plants x 6 petals, plus a sixth species fitted to a real petal.

1. **Species form clusters.** In descriptor space, 74% of the variance is
   between species, 7% between plants of a species and 19% between petals of
   one plant. Leave-one-plant-out nearest-centroid classification: 82%.
   Tulip, pinwheel and carnation separate cleanly (silhouette 0.24 to 0.44);
   rose and peony overlap. Peony's silhouette is negative because its chaotic
   regime scatters its petals widely, which is what chaos is for.
   (`clusters.png`, `gallery.png`)
2. **The grown outline is not the growth field.** The process acts as a
   low-pass filter. Harmonics 2 to 4 come through at 30 to 80% of their input
   size, harmonics 8 to 10 at 15 to 35%. Cohesion is the main knob: a
   rose-like field's n=2 coefficient (-0.25 in) comes out at -0.18, -0.11 and -0.06
   for cohesion 0, 1 and 3. Even without noise the input explains only 40 to
   60% of the variance of each grown harmonic from 3 up, because harmonics
   interact (the tulip's field has only n=1 and 2, and its outline gains
   n=3 to 5). (`transfer.png`, `input-vs-grown.png`)
3. **It inverts.** Fitting the field to a real petal (start from the
   outline's own radial harmonics, then correct by the measured error) takes
   about three corrections. The fitted field exaggerates the outline: the
   CT medoid petal has a2 = -0.11 and a4 = 0.07, the field that grows it has
   -0.33 and 0.16. (`fit.png`)
4. **Real roses land in the fitted cluster.** With the field fitted to one CT
   petal (petF_30, the medoid), 43 of the 44 real rose outlines (the target
   among them, and both photos) are nearest the fitted species. Their mean distance
   to its centroid is 0.044, against 0.068 for the hand-set rose. Real CT
   petals spread more (rms 0.085) than one grown species (0.058): inner and
   outer whorls differ, which the prototype does not model yet.
   (`clusters-with-fit.png`)

## Reproduce

```
cd core
cargo test --release --test blade
cargo run --release --example blade_study -- transfer out/transfer.json
python3 ../tools/blade/real_outlines.py <riken-ct-rose/20131201_mRay_Rosa> out/real.json
cargo run --release --example blade_study -- measure out/real.json out/real_measured.json
# target: {"name", "outline", "base"} of one real petal (here petF_30 from real.json)
cargo run --release --example blade_study -- fit out/fit_target.json out/fit.json
# extra species: [{"name": "rose-fit", "params": {... best harmonics from fit.json}, "jitter_rel": 0.08, "jitter_abs": 0.01}]
cargo run --release --example blade_study -- species out/species_fit.json out/extra_species.json
# species.json = species_fit.json without rose-fit
python3 ../tools/blade/analyze.py out
```

About 5 minutes on 4 cores. Needs numpy, matplotlib (and contourpy, which
comes with it), Pillow.

## Next steps

- Wire it into the bud: lay `sheet.rs`'s grid onto the grown blade instead of
  the shell patch's taper, so the 3D petal inherits the outline.
- Let the field vary by whorl (outer petals broader), which the CT rose shows.
- Grow throughout the tissue, not only at the margin, for the late stages.
