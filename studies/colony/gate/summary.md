# Colony gate runs

## Cost and cell counts (B5)

| Scenario | Model | Seeds | Cells | Grow (s) | Relax (s) | Iterations |
|---|---|---|---|---|---|---|
| colony-grow | colony | 4 | 754.50 ± 11.09 | 0.08 ± 0.01 | 2.82 ± 1.23 | 14764.50 ± 6546.55 |
| colony-grow | colony_fields | 4 | 754.50 ± 11.09 | 0.09 ± 0.02 | 4.78 ± 0.55 | 9366.25 ± 1976.83 |
| colony-petaloid | colony | 4 | 1426.25 ± 135.58 | 0.31 ± 0.06 | 45.27 ± 46.00 | 93078.00 ± 90232.33 |
| colony-petaloid | colony_fields | 4 | 1426.25 ± 135.58 | 0.26 ± 0.05 | 33.99 ± 7.87 | 72379.50 ± 16841.76 |
| cup | colony | 4 | 724.75 ± 16.11 | 0.11 ± 0.02 | 2.72 ± 0.70 | 10897.00 ± 2011.59 |
| cup | colony_fields | 4 | 724.75 ± 16.11 | 0.11 ± 0.01 | 5.02 ± 1.28 | 7216.50 ± 1703.75 |
| frill | colony | 4 | 1319.00 ± 19.13 | 0.22 ± 0.01 | 62.85 ± 10.65 | 175061.75 ± 31347.16 |
| frill | colony_fields | 4 | 1319.00 ± 19.13 | 0.23 ± 0.02 | 23.37 ± 15.53 | 36832.75 ± 27937.33 |
| frill-no-ca | colony | 4 | 1063.50 ± 7.05 | 0.13 ± 0.01 | 38.92 ± 21.23 | 149215.50 ± 90869.97 |
| frill-no-logistic | colony | 4 | 1365.00 ± 18.24 | 0.23 ± 0.00 | 60.43 ± 37.02 | 154572.25 ± 97892.72 |
| frill-no-markov | colony | 4 | 1370.25 ± 22.66 | 0.25 ± 0.02 | 67.71 ± 26.53 | 172166.75 ± 69731.60 |
| roll | colony | 4 | 724.75 ± 16.11 | 0.11 ± 0.02 | 4.31 ± 0.47 | 11661.75 ± 1671.18 |
| roll | colony_fields | 4 | 724.75 ± 16.11 | 0.11 ± 0.02 | 10.62 ± 3.61 | 11175.00 ± 3601.89 |

## Colony against its coarse-grained fields (B6)

Same seed, same rules; `colony_fields` relaxes `to_fields(colony)` with the Prescribed model on the canonical half-disc. Margin height is divided by the square root of the petal's area so sizes compare. Distance is the mean nearest-vertex distance between the two relaxed surfaces, over the square root of area; the last column is the same distance between colonies of different seeds, for scale.

| Scenario | Waves (colony) | Waves (fields) | Margin rms / √area (colony) | (fields) | Total K (colony) | (fields) | Area (colony) | (fields) | Colony to fields | Seed to seed |
|---|---|---|---|---|---|---|---|---|---|---|
| colony-grow | 1.75 ± 0.29 | 1.62 ± 0.25 | 0.02 ± 0.01 | 0.02 ± 0.00 | 0.01 ± 0.09 | -0.01 ± 0.09 | 63.74 ± 0.48 | 63.74 ± 0.48 | 0.09 ± 0.07 | 0.06 ± 0.03 |
| colony-petaloid | 1.88 ± 0.63 | 1.62 ± 0.25 | 0.03 ± 0.01 | 0.04 ± 0.01 | 1.67 ± 0.26 | 1.82 ± 0.46 | 85.36 ± 5.19 | 85.09 ± 5.12 | 0.20 ± 0.04 | 0.11 ± 0.05 |
| cup | 1.00 ± 0.00 | 1.50 ± 0.00 | 0.02 ± 0.00 | 0.02 ± 0.00 | 0.54 ± 0.03 | 0.54 ± 0.03 | 57.66 ± 0.29 | 57.66 ± 0.29 | 0.05 ± 0.02 | 0.04 ± 0.01 |
| frill | 2.25 ± 0.29 | 2.62 ± 0.48 | 0.12 ± 0.00 | 0.11 ± 0.01 | -7.92 ± 0.34 | -7.96 ± 0.35 | 88.22 ± 1.74 | 87.56 ± 1.68 | 0.17 ± 0.05 | 0.12 ± 0.07 |
| roll | 2.50 ± 0.00 | 2.50 ± 0.00 | 0.05 ± 0.00 | 0.05 ± 0.00 | 0.79 ± 0.08 | 0.79 ± 0.07 | 57.66 ± 0.29 | 57.66 ± 0.29 | 0.04 ± 0.02 | 0.03 ± 0.02 |

## Frill with one ingredient off

| Run | Waves | Margin rms / √area | Lobe cells |
|---|---|---|---|
| frill | 2.25 ± 0.29 | 0.12 ± 0.00 | 211.00 ± 10.36 |
| frill-no-ca | 2.12 ± 0.25 | 0.11 ± 0.01 | 0.00 ± 0.00 |
| frill-no-logistic | 2.25 ± 0.50 | 0.12 ± 0.01 | 238.00 ± 22.93 |
| frill-no-markov | 2.75 ± 0.29 | 0.14 ± 0.01 | 406.00 ± 7.39 |

## Outlines against the rose photos (B5)

Elliptic Fourier descriptors, 8 harmonics in the petal frame, against 3138 unflagged rose photo outlines. 'Nearest rose' is the distance to the closest photo; for scale, a rose's distance to its nearest other rose has median 0.048. 'To the mean rose' puts the outline among the roses: the column after it is the percentile of roses that lie further from the mean (50% = typical, 0% = further out than every rose).

| Scenario | Model | Nearest rose | To the mean rose | Roses further out |
|---|---|---|---|---|
| colony-grow | colony | 0.15 ± 0.00 | 0.29 ± 0.00 | 3.35 ± 0.15% |
| colony-grow | colony_fields | 0.15 ± 0.00 | 0.29 ± 0.00 | 3.35 ± 0.15% |
| colony-petaloid | colony | 0.15 ± 0.05 | 0.31 ± 0.05 | 3.09 ± 1.50% |
| colony-petaloid | colony_fields | 0.13 ± 0.02 | 0.28 ± 0.02 | 3.98 ± 0.92% |
| cup | colony | 0.15 ± 0.00 | 0.30 ± 0.00 | 2.80 ± 0.09% |
| cup | colony_fields | 0.16 ± 0.00 | 0.32 ± 0.00 | 2.36 ± 0.00% |
| frill | colony | 0.25 ± 0.03 | 0.41 ± 0.03 | 1.12 ± 0.31% |
| frill | colony_fields | 0.25 ± 0.04 | 0.41 ± 0.04 | 1.18 ± 0.41% |
| frill-no-ca | colony | 0.20 ± 0.01 | 0.37 ± 0.01 | 1.50 ± 0.17% |
| frill-no-logistic | colony | 0.33 ± 0.11 | 0.46 ± 0.09 | 0.86 ± 0.38% |
| frill-no-markov | colony | 0.26 ± 0.03 | 0.41 ± 0.02 | 1.14 ± 0.27% |
| roll | colony | 1.10 ± 0.05 | 1.58 ± 0.06 | 0.00 ± 0.00% |
| roll | colony_fields | 1.87 ± 1.18 | 2.39 ± 1.08 | 0.00 ± 0.00% |
