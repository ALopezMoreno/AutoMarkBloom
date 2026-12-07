# Bilayer branch tools

- `render.py out.png <run dir>...` draws ledger runs: development frames, then the last frame from the side and above.
- `gate.sh <ledger>` runs every `studies/scenarios/bilayer-*.json` at its own mesh and complexity, a coarser mesh, and half the complexity.
- `compare.py <ledger> [out.json]` tabulates those runs: shape distance to the reference run over its diameter, the measurement kit's numbers, seconds.
- `outlines.py outline.json out.png` plots the A5 outline comparison from `cargo run --release --example bilayer_outline -- outline.json`.

Build first: `cargo build --release --examples` (from `core/`); run the scripts from the repository root.
