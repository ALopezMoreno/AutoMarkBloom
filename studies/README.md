# Cross-studies between the petal branches

Architecture: see the plan doc ("Plan: two exploration branches for the petal model", section "Cross-study architecture"). In short:

- **Interface**: `core/src/petal/mod.rs`. Both branches implement `PetalModel`; the common currency is `Fields` (per-face log-growth tensors and thickness on the canonical half-disc). `Prescribed` is the baseline model whose fields come straight from a scenario.
- **Exchange format**: `core/src/petal/exchange.rs`. Every run writes `runs/<run id>/{manifest,frames,measures}.json` and one line to `index.jsonl` in a ledger folder.
- **Scenarios**: `scenarios/*.json`, inputs only. Shared settings at the top, each model's own inputs under `models.<name>`.
- **Measurements**: `core/src/petal/measure.rs` (area, Gaussian and mean curvature, margin waves, outline EFD, roll turns, surface distance). `Measures.away` repeats the curvature numbers one claw radius away from every pinned vertex (`away_from_pins`, `measure_region`); compare petals on those, since the claw skews curvature next to it.
- **Shared scenario files** (`frill`, `roll`, `cup`, and later `reflex`, `cusp`): the exploration branches don't edit them. A branch sends its `models.<name>` block to the cross-study thread, which adds it on main, so both models read the same file and merges stay clean. Scenarios only one model can run go in `<model>-*.json` files on that branch.
- **Ledger**: kept in the project's shared files (`automark-bloom/studies/ledger/`), not in git.
- **Findings**: `FINDINGS.md`, one entry per result that should change a branch.

Run a scenario and draw it:

```
cd core
cargo run --release --example petal_sandbox -- ../studies/scenarios/roll.json <ledger dir>
python ../tools/sandbox/render.py roll.png <ledger dir>/runs/<run id>
```

## At each review gate

1. Merge `origin/main`, `origin/explore/bilayer` and `origin/explore/colony` into `study/cross`. If a merge needs code changes, they go back to the branch they belong to, not onto `study/cross`.
2. Build and run every scenario with every model that reads it, into the shared ledger.
3. Render the runs side by side and compare the measures (curvature on `away`).
4. Add an entry to `FINDINGS.md` for every result that should change a branch.
