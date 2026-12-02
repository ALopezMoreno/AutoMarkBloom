//! Tuning harness: runs flowers over fixed seeds and reduces them to the
//! statistics in `automark_core::measure`, for comparison with reference
//! flowers, sensitivity screens and (later) fitting species ranges.
//!
//! Flowers run on several threads, but each flower is computed on its own
//! and results are collected in seed order, so output does not depend on
//! the thread count.

use automark_core::bloom::{self, BloomSettings};
use automark_core::measure::{self, Stats};
use automark_core::{grow_bud, PackSettings, PlantSeed, Species};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Settings for one flower run.
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub pack: PackSettings,
    pub bloom: BloomSettings,
    /// Skip the opening (layout and bud statistics only).
    pub bud_only: bool,
}

/// Statistics of one flower.
pub fn flower_stats(species: &Species, seed: u64, flower: u64, run: &Run) -> Stats {
    let bud = grow_bud(PlantSeed(seed), flower, species, &run.pack);
    let mut s = measure::bud_stats(&bud);
    if !run.bud_only {
        let o = bloom::open_flower(&bud, &run.bloom);
        s.merge(measure::opening_stats(&bud, &o));
    }
    s
}

/// `f` over `jobs` on `threads` threads, results in job order.
pub fn par_map<J: Sync, T: Send>(jobs: &[J], threads: usize, f: impl Fn(&J) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<T>>> = Mutex::new((0..jobs.len()).map(|_| None).collect());
    std::thread::scope(|sc| {
        for _ in 0..threads.max(1) {
            sc.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= jobs.len() {
                    break;
                }
                let r = f(&jobs[i]);
                out.lock().unwrap()[i] = Some(r);
            });
        }
    });
    out.into_inner().unwrap().into_iter().map(|x| x.unwrap()).collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub mean: f64,
    pub std: f64,
    pub min: f64,
    pub max: f64,
    pub n: usize,
}

pub fn summary(v: &[f64]) -> Summary {
    let v: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    let n = v.len();
    if n == 0 {
        return Summary { mean: f64::NAN, std: f64::NAN, min: f64::NAN, max: f64::NAN, n };
    }
    let mean = v.iter().sum::<f64>() / n as f64;
    let std = (v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / n as f64).sqrt();
    let min = v.iter().copied().fold(f64::MAX, f64::min);
    let max = v.iter().copied().fold(f64::MIN, f64::max);
    Summary { mean, std, min, max, n }
}

/// Per-scalar summary over a batch of flowers.
pub fn summarize(batch: &[Stats]) -> BTreeMap<String, Summary> {
    let mut keys: Vec<String> = batch.iter().flat_map(|s| s.scalars.keys().cloned()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .map(|k| {
            let v: Vec<f64> = batch.iter().filter_map(|s| s.scalars.get(&k).copied()).collect();
            (k, summary(&v))
        })
        .collect()
}

/// One species parameter the screen can move: a `[lo, hi]` range field of
/// `Species` (by JSON name), or a field of the opening shape.
#[derive(Clone, Debug)]
pub struct Knob {
    pub name: String,
    pub low: Species,
    pub high: Species,
}

fn with_field(base: &Species, field: &str, value: serde_json::Value) -> Species {
    let mut v = serde_json::to_value(base).expect("species serializes");
    v[field] = value;
    let mut s: Species = serde_json::from_value(v).expect("species round-trips");
    s.opening = base.opening.clone();
    s
}

/// The knobs of a species for a one-at-a-time screen. Each range is pinned
/// at its low end, then at its high end (a zero-width range is moved 10%
/// either side). Opening angles, curls, lengthening and the layer profile are moved too.
pub fn knobs(base: &Species) -> Vec<Knob> {
    let v = serde_json::to_value(base).expect("species serializes");
    let mut out = Vec::new();
    for (k, x) in v.as_object().expect("object") {
        let Some(a) = x.as_array() else { continue };
        if a.len() != 2 {
            continue;
        }
        let (lo, hi) = (a[0].as_f64().unwrap(), a[1].as_f64().unwrap());
        let int = a[0].is_u64();
        let (l, h) = if hi > lo { (lo, hi) } else { (lo * 0.9, hi * 1.1) };
        let pin = |y: f64| if int { serde_json::json!([y as u64, y as u64]) } else { serde_json::json!([y, y]) };
        out.push(Knob { name: k.clone(), low: with_field(base, k, pin(l)), high: with_field(base, k, pin(h)) });
    }
    let o = &base.opening;
    let mut push = |name: &str, f: &dyn Fn(&mut Species, f64)| {
        let (mut l, mut h) = (base.clone(), base.clone());
        f(&mut l, 0.8);
        f(&mut h, 1.2);
        out.push(Knob { name: name.into(), low: l, high: h });
    };
    let (a0, a1, c0, c1, pr) = (o.angle[0], o.angle[1], o.curl[0], o.curl[1], o.profile);
    let (l0, l1) = (o.length[0], o.length[1]);
    push("opening.angle_inner", &|s, k| s.opening.angle[0] = a0 * k);
    push("opening.angle_outer", &|s, k| s.opening.angle[1] = a1 * k);
    push("opening.curl_inner", &|s, k| s.opening.curl[0] = (c0 * k).min(1.0));
    push("opening.curl_outer", &|s, k| s.opening.curl[1] = c1 * k);
    push("opening.profile", &|s, k| s.opening.profile = pr * k);
    push("opening.length_inner", &|s, k| s.opening.length[0] = l0 * k);
    push("opening.length_outer", &|s, k| s.opening.length[1] = l1 * k);
    out
}
