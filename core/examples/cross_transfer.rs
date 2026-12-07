//! Cross-study: can the bilayer carry the shared scenarios? The prescribed
//! model's fields for a scenario go through `Bilayer::from_fields` (a fit
//! in its basis at a given complexity), the bilayer builds its rest state
//! on the same mesh, and both are relaxed with the same solver, contact
//! and claw. Reports the field-fit error, the shape difference and the
//! measures side by side.
//!
//! ```text
//! cargo run --release --example cross_transfer -- <scenario.json> <ledger dir> <complexity>...
//! ```

use automark_core::petal::bilayer::Bilayer;
use automark_core::petal::exchange::{self, Frame, Manifest, Scenario};
use automark_core::petal::measure;
use automark_core::petal::{Body, Fields, PetalModel, Prescribed, PrescribedInputs};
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

/// Same relaxation as `petal_sandbox`.
fn settle(body: &Body, sc: &Scenario, iterations: usize) -> (Vec<[f64; 3]>, usize, f64) {
    let (mesh, rest) = (&body.mesh, &body.rest);
    let kmax = rest.k_stretch.iter().cloned().fold(0.0, f64::max);
    let mut contact = SelfContact::new(mesh, sc.thickness, 5.0 * kmax, 2);
    let mut x = body.start.clone();
    let mut rng = Pcg32::new(sc.seed, 7);
    for p in x.iter_mut() {
        p[2] += 1e-2 * (rng.f64() - 0.5);
    }
    let dt = shell::stable_dt(mesh, rest) / 3.0;
    let ftol = 1e-5 * kmax * sc.thickness;
    let t0 = Instant::now();
    let (_, used) = shell::fire_until(&mut x, &body.pinned, iterations, dt, ftol, |x, g| shell::energy(mesh, rest, x, g) + contact.energy(mesh, x, g));
    (x, used, t0.elapsed().as_secs_f64())
}

/// RMS over vertices of a log-growth field difference (both faces, all
/// three components), relative to the RMS of `a`.
fn field_error(a: &Fields, b: &Fields) -> f64 {
    let (mut d, mut s) = (0.0, 0.0);
    for (fa, fb) in [(&a.upper, &b.upper), (&a.lower, &b.lower)] {
        for (p, q) in fa.iter().zip(fb.iter()) {
            for c in 0..3 {
                d += (p[c] - q[c]) * (p[c] - q[c]);
                s += p[c] * p[c];
            }
        }
    }
    (d / s.max(1e-300)).sqrt()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let sc = Scenario::load(Path::new(&args[1])).unwrap_or_else(|e| panic!("{e}"));
    let ledger = Path::new(&args[2]);
    let ks: Vec<usize> = args[3..].iter().map(|s| s.parse().expect("complexity")).collect();
    let iterations = 400_000;
    let commit = git(&["rev-parse", "HEAD"]);
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]);
    let inputs: PrescribedInputs = serde_json::from_value(sc.models["prescribed"].clone()).expect("prescribed inputs");
    let pre = Prescribed { fields: inputs.fields(sc.rings, sc.thickness), claw: sc.claw };
    let pstate = pre.init(sc.seed);
    let pbody = pre.body(&pstate);
    let (px, pused, psecs) = settle(&pbody, &sc, iterations);
    let hd = half_disc(sc.rings);
    let margin: Vec<bool> = (0..hd.mesh.n).map(|v| !hd.base[v]).collect();
    let away = measure::away_from_pins(&pbody.start, &pbody.pinned, sc.claw);
    let mut pm = measure::measure(&pbody.mesh, &px, &margin, 0);
    pm.away = Some(measure::measure_region(&pbody.mesh, &px, &away));
    let size = (pm.area).sqrt();
    println!("{} prescribed: {pused} it, {psecs:.1} s, waves {:.1}, rms {:.4}, K {:.3}, away |H| {:.4}, away K {:.3}", sc.name, pm.margin_waves, pm.margin_rms, pm.total_gaussian, pm.away.as_ref().unwrap().mean_curvature_abs, pm.away.as_ref().unwrap().total_gaussian);
    for k in ks {
        let bl = Bilayer { inputs: serde_json::from_value(serde_json::json!({ "complexity": k })).unwrap(), rings: sc.rings, thickness: sc.thickness, claw: sc.claw, switches: sc.ingredients };
        let t0 = Instant::now();
        let bstate = bl.from_fields(&pstate, sc.seed);
        let fit_secs = t0.elapsed().as_secs_f64();
        let back = bl.to_fields(&bstate);
        let canon = inputs.fields(back.rings, sc.thickness);
        let ferr = field_error(&canon, &back);
        let bbody = bl.body_at(&bstate, sc.rings);
        assert_eq!(bbody.mesh.n, pbody.mesh.n, "same mesh");
        let (bx, bused, bsecs) = settle(&bbody, &sc, iterations);
        let mut bm = measure::measure(&bbody.mesh, &bx, &margin, 0);
        bm.away = Some(measure::measure_region(&bbody.mesh, &bx, &away));
        // Same mesh, same claw: compare vertex by vertex, and as surfaces
        // (a crease shifted along the margin is the same frill).
        let rms = (px.iter().zip(&bx).map(|(a, b)| (0..3).map(|c| (a[c] - b[c]).powi(2)).sum::<f64>()).sum::<f64>() / px.len() as f64).sqrt();
        let sd = measure::surface_distance(&px, &bx);
        println!(
            "{} bilayer k{k}: field err {:.3}, fit {fit_secs:.1} s, {bused} it, {bsecs:.1} s, waves {:.1}, rms {:.4}, K {:.3}, away |H| {:.4}, away K {:.3}; vertex rms {:.4}, surface dist {:.4} (petal size {:.3})",
            sc.name, ferr, bm.margin_waves, bm.margin_rms, bm.total_gaussian, bm.away.as_ref().unwrap().mean_curvature_abs, bm.away.as_ref().unwrap().total_gaussian, rms, sd, size
        );
        let mut info = BTreeMap::new();
        info.insert("study".into(), serde_json::json!("transfer prescribed -> bilayer (from_fields)"));
        info.insert("complexity".into(), serde_json::json!(k));
        info.insert("field_error".into(), serde_json::json!(ferr));
        info.insert("vertex_rms_vs_prescribed".into(), serde_json::json!(rms));
        info.insert("surface_distance_vs_prescribed".into(), serde_json::json!(sd));
        info.insert("iterations".into(), serde_json::json!(bused));
        info.insert("vertices".into(), serde_json::json!(bbody.mesh.n));
        let model = format!("bilayer-from-prescribed-k{k}");
        let manifest = Manifest { run_id: exchange::run_id(&sc.name, &model, sc.seed, &commit), model, branch: branch.clone(), commit: commit.clone(), scenario: sc.clone(), seed: sc.seed, ingredients: bl.ingredients(), seconds: bsecs, frames: 1, info };
        let frames = vec![Frame { t: 1.0, pos: bx, tris: Some(bbody.mesh.tris.clone()), fields: Some(back) }];
        exchange::write_run(ledger, &manifest, &frames, &bm).expect("write run");
    }
}
