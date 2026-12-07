# Cross-studies between the petal branches

Architecture: see the plan doc ("Plan: two exploration branches for the petal model", section "Cross-study architecture"). In short:

- **Interface**: `core/src/petal/mod.rs`. Both branches implement `PetalModel`; the common currency is `Fields` (per-face log-growth tensors and thickness on the canonical half-disc). `Prescribed` is the baseline model whose fields come straight from a scenario.
- **Exchange format**: `core/src/petal/exchange.rs`. Every run writes `runs/<run id>/{manifest,frames,measures}.json` and one line to `index.jsonl` in a ledger folder.
- **Scenarios**: `scenarios/*.json`, inputs only. Shared settings at the top, each model's own inputs under `models.<name>`.
- **Measurements**: `core/src/petal/measure.rs` (area, Gaussian and mean curvature, margin waves, outline EFD, roll turns, surface distance).
- **Ledger**: kept in the project's shared files (`automark-bloom/studies/ledger/`), not in git.
- **Findings**: `FINDINGS.md`, one entry per result that should change a branch.

Run a scenario and draw it:

```
cd core
cargo run --release --example petal_sandbox -- ../studies/scenarios/roll.json <ledger dir>
python ../tools/sandbox/render.py roll.png <ledger dir>/runs/<run id>
```
