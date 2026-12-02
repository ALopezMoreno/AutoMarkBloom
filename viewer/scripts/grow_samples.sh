#!/usr/bin/env bash
# Regrows the four bundled bud-to-open samples (seeds 11, 2027, 42, 7) with the
# native core and stores them as .amb.txt in public/samples. Run from viewer/.
set -euo pipefail
cargo build --release -p automark-core --bin automark --manifest-path ../Cargo.toml
tmp=$(mktemp -d)
for s in 11 2027 42 7; do
  ../target/release/automark --seed "$s" --flower 0 --frames --open 24 --json "$tmp/flower_${s}_0.json" &
done
wait
for s in 11 2027 42 7; do
  python3 scripts/to_amb.py "$tmp/flower_${s}_0.json" "public/samples/flower_${s}_0.amb.txt"
done
rm -rf "$tmp"
