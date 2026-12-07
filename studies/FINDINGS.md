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
