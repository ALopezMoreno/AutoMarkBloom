//! Sharp folds and timing of opening petals across complexity:
//! `cargo run --release --example spike -- <species> <seed> [<seed> ...]`
//!
//! Every petal surface (bud and open, whatever its control grid) is drawn
//! the way the viewer draws it and sampled on one common 41 x 73 grid, so
//! grids of different resolution are compared on the same footing. A fold
//! is the angle between the normals of neighbouring sample quads. Per
//! region (side margins of the upper third, the tip rows, the rest) it
//! reports the share of quads folded more than 45 degrees and the 99th
//! percentile fold, plus the worst side-margin fold on the guard
//! (outermost) layer, the opening's wall time and its worst overlap.
//!
//! Env: CS="1,2,4" (complexities, default 1), FRAMES, ITERS, FLOWER, BUDONLY.
use automark_core::bloom::{self, BloomSettings};
use automark_core::sheet::{resample, NU, NV};
use automark_core::{grow_bud, PackSettings, PlantSeed, Species};
use std::time::Instant;

/// Common sampling grid (across, along).
const SU: usize = 4 * (NU - 1) + 1;
const SV: usize = 4 * (NV - 1) + 1;

fn n_of(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let d1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let d2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [d1[1] * d2[2] - d1[2] * d2[1], d1[2] * d2[0] - d1[0] * d2[2], d1[0] * d2[1] - d1[1] * d2[0]];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-15);
    [n[0] / l, n[1] / l, n[2] / l]
}

const REGIONS: [&str; 3] = ["side", "tip", "rest"];

/// Folds (degrees) of one control grid (`nu` x `nv`), by region.
fn folds(ctrl: &[[f64; 3]], nu: usize, nv: usize) -> [Vec<f64>; 3] {
    let x = resample(ctrl, nu, nv, SU, SV);
    let qn = |c: usize, a: usize| {
        let p = |c: usize, a: usize| x[a * SU + c];
        let n1 = n_of(p(c, a), p(c + 1, a), p(c, a + 1));
        let n2 = n_of(p(c + 1, a + 1), p(c, a + 1), p(c + 1, a));
        let n = [n1[0] + n2[0], n1[1] + n2[1], n1[2] + n2[2]];
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-15);
        [n[0] / l, n[1] / l, n[2] / l]
    };
    let ang = |a: [f64; 3], b: [f64; 3]| (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).clamp(-1.0, 1.0).acos().to_degrees();
    let mut out: [Vec<f64>; 3] = Default::default();
    for a in 0..SV - 1 {
        for c in 0..SU - 1 {
            let n = qn(c, a);
            let mut here = 0.0f64;
            if c + 2 < SU {
                here = here.max(ang(n, qn(c + 1, a)));
            }
            if a + 2 < SV {
                here = here.max(ang(n, qn(c, a + 1)));
            }
            let (fu, fv) = (c as f64 / (SU - 2) as f64, a as f64 / (SV - 2) as f64);
            let r = if fv >= 0.9 {
                1
            } else if !(0.2..=0.8).contains(&fu) && fv >= 2.0 / 3.0 {
                0
            } else {
                2
            };
            out[r].push(here);
        }
    }
    out
}

fn report(label: &str, grids: &[&[[f64; 3]]], nu: usize, nv: usize) -> String {
    let mut all: [Vec<f64>; 3] = Default::default();
    for g in grids {
        let f = folds(g, nu, nv);
        for r in 0..3 {
            all[r].extend_from_slice(&f[r]);
        }
    }
    let mut s = format!("{label}:");
    for (r, v) in all.iter_mut().enumerate() {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let over = 100.0 * v.iter().filter(|&&x| x > 45.0).count() as f64 / v.len().max(1) as f64;
        let p99 = v[((v.len() as f64 * 0.99) as usize).min(v.len() - 1)];
        s += &format!(" {} {over:4.1}%>45 p99 {p99:5.1} |", REGIONS[r]);
    }
    s
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let species = Species::builtin(&a[0]).expect("species");
    let flower: u64 = std::env::var("FLOWER").map_or(0, |v| v.parse().unwrap());
    let cs: Vec<f64> = std::env::var("CS").unwrap_or("1".into()).split(',').map(|x| x.parse().unwrap()).collect();
    let env = |k: &str| std::env::var(k).ok().map(|v| v.parse::<f64>().unwrap());
    for seed in a[1..].iter().map(|x| x.parse::<u64>().unwrap()) {
        let bud = grow_bud(PlantSeed(seed), flower, &species, &PackSettings::default());
        let g: Vec<&[[f64; 3]]> = bud.sheets.iter().map(|s| s.pos.as_slice()).collect();
        println!("seed {seed:>4} {}", report("bud      ", &g, NU, NV));
        if std::env::var("BUDONLY").is_ok() {
            continue;
        }
        let top = bud.sheets.iter().map(|s| s.layer).max().unwrap();
        for &c in &cs {
            let mut s = BloomSettings { complexity: c, ..BloomSettings::default() };
            if let Some(v) = env("FRAMES") {
                s.frames = v as usize;
            }
            if let Some(v) = env("ITERS") {
                s.relax.iterations = v as usize;
            }
            let t = Instant::now();
            let o = bloom::open_flower(&bud, &s);
            let secs = t.elapsed().as_secs_f64();
            let (nu, nv) = o.grid;
            let last = o.frames.last().unwrap();
            let open: Vec<&[[f64; 3]]> = last.pos.iter().map(|p| p.as_slice()).collect();
            let guard = bud
                .sheets
                .iter()
                .enumerate()
                .filter(|(_, s)| s.layer == top)
                .map(|(p, _)| folds(&last.pos[p], nu, nv)[0].iter().cloned().fold(0.0, f64::max))
                .fold(0.0, f64::max);
            println!(
                "     C={c:<4} {} guard side max {guard:5.1} overlap {:.2} | grid {nu}x{nv} open {secs:.1}s",
                report("open", &open, nu, nv),
                last.max_overlap
            );
        }
    }
}
