# Findings log

One entry per cross-study result that should change something. Newest first.

Template:

```
## <date> <short title>
- Study: X1 to X7, or a scenario
- Runs: <run ids from the ledger>
- Observed:
- Proposed change: <branch> - <what>
- Status: open / taken into <branch> in <PR>
```

## 2026-12-08 Self-contact search scaled with thickness, not mesh size
- Study: colony on the thin shared frill, retried with the fold-through guard (PR 50)
- Runs: `frill__colony__s1__e2c901e4` (study/cross with PR 50 and this fix)
- Observed: even with PR 50, the colony did not finish relaxing the thin frill in 25 minutes; 2,000 iterations didn't finish in 4. The time went into `SelfContact::rebuild`: its grid cells were as wide as the contact reach (three thicknesses), so a triangle much larger than the thickness was entered into (edge / reach)^2 cells, millions per rebuild on the colony's mesh. With cells no smaller than a typical triangle (still at least the reach, so no pair is missed) the run takes 66 s (80,000 iterations, the colony sandbox's cap, at 92x the force tolerance), and the prescribed cup and roll are unchanged to the last digit. The colony gives 3.5 broad waves here, not creases.
- Also: "the same scenario" is not the same relative thickness. Thickness is in primordium radii, and the colony grows about 7.5 times wider than the half-disc (area 87 against 1.5), so h 0.002 is relatively about 7 times thinner for the colony than for the prescribed and bilayer models.
- Proposed change: main - the grid fix (in PR 46). Both branches - state thickness relative to the grown petal (or scale the colony to the unit half-disc before relaxing) so shared scenarios compare like with like.
- Status: grid fix in PR 46; thickness scaling open, sent to the colony thread.

## 2026-12-07 Colony gate: shared cup and roll carry over; crease frills are the open problem for the colony
- Study: colony gate, the colony on the shared scenario files (`study/cross` = main + PR 46 + PR 47 + PR 48), plus the colony thread's own X1 runs (`automark-bloom/colony/ledger/`, seeds 1 to 4)
- Runs: `cup|roll__colony__s1__1998d7df` against `cup|roll__prescribed__s1__e9fee1da`
- Observed:
  - Roll: the colony rolls into a tube like the prescribed fields (2 waves both; margin height over petal size 0.056 against 0.066), tapering toward the base. Cup: shallower than the prescribed cup and slightly twisted (total K 0.08 against 0.21).
  - X1 (colony against its own coarse-grained fields, colony thread): grow, roll and cup agree within seed-to-seed spread, so at these scales the cells do not shape the petal beyond what their fields say.
  - Frill: X1 fails. The colony creases at single-cell width (13.5 waves) where its own fields relax to 3 to 4 broad waves; those single-cell creases fold hinges past about 165 degrees and stall the solver. On the thin shared frill (h 0.002) the colony did not finish relaxing in 15 minutes.
  - Anisotropic growth along a curved polarity field strains a thin sheet by about 3% and crumples it; the clean rolls needed isotropic growth (colony thread).
- Proposed change: explore/colony - a crease must span several cells: either more cells near the margin (division rules that refine there) or a mechanics guard against hinges folding through (contact currently skips a hinge's own triangles; that guard would belong on main for both branches). Polarity-driven anisotropy needs coupling between neighbours before it can drive rolls.
- Status: open, sent to the colony thread.
- Merge note: PR 47 and PR 48 each add one line (`pub mod bilayer;`, `pub mod colony;`) at the same place in `core/src/petal/mod.rs`; whichever reaches main second needs both lines kept.

## 2026-12-07 The bilayer basis needs about 200 modes to carry the crease frill
- Study: bilayer gate, transfer of the shared scenarios into the bilayer (`Bilayer::from_fields` on the prescribed fields, same mesh, solver, contact and claw; driver `core/examples/cross_transfer.rs` on `study/cross`)
- Runs: `cup|roll|frill__bilayer-from-prescribed-k{24..400}__s1__8ef2748f` against `*__prescribed__s1__e9fee1da`
- Observed: cup and roll come through exactly at every complexity from 24 up (vertex RMS under 1e-4), which also confirms the bilayer's own fields-to-rest-state agrees with `petal::rest_from_fields`. The crease frill does not until complexity 200: field-fit error 64%, 50%, 40%, 27% at k 48, 96, 200, 400; margin waves 3, 4.5, 8, 8 (prescribed 8); surface distance 2.6%, 1.9%, 0.9%, 0.2% of petal size. Even at k 400 the total Gaussian curvature is -4.0 against -7.1: the shape is right but the narrow rim of excess growth (r^30, the outer 5% of the radius) is smoothed out by global modes.
- Proposed change: explore/bilayer - margin detail is where the basis spends its modes. Consider modes concentrated near the margin (or a margin term in the basis) rather than raising complexity everywhere; and report field-fit error for any scenario with sharp features.
- Status: open, sent to the bilayer thread.

## 2026-12-07 Frills are many packed creases, and that needs thin petals and fine meshes
- Study: frill scenario
- Runs: `frill__prescribed__s1__9818ac61` (old), `frill__prescribed__s1__e9fee1da` (new)
- Observed: with h 0.01 and excess spread wide (1 + 0.3 r^4) the petal buckles into one saddle (1.5 margin waves). Andres expects a frill to be many tightly packed creases. A thin petal (h 0.002) with the excess in a narrow rim (r^30) gives 8 waves, but needs 64 rings (6,601 vertices) and takes about 100 s, against 1 to 5 s for the other scenarios.
- Proposed change: both branches - treat crease-like frills (many short margin waves) as a target the model must reach from its inputs; and solver cost at 6,600+ vertices is now a shared concern (the wavelength scales with sqrt(thickness), so finer creases need finer meshes).
- Status: shared `frill.json` replaced by the thin-rim version; target and cost raised with both branch threads.
- Solver check: the colony thread's L-BFGS (`petal/colony/relax.rs` on its branch; 3.5 s against FIRE's 20 s and unconverged on a thick colony bending to a cylinder) gives the same frill (8 waves, total K -7.13) but no speed-up here: 101 s against 103 s with self-contact, 64 s against 69 s without. It takes half FIRE's iterations, at twice the cost each. Self-contact is about a third of the time. So L-BFGS wins when a soft bending mode must travel far (thick sheets rolling up) and not when the sheet is buckling locally; the frill's cost is mesh size, and the next thing to try is a coarse-to-fine start or a cheaper contact search, not the optimiser.

## 2026-12-07 Pinned claw biases curvature near the base
- Study: Phase 0 check of fields to rest state
- Runs: none in the ledger (unit test `core/tests/petal_fields.rs`)
- Observed: a uniform face-growth difference across the petal settles to the expected radius within 3% when the petal is free, but the pinned claw holds the base straight, and the mean dihedral error is about 10% with it. That is a real attachment effect, but anything fitted near the base will see it.
- Proposed change: both branches - fit and compare curvature away from the claw, or report it per region.
- Follow-up (cross-study thread): binned by distance from the base, the pinned petal's |dihedral| over its rest dihedral is 0.4 to 0.8 within one claw radius of the claw and 0.95 to 0.98 beyond it (claw 0.2; meshes of 12, 20 and 24 rings). A wider claw widens the band (claw 0.3: 0.86 to 0.94 beyond it), a narrower one shrinks it (claw 0.1: 0.99). Tested in `claw_skews_curvature_near_the_base_only`: one claw radius from every pinned vertex, pinned and free mean curvature agree within 5%.
- Status: taken into main in the measurement kit: `measure::away_from_pins` and `measure_region`, filled in as `Measures.away` by the sandbox and listed in the ledger index (`away_mean_curvature_abs`, `away_total_gaussian`). Both branches compare on those.
