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
- Status: open
