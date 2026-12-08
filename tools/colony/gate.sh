#!/usr/bin/env bash
# Branch B single-petal gate runs: every scenario on seeds 1-4 as a colony
# and through its coarse-grained fields (B6), plus ingredient ablations of
# the frill. Usage: tools/colony/gate.sh <ledger dir> [jobs]
set -euo pipefail
L=${1:?ledger dir}
J=${2:-4}
B=target/release/examples/colony_sandbox
S=studies/scenarios
cargo build --release --example colony_sandbox
{
  for seed in 1 2 3 4; do
    echo "$S/colony-grow.json $L --seed $seed"
    echo "$S/colony-grow.json $L --seed $seed --via-fields"
    # Petal-wide crumpling relaxes slowly: give it a longer cap.
    echo "$S/colony-petaloid.json $L --seed $seed --iterations 1500000"
    echo "$S/colony-petaloid.json $L --seed $seed --via-fields --iterations 1500000"
    for sc in frill roll cup; do
      echo "$S/$sc.json $L --rules studies/colony/$sc.json --seed $seed --iterations 400000"
      echo "$S/$sc.json $L --rules studies/colony/$sc.json --seed $seed --via-fields --iterations 400000"
    done
    for off in ca markov logistic; do
      echo "$S/frill.json $L --rules studies/colony/frill.json --seed $seed --without-$off --iterations 400000"
    done
  done
} | xargs -P "$J" -I{} sh -c "$B {} 2>&1 | sed 's/ -> .*//'"
