//! Single-petal sandbox (Phase 0.3): one petal on a fixed attachment, no
//! flower, run from a scenario file and recorded in a run ledger.
//!
//! ```text
//! cargo run --release --example petal_sandbox -- <scenario.json> <ledger dir> [iterations]
//! ```
//!
//! The scenario's inputs build the model (for now only `prescribed`, fields
//! given by the scenario; the branches add theirs), the model's rest state
//! is relaxed with the shell energy and self-contact, the claw pinned, and
//! the run is written in the exchange format (`petal::exchange`) with the
//! measurement kit's numbers. Render with `tools/sandbox/render.py`.

use automark_core::petal::exchange::{self, Frame, Manifest, Scenario};
use automark_core::petal::measure;
use automark_core::petal::{PetalModel, Prescribed, PrescribedInputs};
use automark_core::primordium::half_disc;
use automark_core::rng::Pcg32;
use automark_core::shell::{self, SelfContact};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

fn git(args: &[&str]) -> String {
    Command::new("git").args(args).output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args.get(1).expect("usage: petal_sandbox <scenario.json> <ledger dir> [iterations]");
    let ledger = args.get(2).map(String::as_str).unwrap_or("studies/ledger");
    let iterations: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(200_000);
    let sc = Scenario::load(Path::new(path)).unwrap_or_else(|e| panic!("{e}"));
    let inputs: PrescribedInputs = sc.models.get("prescribed").map(|v| serde_json::from_value(v.clone()).expect("prescribed inputs")).unwrap_or_default();
    let model = Prescribed { fields: inputs.fields(sc.rings, sc.thickness), claw: sc.claw };
    let state = model.init(sc.seed);
    let body = model.body(&state);
    let (mesh, rest) = (&body.mesh, &body.rest);

    let kmax = rest.k_stretch.iter().cloned().fold(0.0, f64::max);
    let mut contact = SelfContact::new(mesh, sc.thickness, 5.0 * kmax, 2);
    let mut x = body.start.clone();
    let mut rng = Pcg32::new(sc.seed, 7);
    for p in x.iter_mut() {
        p[2] += 1e-2 * (rng.f64() - 0.5);
    }
    let dt = shell::stable_dt(mesh, rest) / 3.0;
    // Converged once no vertex feels more than a hundred-thousandth of the
    // force of the stiffest edge stretched by one thickness.
    let ftol = 1e-5 * kmax * sc.thickness;
    let t0 = Instant::now();
    let (e, used) = shell::fire_until(&mut x, &body.pinned, iterations, dt, ftol, |x, g| shell::energy(mesh, rest, x, g) + contact.energy(mesh, x, g));
    let secs = t0.elapsed().as_secs_f64();

    // Margin: every boundary vertex except the base edge.
    let hd = half_disc(sc.rings);
    let margin: Vec<bool> = (0..mesh.n).map(|v| !hd.base[v]).collect();
    let mut measures = measure::measure(mesh, &x, &margin, 0);
    // Compare curvature away from the claw, where the pin doesn't skew it.
    measures.away = Some(measure::measure_region(mesh, &x, &measure::away_from_pins(&body.start, &body.pinned, sc.claw)));

    let commit = git(&["rev-parse", "HEAD"]);
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]);
    let mut info = BTreeMap::new();
    info.insert("iterations".into(), serde_json::json!(used));
    info.insert("energy".into(), serde_json::json!(e));
    info.insert("contact_rebuilds".into(), serde_json::json!(contact.rebuilds));
    info.insert("vertices".into(), serde_json::json!(mesh.n));
    let manifest = Manifest {
        run_id: exchange::run_id(&sc.name, model.name(), sc.seed, &commit),
        model: model.name().into(),
        branch,
        commit,
        scenario: sc.clone(),
        seed: sc.seed,
        ingredients: model.ingredients(),
        seconds: secs,
        frames: 1,
        info,
    };
    let frames = vec![Frame { t: 1.0, pos: x, tris: Some(mesh.tris.clone()), fields: Some(model.to_fields(&state)) }];
    let dir = exchange::write_run(Path::new(ledger), &manifest, &frames, &measures).expect("write run");
    eprintln!(
        "{}: {} vertices, {used} iterations, {secs:.1} s; waves {:.1}, margin rms {:.4}, total K {:.3}, away |H| {:.3} -> {}",
        sc.name,
        mesh.n,
        measures.margin_waves,
        measures.margin_rms,
        measures.total_gaussian,
        measures.away.as_ref().map_or(0.0, |r| r.mean_curvature_abs),
        dir.display()
    );
}
