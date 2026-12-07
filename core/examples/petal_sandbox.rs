//! Single-petal sandbox (Phase 0.3): one petal on a fixed attachment, no
//! flower, for trying a petal model's rest state in seconds.
//!
//! ```text
//! cargo run --release --example petal_sandbox -- <scenario> <out.json> [rings]
//! ```
//!
//! Scenarios are inputs only (rest state on the reference half-disc), never
//! target shapes for the relaxation to be pulled toward:
//! - `frill`: isotropic growth excess rising toward the margin, no rest curvature
//! - `cup`:   the rest lengths and angles of a spherical cap
//! - `roll`:  the rest lengths and angles of a cylinder rolled across the petal,
//!   1.6 turns, so it only works with self-contact
//!
//! The claw (the base edge within `CLAW` of the centre) is pinned. Output: the relaxed mesh as JSON
//! (`pos`, `tris`, plus run info), rendered by `tools/sandbox/render.py`.

use automark_core::primordium::half_disc;
use automark_core::rng::Pcg32;
use automark_core::shell::{self, Rest, SelfContact};
use std::time::Instant;

/// Radius of the pinned claw, as a fraction of the primordium's radius.
const CLAW: f64 = 0.2;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let scenario = args.get(1).map(String::as_str).unwrap_or("frill");
    let out = args.get(2).cloned().unwrap_or_else(|| format!("{scenario}.json"));
    let rings: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(24);
    let hd = half_disc(rings);
    let mesh = &hd.mesh;
    let h = 0.01;

    // The scenario's rest geometry, as an embedding we only read lengths and
    // angles from (the relaxation never sees it).
    let embed = |f: &dyn Fn([f64; 3]) -> [f64; 3]| -> Vec<[f64; 3]> { hd.pos.iter().map(|&p| f(p)).collect() };
    let (length, angle) = match scenario {
        "frill" => {
            let flat = mesh.edge_lengths(&hd.pos);
            let g = |v: usize| 1.0 + 0.3 * hd.polar[v][0].powi(4);
            let length = mesh.edges.iter().zip(&flat).map(|(e, l)| l * 0.5 * (g(e[0]) + g(e[1]))).collect();
            (length, vec![0.0; mesh.hinges.len()])
        }
        "cup" => {
            let r = 1.2;
            let cap = embed(&|p| {
                let (x, y) = (p[0], p[1]);
                let d = (x * x + y * y).sqrt();
                if d < 1e-12 {
                    return [0.0, 0.0, 0.0];
                }
                let a = d / r;
                [r * a.sin() * x / d, r * a.sin() * y / d, r * (1.0 - a.cos())]
            });
            (mesh.edge_lengths(&cap), mesh.dihedrals(&cap))
        }
        "roll" => {
            let r = 2.0 / (1.6 * 2.0 * std::f64::consts::PI);
            let cyl = embed(&|p| [r * (p[0] / r).sin(), p[1], r * (1.0 - (p[0] / r).cos())]);
            (mesh.edge_lengths(&cyl), mesh.dihedrals(&cyl))
        }
        other => panic!("unknown scenario {other}"),
    };
    let thick = vec![h; mesh.n];
    let (k_stretch, k_bend) = shell::weights(mesh, &length, &thick);
    let kmax = k_stretch.iter().cloned().fold(0.0, f64::max);
    let rest = Rest { length, k_stretch, angle, k_bend };
    let mut contact = SelfContact::new(mesh, h, 5.0 * kmax, 2);

    let mut x = hd.pos.clone();
    let mut rng = Pcg32::new(1, 7);
    for p in x.iter_mut() {
        p[2] += 1e-2 * (rng.f64() - 0.5) * hd.polar[0][0].max(0.0) + 1e-2 * (rng.f64() - 0.5);
    }
    // Attached by a narrow claw at the centre of the base edge, not along
    // the whole edge: a petal's base is far narrower than its blade.
    let pinned: Vec<bool> = (0..mesh.n).map(|v| hd.base[v] && hd.polar[v][0] <= CLAW + 1e-9).collect();
    let dt = shell::stable_dt(mesh, &rest) / 3.0;
    let iterations: usize = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(100_000);
    let t0 = Instant::now();
    // Converged once no vertex feels more than a hundred-thousandth of the force of
    // the stiffest edge stretched by one thickness.
    let ftol = 1e-5 * kmax * h;
    let (e, used) = shell::fire_until(&mut x, &pinned, iterations, dt, ftol, |x, g| shell::energy(mesh, &rest, x, g) + contact.energy(mesh, x, g));
    let secs = t0.elapsed().as_secs_f64();

    let pos: Vec<String> = x.iter().map(|p| format!("[{:.6},{:.6},{:.6}]", p[0], p[1], p[2])).collect();
    let tris: Vec<String> = mesh.tris.iter().map(|t| format!("[{},{},{}]", t[0], t[1], t[2])).collect();
    let json = format!(
        "{{\"scenario\":\"{scenario}\",\"rings\":{rings},\"vertices\":{},\"thickness\":{h},\"iterations\":{used},\"contact_rebuilds\":{},\"energy\":{e:e},\"seconds\":{secs:.2},\"pos\":[{}],\"tris\":[{}]}}\n",
        mesh.n,
        contact.rebuilds,
        pos.join(","),
        tris.join(",")
    );
    std::fs::write(&out, json).expect("write output");
    eprintln!("{scenario}: {} vertices, energy {e:.3e}, {used} iterations, {} contact rebuilds, {secs:.1} s -> {out}", mesh.n, contact.rebuilds);
}
