# Colony gate runs

## Cost and cell counts (B5)

| Scenario | Model | Seeds | Cells | Grow (s) | Relax (s) | Iterations |
|---|---|---|---|---|---|---|
| colony-grow | colony | 4 | 754.50 ± 11.09 | 0.10 ± 0.03 | 38.35 ± 62.05 | 46343.00 ± 22913.90 |
| colony-grow | colony_fields | 4 | 754.50 ± 11.09 | 0.10 ± 0.01 | 69.61 ± 62.78 | 58128.00 ± 25484.30 |
| cup | colony | 4 | 724.75 ± 16.11 | 0.09 ± 0.02 | 7.24 ± 4.46 | 29604.00 ± 12200.75 |
| cup | colony_fields | 4 | 724.75 ± 16.11 | 0.09 ± 0.02 | 21.51 ± 12.36 | 40828.50 ± 16440.27 |
| frill | colony | 4 | 1319.00 ± 19.13 | 0.29 ± 0.02 | 2.59 ± 0.89 | 1058.00 ± 606.63 |
| frill | colony_fields | 4 | 1319.00 ± 19.13 | 0.27 ± 0.03 | 132.89 ± 33.31 | 78875.75 ± 2248.50 |
| frill-no-ca | colony | 4 | 1063.50 ± 7.05 | 0.20 ± 0.07 | 116.99 ± 150.86 | 40219.00 ± 45935.23 |
| frill-no-logistic | colony | 4 | 1365.00 ± 18.24 | 0.25 ± 0.05 | 63.95 ± 120.96 | 21101.75 ± 39278.22 |
| frill-no-markov | colony | 4 | 1370.25 ± 22.66 | 0.31 ± 0.06 | 66.02 ± 121.01 | 20766.25 ± 39490.16 |
| roll | colony | 4 | 724.75 ± 16.11 | 0.09 ± 0.02 | 19.18 ± 3.92 | 45260.50 ± 3305.15 |
| roll | colony_fields | 4 | 724.75 ± 16.11 | 0.09 ± 0.02 | 61.81 ± 9.21 | 80000.00 ± 0.00 |

## Colony against its coarse-grained fields (B6)

Same seed, same rules; `colony_fields` relaxes `to_fields(colony)` with the Prescribed model on the canonical half-disc. Margin height is divided by the square root of the petal's area so sizes compare. Distance is the mean nearest-vertex distance between the two relaxed surfaces, over the square root of area; the last column is the same distance between colonies of different seeds, for scale.

| Scenario | Waves (colony) | Waves (fields) | Margin rms / √area (colony) | (fields) | Total K (colony) | (fields) | Area (colony) | (fields) | Colony to fields | Seed to seed |
|---|---|---|---|---|---|---|---|---|---|---|
| colony-grow | 2.50 ± 0.82 | 3.25 ± 0.29 | 0.02 ± 0.01 | 0.02 ± 0.00 | 0.24 ± 0.08 | 0.21 ± 0.07 | 63.72 ± 0.48 | 63.72 ± 0.48 | 0.15 ± 0.05 | 0.13 ± 0.08 |
| cup | 1.88 ± 0.25 | 1.75 ± 0.50 | 0.02 ± 0.00 | 0.02 ± 0.00 | 0.09 ± 0.00 | 0.08 ± 0.04 | 57.66 ± 0.29 | 57.66 ± 0.29 | 0.07 ± 0.03 | 0.06 ± 0.01 |
| frill | 13.50 ± 1.47 | 3.62 ± 0.63 | 0.03 ± 0.01 | 0.11 ± 0.01 | -4.95 ± 0.77 | -7.78 ± 0.34 | 88.31 ± 1.78 | 87.57 ± 1.68 | 0.13 ± 0.01 | 0.03 ± 0.00 |
| roll | 2.00 ± 0.00 | 2.00 ± 0.00 | 0.06 ± 0.00 | 0.06 ± 0.00 | 0.12 ± 0.03 | 0.14 ± 0.02 | 57.67 ± 0.29 | 57.66 ± 0.29 | 0.05 ± 0.01 | 0.02 ± 0.00 |

## Frill with one ingredient off

| Run | Waves | Margin rms / √area | Lobe cells |
|---|---|---|---|
| frill | 13.50 ± 1.47 | 0.03 ± 0.01 | 211.00 ± 10.36 |
| frill-no-ca | 11.50 ± 9.90 | 0.06 ± 0.05 | 0.00 ± 0.00 |
| frill-no-logistic | 13.12 ± 9.10 | 0.04 ± 0.02 | 238.00 ± 22.93 |
| frill-no-markov | 15.88 ± 9.23 | 0.04 ± 0.03 | 406.00 ± 7.39 |

## Outlines against the rose photos (B5)

Elliptic Fourier descriptors, 8 harmonics in the petal frame, against 3138 unflagged rose photo outlines. 'Nearest rose' is the distance to the closest photo; for scale, a rose's distance to its nearest other rose has median 0.048. 'To the mean rose' puts the outline among the roses: the column after it is the percentile of roses that lie further from the mean (50% = typical, 0% = further out than every rose).

| Scenario | Model | Nearest rose | To the mean rose | Roses further out |
|---|---|---|---|---|
| colony-grow | colony | 0.14 ± 0.01 | 0.28 ± 0.00 | 3.59 ± 0.21% |
| colony-grow | colony_fields | 0.15 ± 0.00 | 0.29 ± 0.00 | 3.44 ± 0.17% |
| cup | colony | 0.16 ± 0.01 | 0.32 ± 0.01 | 2.37 ± 0.30% |
| cup | colony_fields | 0.17 ± 0.01 | 0.32 ± 0.01 | 2.16 ± 0.25% |
| frill | colony | 0.16 ± 0.01 | 0.33 ± 0.01 | 2.14 ± 0.24% |
| frill | colony_fields | 0.21 ± 0.02 | 0.36 ± 0.03 | 1.67 ± 0.40% |
| frill-no-ca | colony | 0.20 ± 0.07 | 0.38 ± 0.07 | 1.63 ± 0.73% |
| frill-no-logistic | colony | 0.18 ± 0.05 | 0.33 ± 0.03 | 2.15 ± 0.51% |
| frill-no-markov | colony | 0.17 ± 0.05 | 0.33 ± 0.04 | 2.10 ± 0.60% |
| roll | colony | 4.19 ± 1.02 | 4.40 ± 1.01 | 0.00 ± 0.00% |
| roll | colony_fields | 2.76 ± 0.43 | 2.97 ± 0.39 | 0.00 ± 0.00% |
