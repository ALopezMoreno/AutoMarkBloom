//! Before/after study of petal initiation: batch (the old rule) against
//! sequential (the presets' rule), for rose and peony, seeds 1-40.
//!
//! `cargo run --release --example initiation_study -- <out dir>` writes
//! `layouts.json` (every primordium's layer, angle and height cap). With
//! `FULL=2,5` it also writes the packed bud JSON of those seeds, for
//! `tools/check_bud.py`. Render with `tools/initiation/diagram.py`.
use automark_core::species::Initiation;
use automark_core::traits::{STREAM_CA, STREAM_FLOWER};
use automark_core::{ca, export, grow_bud, shells::Shells, FlowerTraits, PackSettings, PlantSeed, Species};
use serde_json::json;

fn main() {
    let out = std::env::args().nth(1).expect("usage: initiation_study <out dir>");
    let full: Vec<u64> = std::env::var("FULL").map(|v| v.split(',').map(|x| x.parse().unwrap()).collect()).unwrap_or_default();
    let mut lay = vec![];
    for name in ["rose", "peony"] {
        for (mode, ini) in [("before", Initiation::Batch), ("after", Initiation::Sequential)] {
            let mut sp = Species::builtin(name).unwrap();
            sp.initiation = ini;
            if ini == Initiation::Batch && name == "rose" {
                sp.inhibit_sigma = [0.42, 0.55]; // the rose's range before sequential initiation
            }
            for seed in 1..=40u64 {
                let s = PlantSeed(seed);
                let plant = s.traits(&sp);
                let fl = FlowerTraits::draw(0, &sp, &plant, &mut s.flower_rng(0, STREAM_FLOWER));
                let t = fl.apply(&plant);
                let sh = Shells::new(&t);
                let layout = ca::run(&t, &sh, &mut s.flower_rng(0, STREAM_CA));
                let petals: Vec<_> = layout.petals.iter().map(|p| json!({"layer": p.layer, "angle": p.base_angle, "max_rows": p.max_rows})).collect();
                lay.push(json!({"species": name, "mode": mode, "seed": seed, "layers": t.layers, "radius": sh.radius, "petals": petals}));
                if full.contains(&seed) {
                    let bud = grow_bud(s, 0, &sp, &PackSettings::default());
                    std::fs::write(format!("{out}/{name}_{mode}_{seed}.json"), export::flower_json(&bud)).unwrap();
                }
            }
        }
    }
    std::fs::write(format!("{out}/layouts.json"), serde_json::to_string(&lay).unwrap()).unwrap();
}
