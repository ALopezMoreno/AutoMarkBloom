# Reference flower tools

Scripts that turn reference material into the same statistics `core/src/measure.rs`
computes for generated flowers. Raw downloads and measurements live in the project's
shared files (`automark-bloom/references/`), not in this repository, because their
licences differ (only derived numbers and attributions belong here).

- `commons_search.py "query" ...`: find flower videos on Wikimedia Commons, with licence and author (JSON lines).
- `video_measure.py measure CLIP OUTDIR [--seed fx,fy]`: side-view time-lapse to silhouette width, height,
  aspect and outline angle per frame, a contact sheet with masks drawn on, and a curves plot.
  Green foliage is excluded, the mask follows the flower from a seed point, and frames whose
  width jumps against their neighbours are skipped.
  `video_measure.py render FLOWER.json OUTDIR` renders a generated flower as a side-view video,
  to check that `measure` agrees with `measure.rs` (it does to within a few degrees and percent).
- `ct_mesh.py FLOWER.obj OUTDIR`: segmented CT mesh (RIKEN Flower CT Volume Library) to
  per-petal opening angles, petal count, diameter and height, plus side and top views.
- `compare.py BASELINE.json OUT.png [measurements.json ...]`: overlay clip curves on the
  generator's, on normalised time (0 = half open), since clips are sped up by unknown amounts.

Generator side: `cargo run --release -p automark-tune -- stats --seeds 1..17 --out stats.json`
(statistics of 16 flowers) and `... screen --seeds 1..9` (one-at-a-time sensitivity of every
species range). Use `AUTOMARK_THREADS=1` with several `TUNE_THREADS`, one flower per thread.

Needs Python 3 with numpy, opencv-python-headless and matplotlib, and ffmpeg.
