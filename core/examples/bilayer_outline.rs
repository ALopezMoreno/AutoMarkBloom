//! A5: the outline as an output. For each blade preset species, grow
//! today's blade outlines (`blade::grow`, the stored-outline pipeline) and
//! bilayer petals whose radial growth has the species' growth field as its
//! angular spectrum, then compare them by elliptic Fourier descriptors.
//!
//! ```text
//! cargo run --release --example bilayer_outline -- <out.json> [seeds]
//! ```
//!
//! Writes every outline (in the petal frame) and descriptor, the
//! species-by-species distance table, and timings. Plot with
//! `tools/bilayer/outlines.py`.

use automark_core::blade::{self, BladeSpecies};
use automark_core::efd;
use automark_core::petal::bilayer::sandbox::{run, Options};
use automark_core::petal::exchange::Scenario;
use automark_core::petal::measure::{best_plane, boundary_loop};
use automark_core::primordium::half_disc;
use automark_core::rng::Pcg32;
use serde_json::json;
use std::time::Instant;

const NH: usize = 8;
/// Margin reach over the primordium radius: today's blades grow from a
/// claw about 1/10 of their length; the bilayer reaches 6x its primordium
/// (more needs a finer mesh near the base, where the shear is largest).
const EXTENSION: f64 = 5.0;

fn dist(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f64>().sqrt()
}

fn mean(v: &[Vec<f64>]) -> Vec<f64> {
    let n = v.len() as f64;
    (0..v[0].len()).map(|i| v.iter().map(|d| d[i]).sum::<f64>() / n).collect()
}

/// The bilayer inputs for a blade species: its field as radial growth,
/// its logistic-map instability on the margin, a little growth noise.
pub fn scenario(name: &str, p: &blade::BladeParams, seed: u64) -> Scenario {
    let mut both = vec![json!({"kind": "blade", "harmonics": p.harmonics, "extension": EXTENSION})];
    if p.instab_r > 3.0 && p.instab_amp > 0.0 {
        both.push(json!({"kind": "logistic", "r": p.instab_r, "amp": p.instab_amp, "sectors": p.instab_sectors, "dir": "radial", "power": 4.0}));
    }
    let v = json!({
        "name": format!("bilayer-blade-{name}"),
        "kind": "single_petal",
        "description": "A5: the species' blade growth field as the angular spectrum of radial growth",
        "seed": seed,
        "rings": 24,
        "thickness": 0.02,
        "claw": 0.2,
        "models": {"bilayer": {
            "complexity": 96, "steps": 24, "frames": 6, "both": both, "thick_growth": 1.5,
            "noise_mid": {"sigma": 0.003, "patch": 0.3}
        }}
    });
    serde_json::from_value(v).expect("scenario")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).expect("usage: bilayer_outline <out.json> [seeds]");
    let seeds: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(4);
    let hd = half_disc(24);
    let mut species = Vec::new();
    let (mut blade_means, mut bil_means) = (Vec::new(), Vec::new());
    for sp in BladeSpecies::presets() {
        let (mut bl, mut bi) = (Vec::new(), Vec::new());
        let (mut bl_out, mut bi_out) = (Vec::new(), Vec::new());
        let (mut t_blade, mut t_bil) = (0.0, 0.0);
        for seed in 1..=seeds {
            // Today's pipeline: one plant's field, one blade.
            let t0 = Instant::now();
            let mut rng = Pcg32::new(seed, 11);
            let mut p = sp.plant(&mut rng);
            p.area = automark_core::outline::AREA;
            let b = blade::grow(&p, &mut rng);
            t_blade += t0.elapsed().as_secs_f64();
            bl.push(efd::petal_descriptor(&b.outline, 0, NH));
            bl_out.push(efd::petal_frame(&b.outline, 0));
            // The bilayer from the same plant's field.
            let t0 = Instant::now();
            let r = run(&scenario(&sp.name, &p, seed), &Options::default(), "", "").expect("run");
            t_bil += t0.elapsed().as_secs_f64();
            let x = &r.frames.last().unwrap().pos;
            let (c, mut n) = best_plane(x);
            if n[2] < 0.0 {
                n = [-n[0], -n[1], -n[2]];
            }
            // e1 = x projected into the plane, e2 = n x e1.
            let d = n[0];
            let e1 = {
                let v = [1.0 - d * n[0], -d * n[1], -d * n[2]];
                let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                [v[0] / l, v[1] / l, v[2] / l]
            };
            let e2 = [n[1] * e1[2] - n[2] * e1[1], n[2] * e1[0] - n[0] * e1[2], n[0] * e1[1] - n[1] * e1[0]];
            let lp = boundary_loop(&hd.mesh);
            let pts: Vec<[f64; 2]> = lp
                .iter()
                .map(|&v| {
                    let q = [x[v][0] - c[0], x[v][1] - c[1], x[v][2] - c[2]];
                    [q[0] * e1[0] + q[1] * e1[1] + q[2] * e1[2], q[0] * e2[0] + q[1] * e2[1] + q[2] * e2[2]]
                })
                .collect();
            let base = lp.iter().position(|&v| v == 0).unwrap_or(0);
            bi.push(efd::petal_descriptor(&pts, base, NH));
            bi_out.push(efd::petal_frame(&pts, base));
            eprintln!(
                "{} seed {seed}: blade {:.2} s, bilayer {:.1} s, descriptor distance {:.3}",
                sp.name,
                t_blade / seed as f64,
                r.manifest.seconds,
                dist(bl.last().unwrap(), bi.last().unwrap())
            );
        }
        // The outline the field aims for (no noise, no mechanics).
        let target = automark_core::petal::bilayer::outline::target_outline(&sp.params.harmonics, EXTENSION, 200);
        let spread = |v: &[Vec<f64>]| {
            let m = mean(v);
            v.iter().map(|d| dist(d, &m)).sum::<f64>() / v.len() as f64
        };
        species.push(json!({
            "name": sp.name,
            "blade_outlines": bl_out, "bilayer_outlines": bi_out, "target_outline": efd::petal_frame(&target, 0),
            "blade_descriptors": bl, "bilayer_descriptors": bi,
            "blade_spread": spread(&bl), "bilayer_spread": spread(&bi),
            "seconds_blade": t_blade / seeds as f64, "seconds_bilayer": t_bil / seeds as f64,
        }));
        blade_means.push(mean(&bl));
        bil_means.push(mean(&bi));
    }
    let names: Vec<String> = BladeSpecies::presets().iter().map(|s| s.name.clone()).collect();
    // Rows: bilayer species; columns: blade species.
    let table: Vec<Vec<f64>> = bil_means.iter().map(|b| blade_means.iter().map(|a| dist(a, b)).collect()).collect();
    for (i, row) in table.iter().enumerate() {
        let best = (0..row.len()).min_by(|&a, &b| row[a].partial_cmp(&row[b]).unwrap()).unwrap();
        eprintln!(
            "bilayer {:>9}: nearest blade species {:>9}  [{}]",
            names[i],
            names[best],
            row.iter().map(|d| format!("{d:.3}")).collect::<Vec<_>>().join(", ")
        );
    }
    let doc = json!({"species": species, "names": names, "distance": table, "harmonics": NH});
    std::fs::write(out, serde_json::to_string(&doc).unwrap()).expect("write");
}
