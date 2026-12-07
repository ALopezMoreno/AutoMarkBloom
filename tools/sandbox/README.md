# Single-petal sandbox

One petal on the reference half-disc (`core/src/primordium.rs`), attached by a pinned claw, relaxed with the discrete shell energy (`core/src/shell.rs`) and self-contact. Scenarios set only the rest state (lengths and angles), never a shape to pull toward.

```
cargo run --release --example petal_sandbox -- frill out/frill.json [rings] [iterations]
cargo run --release --example petal_sandbox -- cup   out/cup.json
cargo run --release --example petal_sandbox -- roll  out/roll.json
python tools/sandbox/render.py out/sandbox.png out/frill.json out/cup.json out/roll.json
```

The renderer needs `numpy` and `matplotlib`.
