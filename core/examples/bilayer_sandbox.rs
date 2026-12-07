//! Bilayer petal in the single-petal sandbox (branch A, step A4).
//!
//! ```text
//! cargo run --release --example bilayer_sandbox -- <scenario.json> <ledger dir> [--rings N] [--complexity K] [--seed S] [--iterations I]
//! ```
//!
//! Steps the bilayer chain through development, relaxes each frame with the
//! shell energy and self-contact, and writes the run to the ledger in the
//! exchange format. Render with `tools/bilayer/render.py`.

use automark_core::petal::bilayer::sandbox::{run, Options};
use automark_core::petal::exchange::{self, Scenario};
use std::path::Path;
use std::process::Command;

fn git(args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .get(1)
        .expect("usage: bilayer_sandbox <scenario.json> <ledger dir> [--rings N] [--complexity K] [--seed S] [--iterations I]");
    let ledger = args.get(2).map(String::as_str).unwrap_or("studies/ledger");
    let mut opts = Options::default();
    let mut i = 3;
    while i + 1 < args.len() {
        let v: u64 = args[i + 1].parse().expect("number");
        match args[i].as_str() {
            "--rings" => opts.rings = Some(v as usize),
            "--complexity" => opts.complexity = Some(v as usize),
            "--seed" => opts.seed = Some(v),
            "--iterations" => opts.iterations = Some(v as usize),
            o => panic!("unknown option {o}"),
        }
        i += 2;
    }
    let sc = Scenario::load(Path::new(path)).unwrap_or_else(|e| panic!("{e}"));
    let r = run(&sc, &opts, &git(&["rev-parse", "--abbrev-ref", "HEAD"]), &git(&["rev-parse", "HEAD"])).unwrap_or_else(|e| panic!("{e}"));
    let dir = exchange::write_run(Path::new(ledger), &r.manifest, &r.frames, &r.measures).expect("write run");
    eprintln!(
        "{}: {} vertices, k {}, {:.1} s, iterations {}; waves {:.1}, margin rms {:.4}, total K {:.3}, cone lift {:.4} -> {}",
        sc.name,
        r.manifest.info["vertices"],
        r.model.inputs.complexity,
        r.manifest.seconds,
        r.manifest.info["iterations"],
        r.measures.margin_waves,
        r.measures.margin_rms,
        r.measures.total_gaussian,
        r.manifest.info["cone_lift"],
        dir.display()
    );
}
