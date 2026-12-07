#!/bin/sh
# Run every bilayer scenario at its own resolution, a coarser mesh and half
# the complexity, into a ledger. Usage: tools/bilayer/gate.sh <ledger dir>
set -e
L=${1:-studies/ledger}
B=target/release/examples/bilayer_sandbox
S=studies/scenarios
lane() { # scenario coarse-rings half-complexity
  $B $S/bilayer-$1.json $L
  $B $S/bilayer-$1.json $L --rings $2
  $B $S/bilayer-$1.json $L --complexity $3
}
(lane roll 16 24; lane reflex 16 24) &
lane cusp 24 48 &
lane frill 36 200 &
wait
