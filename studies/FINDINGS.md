# Findings log

One entry per cross-study result that should change something. Newest first.

Template:

```
## 2026-12-21 Rose fits: outline from photos, form from the CT rose
- Study: bilayer branch, `tools/rose`
- Runs: `studies/scenarios/bilayer-rose-*.json`; data and figures in project files `automark-bloom/rose-study/fit/`
- Observed: the blade field fitted to 3,138 photo petals grows outlines as typical as real roses (median 55%, nearest-rose distance 0.049, the same as rose to rose). Narrow rose claws need extension about 11, which only relaxes cleanly with 12 frames. Spoon-shaped (doubly curved) middle and inner CT petals need in-plane "dome" growth, not just a face difference; outer reflexed tips need a saddle and are still only partly matched.
- Proposed change: bilayer - default more frames for large extension; try a face-difference term that changes sign along the petal for reflexed tips; in the bloom, make the form inputs a function of the petal's position (outer to inner) from the new initiation.
- Status: open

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
- Status: open
