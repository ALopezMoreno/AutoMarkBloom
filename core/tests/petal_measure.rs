//! Measurement kit sanity: a flat half-disc has no curvature and no waves;
//! a half-disc wrapped onto a cylinder has no Gaussian curvature and rolls
//! by the expected number of turns.

use automark_core::petal::measure::{boundary_loop, measure, roll_turns};
use automark_core::primordium::half_disc;

#[test]
fn flat_and_cylinder() {
    let hd = half_disc(16);
    let margin: Vec<bool> = hd.base.iter().map(|b| !b).collect();
    let flat = measure(&hd.mesh, &hd.pos, &margin, 0);
    assert!(flat.total_gaussian.abs() < 1e-9, "flat total K {}", flat.total_gaussian);
    assert!(flat.margin_rms < 1e-9 && flat.margin_waves == 0.0);
    assert!((flat.area - std::f64::consts::PI / 2.0).abs() < 0.02, "area {}", flat.area);
    let on_boundary = (0..hd.mesh.n).filter(|&v| hd.base[v] || (hd.polar[v][0] - 1.0).abs() < 1e-12).count();
    assert_eq!(boundary_loop(&hd.mesh).len(), on_boundary);

    // Wrap 0.75 turns across x.
    let r = 2.0 / (0.75 * std::f64::consts::TAU);
    let cyl: Vec<[f64; 3]> = hd.pos.iter().map(|p| [r * (p[0] / r).sin(), p[1], r * (1.0 - (p[0] / r).cos())]).collect();
    let m = measure(&hd.mesh, &cyl, &margin, 0);
    // Chords of a cylinder carry a little discretisation error.
    assert!(m.total_gaussian.abs() < 5e-3, "cylinder total K {}", m.total_gaussian);
    let rim: Vec<usize> = (0..hd.mesh.n).filter(|&v| (hd.polar[v][0] - 1.0).abs() < 1e-12).collect();
    // Along the rim, the part near psi = 0 runs straight across x at y = 1:
    // take the rim vertices with y > 0.9 (a short arc near the top).
    let top: Vec<usize> = rim.into_iter().filter(|&v| hd.pos[v][1] > 0.95).collect();
    let turns = roll_turns(&cyl, &top, [0.0, 1.0, 0.0]);
    // Turning runs from the first segment's direction to the last one's,
    // so it spans from the first segment's midpoint to the last one's.
    let n = top.len();
    let span = 0.5 * (hd.pos[top[n - 1]][0] + hd.pos[top[n - 2]][0]) - 0.5 * (hd.pos[top[0]][0] + hd.pos[top[1]][0]);
    let want = span.abs() / (std::f64::consts::TAU * r);
    assert!((turns - want).abs() < 0.02, "turns {turns}, want {want}");
}
