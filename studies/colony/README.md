# Colony rules for the shared scenarios (Branch B)

The colony model (`core/src/petal/colony`) reads its inputs from a
scenario's `models.colony` section. The shared scenario files
(`frill.json`, `roll.json`, `cup.json`) are owned by the cross-study thread
and are not edited on this branch; the blocks here are what goes under
`models.colony` in each, and the sandbox takes them with `--rules`:

```
cargo run --release --example colony_sandbox -- ../studies/scenarios/frill.json <ledger> --rules ../studies/colony/frill.json --seed 1
```

`colony-grow.json` and `colony-petaloid.json` in `scenarios/` are colony-only (no prescribed-field analogue):

- `colony-grow.json`: founders and the default rules.
- `colony-petaloid.json`: the default rules plus interior lateral inhibition
  (`interior_lobe_rate`). Dividing and expanding cells anywhere on the blade
  can switch to the fast-growing lobe state unless a nearby lobe cell's
  inhibitor suppresses them, and the switched cell's descendants stay in the
  patch. The patches are spaced by the inhibitor's range, span many cells
  because they keep dividing, and buckle the whole blade: the petal-wide
  crumpling of peony and anemone-centre petaloids, as against the edge
  frill. Its sheet is thinner (0.003): at the shared 0.01 the same patches
  give only a few broad buckles.

Thickness is relative to the grown petal (`thickness_scaling`, default 1):
the sheet thickens with the tissue's mean linear growth, so a scenario's
thickness means the same for the colony, which grows to about 7 times the
primordium's width, as for the prescribed model, which stays near it.

| Block | Mechanism (rules only, no target shape) |
|---|---|
| `frill.json` | Isotropic growth; margin cells and their neighbours grow faster (margin signal), margin cells become fast-growing lobe cells unless a nearby lobe inhibits them (lateral inhibition), and divide smaller (marginal meristem) |
| `roll.json` | Isotropic growth; the upper face grows 1.05% more than the lower, across the cell polarity only |
| `cup.json` | Isotropic growth; the lower face grows 0.42% more than the upper, in every direction |

Runs: `tools/colony/gate.sh <ledger>` (all scenarios on seeds 1 to 4, each
also through its coarse-grained fields, and the frill with each ingredient
off), then `tools/colony/gate_summary.py` and `tools/colony/render.py`.
