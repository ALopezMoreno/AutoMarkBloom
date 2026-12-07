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

## 2026-12-07 Pinned claw biases curvature near the base
- Study: Phase 0 check of fields to rest state
- Runs: none in the ledger (unit test `core/tests/petal_fields.rs`)
- Observed: a uniform face-growth difference across the petal settles to the expected radius within 3% when the petal is free, but the pinned claw holds the base straight, and the mean dihedral error is about 10% with it. That is a real attachment effect, but anything fitted near the base will see it.
- Proposed change: both branches - fit and compare curvature away from the claw, or report it per region.
- Follow-up (cross-study thread): binned by distance from the base, the pinned petal's |dihedral| over its rest dihedral is 0.4 to 0.8 within one claw radius of the claw and 0.95 to 0.98 beyond it (claw 0.2; meshes of 12, 20 and 24 rings). A wider claw widens the band (claw 0.3: 0.86 to 0.94 beyond it), a narrower one shrinks it (claw 0.1: 0.99). Tested in `claw_skews_curvature_near_the_base_only`: one claw radius from every pinned vertex, pinned and free mean curvature agree within 5%.
- Status: taken into main in the measurement kit: `measure::away_from_pins` and `measure_region`, filled in as `Measures.away` by the sandbox and listed in the ledger index (`away_mean_curvature_abs`, `away_total_gaussian`). Both branches compare on those.
