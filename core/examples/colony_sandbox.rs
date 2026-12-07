//! Single-petal sandbox for the cell colony (Branch B).
//!
//! ```text
//! cargo run --release --example colony_sandbox -- <scenario.json> <ledger dir> [options]
//!   --rules <file>     colony rules (a `models.colony` block) when the scenario has none
//!   --seed <n>         override the scenario's seed
//!   --steps <n>        override the rules' development steps
//!   --iterations <n>   L-BFGS iteration cap (default 40000)
//!   --grow-only        grow and export the colony, skip the mechanics
//!   --via-fields       relax the coarse-grained fields (Prescribed) instead of the cells
//! ```
//!
//! Grows a colony from its founders by the scenario's rules alone, relaxes
//! its rest state with the shared shell energy and self-contact (the claw
//! pinned), and writes the run in the exchange format, plus `colony.json`
//! (every cell's state and the triangulation) in the run folder.

use automark_core::petal::colony::{self, Colony, Rules};
use automark_core::petal::exchange::{self, Frame, Manifest, Scenario};
use automark_core::petal::measure;
use automark_core::petal::{Body, PetalModel, Prescribed};
use automark_core::rng::Pcg32;
use automark_core::shell::{self, SelfContact};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

fn git(args: &[&str]) -> String {
    Command::new("git").args(args).output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// Relax a body with the shell energy and self-contact; returns positions,
/// energy and iterations.
pub fn settle(body: &Body, thickness: f64, iterations: usize, seed: u64) -> (Vec<[f64; 3]>, f64, usize, usize) {
    let (mesh, rest) = (&body.mesh, &body.rest);
    let kmax = rest.k_stretch.iter().cloned().fold(0.0, f64::max);
    let mut contact = SelfContact::new(mesh, thickness, 5.0 * kmax, 2);
    let mut x = body.start.clone();
    let mut rng = Pcg32::new(seed, 7);
    let scale = x.iter().map(|p| p[0].abs().max(p[1].abs())).fold(0.0, f64::max).max(1.0);
    for p in x.iter_mut() {
        p[2] += 1e-2 * scale * (rng.f64() - 0.5);
    }
    let ftol = 1e-5 * kmax * thickness;
    let mean_edge = rest.length.iter().sum::<f64>() / rest.length.len().max(1) as f64;
    let (e, used) = colony::relax::lbfgs(&mut x, &body.pinned, iterations, ftol, 10, 0.5 * mean_edge, |x, g| shell::energy(mesh, rest, x, g) + contact.energy(mesh, x, g));
    (x, e, used, contact.rebuilds)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: colony_sandbox <scenario.json> <ledger dir> [options]");
    let ledger = args.get(2).map(String::as_str).unwrap_or("studies/ledger");
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let flag = |name: &str| args.iter().any(|a| a == name);
    let mut sc = Scenario::load(Path::new(path)).unwrap_or_else(|e| panic!("{e}"));
    if let Some(f) = opt("--rules") {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&f).expect("rules file")).expect("rules json");
        sc.models.insert("colony".into(), v);
    }
    if let Some(s) = opt("--seed") {
        sc.seed = s.parse().expect("seed");
    }
    let mut rules: Rules = sc.models.get("colony").map(|v| serde_json::from_value(v.clone()).expect("colony rules")).unwrap_or_default();
    if let Some(s) = opt("--steps") {
        rules.steps = s.parse().expect("steps");
    }
    sc.models.insert("colony".into(), serde_json::to_value(&rules).unwrap());
    let iterations: usize = opt("--iterations").and_then(|s| s.parse().ok()).unwrap_or(40_000);
    let model = Colony::new(rules, sc.ingredients, sc.thickness, sc.claw);

    let t0 = Instant::now();
    let mut st = model.init(sc.seed);
    let mut rng = Pcg32::new(sc.seed, 0xB5);
    model.develop(&mut st, &mut rng);
    let grow_secs = t0.elapsed().as_secs_f64();
    let fields = model.to_fields(&st);

    let via_fields = flag("--via-fields");
    let (body, name, base) = if via_fields {
        let p = Prescribed { fields: fields.clone(), claw: sc.claw };
        (p.body(&p.init(sc.seed)), "colony_fields", 0usize)
    } else {
        (model.body(&st), "colony", 0usize)
    };
    let margin: Vec<bool> = if via_fields {
        let hd = automark_core::primordium::half_disc(fields.rings);
        hd.base.iter().map(|b| !b).collect()
    } else {
        st.cells.iter().map(|c| !c.on_base).collect()
    };
    let t1 = Instant::now();
    let (x, e, used, rebuilds) = if flag("--grow-only") { (body.start.clone(), 0.0, 0, 0) } else { settle(&body, sc.thickness, iterations, sc.seed) };
    let relax_secs = t1.elapsed().as_secs_f64();
    let measures = measure::measure(&body.mesh, &x, &margin, base);

    let commit = git(&["rev-parse", "HEAD"]);
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]);
    let mut info = BTreeMap::new();
    info.insert("iterations".into(), serde_json::json!(used));
    info.insert("energy".into(), serde_json::json!(e));
    info.insert("contact_rebuilds".into(), serde_json::json!(rebuilds));
    info.insert("vertices".into(), serde_json::json!(body.mesh.n));
    info.insert("cells".into(), serde_json::json!(st.cells.len()));
    info.insert("divisions".into(), serde_json::json!(st.divisions));
    info.insert("grow_seconds".into(), serde_json::json!(grow_secs));
    info.insert("relax_seconds".into(), serde_json::json!(relax_secs));
    let manifest = Manifest {
        run_id: exchange::run_id(&sc.name, name, sc.seed, &commit),
        model: name.into(),
        branch,
        commit,
        scenario: sc.clone(),
        seed: sc.seed,
        ingredients: model.ingredients(),
        seconds: grow_secs + relax_secs,
        frames: 1,
        info,
    };
    let frames = vec![Frame { t: 1.0, pos: x, tris: Some(body.mesh.tris.clone()), fields: Some(fields) }];
    let dir = exchange::write_run(Path::new(ledger), &manifest, &frames, &measures).expect("write run");
    std::fs::write(dir.join("colony.json"), serde_json::to_string(&colony::export(&st)).unwrap()).expect("colony.json");
    let fates = st.cells.iter().fold(BTreeMap::new(), |mut m, c| {
        *m.entry(format!("{:?}", c.fate)).or_insert(0usize) += 1;
        m
    });
    eprintln!(
        "{} seed {}: {} cells {:?}, grow {grow_secs:.2} s, relax {relax_secs:.1} s ({used} it); area {:.2}, waves {:.1}, margin rms {:.4}, total K {:.3} -> {}",
        sc.name,
        sc.seed,
        st.cells.len(),
        fates,
        measures.area,
        measures.margin_waves,
        measures.margin_rms,
        measures.total_gaussian,
        dir.display()
    );
}
