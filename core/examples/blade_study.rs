//! Fourier growth-field petals: grow, measure, fit.
//!
//! cargo run --release --example blade_study -- species  out.json [more-species.json]
//! cargo run --release --example blade_study -- transfer out.json
//! cargo run --release --example blade_study -- measure  outlines.json out.json
//! cargo run --release --example blade_study -- fit      target.json out.json
//!
//! Every blade record carries its outline (petal frame), its elliptic Fourier
//! descriptors (12 harmonics, 48 numbers) and its radial harmonics seen from
//! the base, which compare with the growth field's input harmonics.

use automark_core::blade::{self, BladeParams, BladeSpecies};
use automark_core::efd;
use automark_core::rng::{derive, Pcg32};
use serde_json::{json, Value};

const NH: usize = 12;
const RAYS: usize = 512;

fn par_map<T: Send, R: Send>(items: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let n = items.len();
    let slots: Vec<std::sync::Mutex<Option<T>>> = items.into_iter().map(|t| std::sync::Mutex::new(Some(t))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map_or(1, |v| v.get()).min(16);
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= n {
                            return mine;
                        }
                        let t = slots[i].lock().unwrap().take().unwrap();
                        mine.push((i, f(t)));
                    }
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

/// Measurements of a mask and its traced outline.
fn measure(mask: &[bool], outline: &[[f64; 2]]) -> Value {
    let base = blade::nearest(outline, [blade::BX, blade::BY]);
    let frame = efd::petal_frame(outline, base);
    let d = efd::efd(&frame, NH);
    let r = blade::radial_profile(mask, RAYS);
    let step = (frame.len() / 400).max(1);
    let thin: Vec<[f64; 2]> = frame.iter().step_by(step).copied().collect();
    json!({
        "efd": d.iter().flatten().copied().collect::<Vec<f64>>(),
        "radial": blade::radial_harmonics(&r, NH),
        "outline": thin,
    })
}

fn grow_record(p: &BladeParams, seed: u64) -> Value {
    let mut rng = Pcg32::new(seed, 7);
    let b = blade::grow(p, &mut rng);
    let mut m = measure(&b.mask, &b.outline);
    m["sweeps"] = json!(b.sweeps);
    m["cells"] = json!(b.cells);
    m["clipped"] = json!(b.clipped);
    m["input"] = json!(p.harmonics);
    m
}

/// The presets, plus any species in `extra` (a JSON list of BladeSpecies).
fn species(extra: Option<&String>) -> Value {
    let (plants, petals) = (10u64, 6u64);
    let mut all = BladeSpecies::presets();
    if let Some(path) = extra {
        let more: Vec<BladeSpecies> = serde_json::from_value(read(path)).expect("species list");
        all.extend(more);
    }
    let mut jobs = Vec::new();
    for (si, sp) in all.iter().enumerate() {
        for plant in 0..plants {
            let mut prng = Pcg32::new(derive(si as u64 * 1000 + plant, 1), 3);
            let p = overrides(sp.plant(&mut prng));
            for petal in 0..petals {
                jobs.push((sp.name.clone(), plant, petal, p.clone(), derive(si as u64 * 1000 + plant, 100 + petal)));
            }
        }
    }
    let recs = par_map(jobs, |(name, plant, petal, p, seed)| {
        let mut r = grow_record(&p, seed);
        r["species"] = json!(name);
        r["plant"] = json!(plant);
        r["petal"] = json!(petal);
        r
    });
    json!({ "presets": all, "blades": recs })
}

/// Random growth fields around a petal-like base; for each harmonic, how much
/// of the input coefficient comes out in the grown outline.
fn transfer() -> Value {
    let mut jobs = Vec::new();
    for (ci, &coh) in [0.0, 1.0, 3.0].iter().enumerate() {
        for (ni, &sig) in [0.0, 0.25].iter().enumerate() {
            for k in 0..48u64 {
                let mut rng = Pcg32::new(derive(k, 50 + ci as u64 * 10 + ni as u64), 9);
                let mut h = vec![[0.0; 2]; NH];
                h[0][0] = 0.8;
                h[1][0] = -0.25;
                for (i, ab) in h.iter_mut().enumerate().skip(1).take(9) {
                    let amp = 0.06;
                    ab[0] += rng.range(-amp, amp);
                    ab[1] += rng.range(-amp, amp);
                }
                let p = BladeParams { harmonics: h, cohesion: coh, noise_sigma: sig, area: 10_000, ..BladeParams::default() };
                jobs.push((coh, sig, p, derive(k, 900 + ci as u64 * 10 + ni as u64)));
            }
        }
    }
    let recs = par_map(jobs, |(coh, sig, p, seed)| {
        let mut r = grow_record(&p, seed);
        r["cohesion"] = json!(coh);
        r["noise_sigma"] = json!(sig);
        r.as_object_mut().unwrap().remove("outline");
        r
    });
    json!({ "blades": recs })
}

/// `BLADE_OVERRIDE='{"polarity": 0.5}'` overrides parameters of every preset.
fn overrides(p: BladeParams) -> BladeParams {
    match std::env::var("BLADE_OVERRIDE") {
        Ok(o) => {
            let mut v = serde_json::to_value(&p).unwrap();
            for (k, x) in serde_json::from_str::<Value>(&o).unwrap().as_object().unwrap() {
                v[k] = x.clone();
            }
            serde_json::from_value(v).unwrap()
        }
        Err(_) => p,
    }
}

fn read(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("read input")).expect("parse input")
}

fn outline_of(v: &Value) -> Vec<[f64; 2]> {
    serde_json::from_value(v["outline"].clone()).expect("outline")
}

/// Real outlines: {"outlines": [{"name", "outline": [[x,y]..], "base": i}]}.
fn measure_file(path: &str) -> Value {
    let inp = read(path);
    let items: Vec<Value> = inp["outlines"].as_array().unwrap().clone();
    let recs = par_map(items, |v| {
        let o = outline_of(&v);
        let base = v["base"].as_u64().unwrap() as usize;
        let frame = efd::petal_frame(&o, base);
        let mask = blade::rasterize(&frame, 12_000.0);
        let outline = blade::trace(&mask);
        let mut m = measure(&mask, &outline);
        m["name"] = v["name"].clone();
        m
    });
    json!({ "outlines": recs })
}

/// Fit the growth field's harmonics so the grown blade's radial profile
/// matches a target outline's: start from the target's own radial
/// harmonics, then correct by the measured error a few times.
fn fit(path: &str) -> Value {
    let inp = read(path);
    let o = outline_of(&inp);
    let base = inp["base"].as_u64().unwrap() as usize;
    let frame = efd::petal_frame(&o, base);
    let mask = blade::rasterize(&frame, 12_000.0);
    let target = blade::radial_harmonics(&blade::radial_profile(&mask, RAYS), NH);
    let mut params = BladeParams { harmonics: target.clone(), ..BladeParams::default() };
    if let Some(over) = inp.get("params") {
        let mut v = serde_json::to_value(&params).unwrap();
        for (k, x) in over.as_object().unwrap() {
            v[k] = x.clone();
        }
        params = serde_json::from_value(v).unwrap();
        params.harmonics = target.clone();
    }
    let seeds: Vec<u64> = (0..8).collect();
    let mut history = Vec::new();
    for it in 0..6 {
        let grown = par_map(seeds.clone(), |s| grow_record(&params, derive(s, 4242 + it)));
        let mut mean = [[0.0; 2]; NH];
        for g in &grown {
            let r: Vec<[f64; 2]> = serde_json::from_value(g["radial"].clone()).unwrap();
            for (m, x) in mean.iter_mut().zip(&r) {
                m[0] += x[0] / seeds.len() as f64;
                m[1] += x[1] / seeds.len() as f64;
            }
        }
        let err: f64 = mean.iter().zip(&target).map(|(m, t)| (m[0] - t[0]).powi(2) + (m[1] - t[1]).powi(2)).sum::<f64>().sqrt();
        history.push(json!({ "iteration": it, "harmonics": params.harmonics, "radial_error": err, "grown": grown }));
        for (h, (m, t)) in params.harmonics.iter_mut().zip(mean.iter().zip(&target)) {
            h[0] += t[0] - m[0];
            h[1] += t[1] - m[1];
        }
    }
    let best = history.iter().min_by(|a, b| a["radial_error"].as_f64().partial_cmp(&b["radial_error"].as_f64()).unwrap()).unwrap()["iteration"].clone();
    json!({ "target_name": inp.get("name").cloned().unwrap_or(Value::Null), "target_radial": target, "best_iteration": best, "history": history })
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = match a.get(1).map(String::as_str) {
        Some("species") => (species(a.get(3)), &a[2]),
        Some("transfer") => (transfer(), &a[2]),
        Some("measure") => (measure_file(&a[2]), &a[3]),
        Some("fit") => (fit(&a[2]), &a[3]),
        _ => panic!("usage: blade_study species|transfer|measure|fit ..."),
    };
    std::fs::write(out.1, serde_json::to_string(&out.0).unwrap()).expect("write");
}
