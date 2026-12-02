//! tune stats  --seeds A..B [--flower K] [--species file.json] [--opening a_in,a_out,c_in,c_out,profile[,len_in,len_out]] [--bud-only] [--frames N] --out stats.json
//! tune species   (prints the built-in peony ranges as JSON)
//! tune screen --seeds A..B [--species file.json] [--bud-only] [--frames N] --out screen.json
//!
//! `stats` writes every flower's statistics plus a per-statistic summary.
//! `screen` pins each species range at its low and then its high end, runs
//! the same seeds, and reports each statistic's change in units of its
//! seed-to-seed spread (common random numbers: the same seeds everywhere).
//! `--opening` sets the species' opening shape, which species JSON does not
//! carry: inner and outer open angle (radians from upright), inner and outer
//! curl, the layer profile exponent, and optionally inner and outer
//! lengthening.
//! Threads: TUNE_THREADS (default: cores); each flower runs single-threaded.

use automark_core::measure::Stats;
use automark_core::Species;
use automark_tune::{flower_stats, knobs, par_map, summarize, Run};
use serde_json::json;
use std::process::exit;

fn usage() -> ! {
    eprintln!("usage: tune stats|screen --seeds A..B [--flower K] [--species file.json] [--opening a_in,a_out,c_in,c_out,profile[,len_in,len_out]] [--bud-only] [--frames N] --out file.json");
    exit(2)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first().cloned() else { usage() };
    if cmd == "species" {
        // The built-in peony ranges as JSON, a starting point for --species.
        println!("{}", serde_json::to_string_pretty(&Species::peony()).unwrap());
        return;
    }
    let (mut seeds, mut flower, mut out) = (1u64..9, 0u64, None::<String>);
    let mut species = Species::peony();
    let mut run = Run::default();
    let mut opening = None::<Vec<f64>>;
    let mut i = 1;
    while i < args.len() {
        let val = || args.get(i + 1).cloned().unwrap_or_else(|| usage());
        match args[i].as_str() {
            "--seeds" => {
                let v = val();
                let (a, b) = v.split_once("..").unwrap_or_else(|| usage());
                seeds = a.parse().unwrap()..b.parse().unwrap();
                i += 2;
            }
            "--flower" => {
                flower = val().parse().unwrap();
                i += 2;
            }
            "--species" => {
                species = Species::from_json(&std::fs::read_to_string(val()).expect("read species")).expect("parse species");
                i += 2;
            }
            "--opening" => {
                let v: Vec<f64> = val().split(',').map(|x| x.parse().unwrap_or_else(|_| usage())).collect();
                if v.len() != 5 && v.len() != 7 {
                    usage()
                }
                opening = Some(v);
                i += 2;
            }
            "--frames" => {
                run.bloom.frames = val().parse().unwrap();
                i += 2;
            }
            "--out" => {
                out = Some(val());
                i += 2;
            }
            "--bud-only" => {
                run.bud_only = true;
                i += 1;
            }
            _ => usage(),
        }
    }
    if let Some(o) = opening {
        species.opening.angle = [o[0], o[1]];
        species.opening.curl = [o[2], o[3]];
        species.opening.profile = o[4];
        if o.len() == 7 {
            species.opening.length = [o[5], o[6]];
        }
    }
    let threads = std::env::var("TUNE_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    let seeds: Vec<u64> = seeds.collect();
    let t0 = std::time::Instant::now();
    let doc = match cmd.as_str() {
        "stats" => {
            let batch: Vec<Stats> = par_map(&seeds, threads, |&s| flower_stats(&species, s, flower, &run));
            json!({
                "species": species.name, "flower": flower, "seeds": seeds,
                "summary": summarize(&batch),
                "flowers": seeds.iter().zip(&batch).map(|(s, st)| json!({"seed": s, "stats": st})).collect::<Vec<_>>(),
            })
        }
        "screen" => {
            let ks = knobs(&species);
            let mut jobs: Vec<(usize, u8, u64)> = seeds.iter().map(|&s| (usize::MAX, 0, s)).collect();
            for (k, _) in ks.iter().enumerate() {
                for side in [1u8, 2] {
                    jobs.extend(seeds.iter().map(|&s| (k, side, s)));
                }
            }
            eprintln!("{} knobs x 2 + base, {} seeds: {} flowers", ks.len(), seeds.len(), jobs.len());
            let done = std::sync::atomic::AtomicUsize::new(0);
            let res: Vec<Stats> = par_map(&jobs, threads, |&(k, side, s)| {
                let sp = match side {
                    0 => &species,
                    1 => &ks[k].low,
                    _ => &ks[k].high,
                };
                let r = flower_stats(sp, s, flower, &run);
                let n = done.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                if n.is_multiple_of(20) {
                    eprintln!("{n}/{} ({:.0}s)", jobs.len(), t0.elapsed().as_secs_f64());
                }
                r
            });
            let n = seeds.len();
            let base = summarize(&res[..n]);
            let mut table = serde_json::Map::new();
            for (k, knob) in ks.iter().enumerate() {
                let lo = summarize(&res[n + 2 * k * n..n + (2 * k + 1) * n]);
                let hi = summarize(&res[n + (2 * k + 1) * n..n + (2 * k + 2) * n]);
                let mut row = serde_json::Map::new();
                for (stat, b) in &base {
                    let (l, h) = (&lo[stat], &hi[stat]);
                    // Change across the range, in units of the base seed spread.
                    let effect = (h.mean - l.mean) / b.std.max(1e-9);
                    row.insert(stat.clone(), json!({"low": l.mean, "high": h.mean, "effect": effect}));
                }
                table.insert(knob.name.clone(), serde_json::Value::Object(row));
            }
            json!({"species": species.name, "flower": flower, "seeds": seeds, "base": base, "knobs": table})
        }
        _ => usage(),
    };
    eprintln!("done in {:.1}s", t0.elapsed().as_secs_f64());
    let text = serde_json::to_string_pretty(&doc).unwrap();
    match out {
        Some(p) => std::fs::write(p, text).expect("write output"),
        None => println!("{text}"),
    }
}
