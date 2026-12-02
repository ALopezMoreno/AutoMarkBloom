# AutoMarkBloom viewer

TypeScript + three.js page to orbit a bud, play its opening step by step, and export glTF.

- `npm install`, then `npm run dev` and open the printed URL. `npm run build` writes a static site to `dist/`.
- With the browser build present (`wasm-pack build wasm --release --target web` from the repo root, which writes `wasm/pkg`), the page grows any seed live with the Rust core in a web worker (`src/core.ts`, `src/coreWorker.ts`). Without it, the page offers the stub generator (`src/stub.ts`) and the sample buds in `public/samples`.
- Load a core export with the "Load core JSON" button, by dropping the file on the page, or with `?src=path/to/flower.json`.
- A green stem and five sepals (`src/plant.ts`, viewer-only for now) wrap the bud, sized to whatever the petals reach, and peel back as it opens.
- Bud views: a translucent schematic (petals tinted light to deep rose from inner to outer layers, with outlines), explode the bud (outer layers slide out, inner ones rise), peel outer layers away, and cut a vertical or horizontal section. The section cuts the 3D model and draws a 2D packing schematic: shells dashed, petals as lines at their true thickness, coloured inner to outer (`src/section.ts`).
- `?seed=N&t=0.5` opens the stub at a seed and opening fraction.
- `node checks/live.mjs <out-dir>` grows three seeds with the wasm core and screenshots them; `node checks/phone.mjs <out-dir>` screenshots the phone and desktop layouts.
- `node checks/views.mjs <out-dir>` screenshots each bud view on a sample bud.
- `node checks/grid.mjs <out-dir>` (with `npx vite preview --port 4173` running after `npm run build`) opens the Four flowers tab on desktop and phone sizes, screenshots four points of the opening and checks Play.
- `node checks/opening.mjs <out-dir>` (after `npm run build`) loads the bundled seed 11 `.amb` sample, prints decode time and a few decoded values, and screenshots five steps.
- `npm run check -- <out-dir>` renders seeds 7 and 42 at three opening points in headless Chromium and round-trips the animated .glb.

Data format: [FORMAT.md](FORMAT.md). Code: `format.ts` (types and validation), `mesh.ts` (thick petals from mid-surface + thickness),
`export.ts` (static .glb, and animated .glb as morph targets with an "opening" clip, resampled to at most 24 keys), `main.ts` (UI).

## Bud-to-open samples

The wasm build does not expose the opening stage yet, so the viewer bundles four precomputed native runs, seeds 11, 2027, 42 and 7 (`automark --seed N --flower 0 --frames --open 24 --json out.json`), as `public/samples/flower_N_0.amb.txt` in the compact `.amb` form described in [FORMAT.md](FORMAT.md#compact-files-amb) (3 to 5 MB each instead of about 50 MB). Each one is in the Flower menu, and the **Four flowers** tab plays all four in a 2×2 grid on one shared opening clock, so they open together; dragging any of them turns all four (`?view=grid` opens that tab directly). To regrow all four from the current core, run `npm run samples`, then `npm run build`; `npm run sample` re-encodes seed 11 alone from the shared export (set `SRC` to use another file). `public/samples/rose_2_0.amb.txt` is the same for the rose preset (`automark --seed 2 --species rose --frames --open 24 --json out.json`); it is in the Flower menu but not in the grid. The viewer also opens `.amb`, `.amb.txt` and gzipped JSON files through Load and drag-and-drop.

Playback draws a Catmull-Rom curve through the saved steps ("Smooth motion between steps" under More options), so motion has no corners at the steps. Turn it off to see straight-line interpolation.
