# Colony rules for the shared scenarios (Branch B)

The colony model (`core/src/petal/colony`) reads its inputs from a
scenario's `models.colony` section. The shared scenario files
(`frill.json`, `roll.json`, `cup.json`) are owned by the cross-study thread
and are not edited on this branch; the blocks here are what goes under
`models.colony` in each, and the sandbox takes them with `--rules`:

```
cargo run --release --example colony_sandbox -- ../studies/scenarios/frill.json <ledger> --rules ../studies/colony/frill.json --seed 1
```

`colony-grow.json` in `scenarios/` is colony-only (founders and default rules, no field analogue).

| Block | Mechanism (rules only, no target shape) |
|---|---|
| `frill.json` | Isotropic growth; margin cells and their neighbours grow faster (margin signal), margin cells become fast-growing lobe cells unless a nearby lobe inhibits them (lateral inhibition), and divide smaller (marginal meristem) |
| `roll.json` | Isotropic growth; the upper face grows 0.15% more than the lower, across the cell polarity only |
| `cup.json` | Isotropic growth; the lower face grows 0.06% more than the upper, in every direction |

Runs: `tools/colony/gate.sh <ledger>` (all scenarios on seeds 1 to 4, each
also through its coarse-grained fields, and the frill with each ingredient
off), then `tools/colony/gate_summary.py` and `tools/colony/render.py`.
