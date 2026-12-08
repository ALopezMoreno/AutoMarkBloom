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
//!   --without-ca, --without-markov, --without-logistic   switch an ingredient off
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
/// energy, iterations and contact rebuilds. Two stages: first with a
/// coarse contact gap (half a mean edge), whose candidate search is cheap
/// and which already stops the sheet passing through itself; then with the
/// true gap (the thickness) from there, where little moves.
pub fn settle(body: &Body, thickness: f64, iterations: usize, seed: u64, rescale: bool) -> (Vec<[f64; 3]>, f64, usize, usize, f64) {
    let (mesh, rest) = (&body.mesh, &body.rest);
    let kmax = rest.k_stretch.iter().cloned().fold(0.0, f64::max);
    // A body that starts at primordium size (the Prescribed model's) is
    // first scaled, pins included, by the geometric mean ratio of rest to
    // start edge length (an arithmetic mean over-stretches it); a colony's body already starts at its grown size.
    let cur = mesh.edge_lengths(&body.start);
    let s = if rescale { (rest.length.iter().zip(&cur).map(|(r, c)| (r / c.max(1e-300)).ln()).sum::<f64>() / cur.len().max(1) as f64).exp() } else { 1.0 };
    let mut x: Vec<[f64; 3]> = body.start.iter().map(|p| [s * p[0], s * p[1], s * p[2]]).collect();
    let mut rng = Pcg32::new(seed, 7);
    // No trial step may move a vertex more than half a short edge (the
    // 2nd percentile), or a step can fold a small triangle over.
    let mut sorted = rest.length.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let short_edge = sorted[sorted.len() / 50];
    // A whisker off the plane to break its symmetry, small against the
    // shortest edges so no triangle starts folded.
    for p in x.iter_mut() {
        p[2] += 0.05 * short_edge * (rng.f64() - 0.5);
    }
    let ftol = 1e-5 * kmax * thickness;
    let mean_edge = rest.length.iter().sum::<f64>() / rest.length.len().max(1) as f64;
    let (mut used, mut rebuilds, mut e, mut resid) = (0, 0, 0.0, 0.0);
    for gap in [thickness.max(COARSE * mean_edge), thickness] {
        let mut contact = SelfContact::new(mesh, gap, 5.0 * kmax, 2);
        let (en, it) = colony::relax::lbfgs(&mut x, &body.pinned, iterations, ftol, 10, 0.5 * short_edge, |x, g| shell::energy(mesh, rest, x, g) + contact.energy(mesh, x, g));
        used += it;
        if gap == thickness {
            let mut g = vec![[0.0; 3]; mesh.n];
            shell::energy(mesh, rest, &x, &mut g);
            contact.energy(mesh, &x, &mut g);
            resid = g.iter().zip(&body.pinned).filter(|(_, p)| !**p).map(|(v, _)| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()).fold(0.0, f64::max) / ftol;
        }
        if std::env::var("COLONY_DEBUG").is_ok() {
            eprintln!("stage gap {gap:.4}: e {en:.4e} it {it} rebuilds {}", contact.rebuilds);
        }
        rebuilds += contact.rebuilds;
        e = en;
    }
    (x, e, used, rebuilds, resid)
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
    for (flagname, off) in [("ca", 0), ("markov", 1), ("logistic", 2)] {
        if args.iter().any(|a| a == &format!("--without-{flagname}")) {
            match off {
                0 => sc.ingredients.cellular_automaton = false,
                1 => sc.ingredients.markov = false,
                _ => sc.ingredients.logistic_map = false,
            }
            sc.name = format!("{}-no-{flagname}", sc.name);
        }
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
    // The grown sheet's thickness (the scenario's, scaled with the petal).
    let h = st.cells.iter().map(|c| c.thick).sum::<f64>() / st.cells.len() as f64;
    let t1 = Instant::now();
    let (x, e, used, rebuilds, resid) = if flag("--grow-only") { (body.start.clone(), 0.0, 0, 0, f64::NAN) } else { settle(&body, h, iterations, sc.seed, via_fields) };
    let relax_secs = t1.elapsed().as_secs_f64();
    let measures = measure::measure(&body.mesh, &x, &margin, base);

    let commit = git(&["rev-parse", "HEAD"]);
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]);
    let mut info = BTreeMap::new();
    info.insert("iterations".into(), serde_json::json!(used));
    info.insert("energy".into(), serde_json::json!(e));
    // Largest force (shell and contact) left on a free vertex over the
    // convergence tolerance: below 1 means converged.
    info.insert("force_over_tol".into(), serde_json::json!(resid));
    info.insert("converged".into(), serde_json::json!(resid < 1.0));
    let mut g = vec![[0.0; 3]; body.mesh.n];
    shell::energy(&body.mesh, &body.rest, &x, &mut g);
    if std::env::var("COLONY_DEBUG").is_ok() {
        let (iv, _) = g.iter().enumerate().filter(|(i, _)| !body.pinned[*i]).map(|(i, v)| (i, (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt())).fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
        eprintln!("max force at {iv}: cell {:?}", st.cells.get(iv).map(|c| (c.pos, c.on_base, c.on_arc, c.fate)));
        for (k, h) in body.mesh.hinges.iter().enumerate() {
            if h.v.contains(&iv) || h.a == iv || h.b == iv {
                let th = automark_core::shell::dihedral(&x, h);
                eprintln!("  hinge {:?} theta {th:.3} rest {:.3} kb {:.3e}", h.v, body.rest.angle[k], body.rest.k_bend[k]);
            }
        }
    }
    info.insert("contact_rebuilds".into(), serde_json::json!(rebuilds));
    info.insert("vertices".into(), serde_json::json!(body.mesh.n));
    info.insert("cells".into(), serde_json::json!(st.cells.len()));
    info.insert("grown_thickness".into(), serde_json::json!(h));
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
        "{} seed {}: {} cells {:?}, grow {grow_secs:.2} s, relax {relax_secs:.1} s ({used} it, force/tol {resid:.2e}); area {:.2}, waves {:.1}, margin rms {:.4}, total K {:.3} -> {}",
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

/// Coarse contact gap of the first relaxation stage, in mean edges.
const COARSE: f64 = 0.25;
