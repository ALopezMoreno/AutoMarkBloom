//! A2: compatible face fields grow the surface they encode. For a target
//! surface X(x, y) over the half-disc, each face's growth is set from the
//! surface's first and second fundamental forms (`faces_for`), the shell is
//! expanded in its own plane first, then relaxed in 3D with nothing pinned, and the result is
//! compared with X after the best rigid alignment. The error must be small
//! and fall as the mesh is refined.

use automark_core::petal::bilayer::mechanics::{faces_for, rest_from_fn};
use automark_core::petal::bilayer::sandbox::expand_in_plane;
use automark_core::petal::Sym2;
use automark_core::primordium::half_disc;
use automark_core::rng::Pcg32;
use automark_core::shell;

type Surf = fn([f64; 2]) -> [f64; 3];

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Fundamental forms of X at p by central differences.
fn forms(x: Surf, p: [f64; 2]) -> (Sym2, Sym2) {
    let e = 1e-4;
    let at = |dx: f64, dy: f64| x([p[0] + dx, p[1] + dy]);
    let xu = sub(at(e, 0.0), at(-e, 0.0)).map(|v| v / (2.0 * e));
    let xv = sub(at(0.0, e), at(0.0, -e)).map(|v| v / (2.0 * e));
    let c = at(0.0, 0.0);
    let xuu = [0, 1, 2].map(|i| (at(e, 0.0)[i] - 2.0 * c[i] + at(-e, 0.0)[i]) / (e * e));
    let xvv = [0, 1, 2].map(|i| (at(0.0, e)[i] - 2.0 * c[i] + at(0.0, -e)[i]) / (e * e));
    let xuv = [0, 1, 2].map(|i| (at(e, e)[i] - at(e, -e)[i] - at(-e, e)[i] + at(-e, -e)[i]) / (4.0 * e * e));
    let n = cross(xu, xv);
    let l = dot(n, n).sqrt();
    let n = n.map(|v| v / l);
    ([dot(xu, xu), dot(xu, xv), dot(xv, xv)], [dot(xuu, n), dot(xuv, n), dot(xvv, n)])
}

/// Rotation (as a 3x3 matrix) minimising |R a_i - b_i| for centred point
/// sets (Horn's quaternion method, Jacobi on the 4x4 matrix).
fn best_rotation(a: &[[f64; 3]], b: &[[f64; 3]]) -> [[f64; 3]; 3] {
    let mut s = [[0.0; 3]; 3];
    for (p, q) in a.iter().zip(b) {
        for i in 0..3 {
            for j in 0..3 {
                s[i][j] += p[i] * q[j];
            }
        }
    }
    let (sxx, sxy, sxz, syx, syy, syz, szx, szy, szz) = (s[0][0], s[0][1], s[0][2], s[1][0], s[1][1], s[1][2], s[2][0], s[2][1], s[2][2]);
    let mut n = [
        [sxx + syy + szz, syz - szy, szx - sxz, sxy - syx],
        [syz - szy, sxx - syy - szz, sxy + syx, szx + sxz],
        [szx - sxz, sxy + syx, -sxx + syy - szz, syz + szy],
        [sxy - syx, szx + sxz, syz + szy, -sxx - syy + szz],
    ];
    let mut v = [[0.0; 4]; 4];
    for i in 0..4 {
        v[i][i] = 1.0;
    }
    for _ in 0..100 {
        for p in 0..4 {
            for q in p + 1..4 {
                if n[p][q].abs() < 1e-300 {
                    continue;
                }
                let th = 0.5 * (n[q][q] - n[p][p]) / n[p][q];
                let t = th.signum() / (th.abs() + (th * th + 1.0).sqrt());
                let t = if th == 0.0 { 1.0 } else { t };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let sn = t * c;
                for k in 0..4 {
                    let (a, b) = (n[k][p], n[k][q]);
                    n[k][p] = c * a - sn * b;
                    n[k][q] = sn * a + c * b;
                }
                for k in 0..4 {
                    let (a, b) = (n[p][k], n[q][k]);
                    n[p][k] = c * a - sn * b;
                    n[q][k] = sn * a + c * b;
                }
                for k in 0..4 {
                    let (a, b) = (v[k][p], v[k][q]);
                    v[k][p] = c * a - sn * b;
                    v[k][q] = sn * a + c * b;
                }
            }
        }
    }
    let best = (0..4).max_by(|&i, &j| n[i][i].partial_cmp(&n[j][j]).unwrap()).unwrap();
    let (w, x, y, z) = (v[0][best], v[1][best], v[2][best], v[3][best]);
    [
        [w * w + x * x - y * y - z * z, 2.0 * (x * y - w * z), 2.0 * (x * z + w * y)],
        [2.0 * (x * y + w * z), w * w - x * x + y * y - z * z, 2.0 * (y * z - w * x)],
        [2.0 * (x * z - w * y), 2.0 * (y * z + w * x), w * w - x * x - y * y + z * z],
    ]
}

/// RMS distance between point sets after the best rigid motion.
fn aligned_rms(a: &[[f64; 3]], b: &[[f64; 3]]) -> f64 {
    let n = a.len() as f64;
    let ca = [0, 1, 2].map(|i| a.iter().map(|p| p[i]).sum::<f64>() / n);
    let cb = [0, 1, 2].map(|i| b.iter().map(|p| p[i]).sum::<f64>() / n);
    let a: Vec<[f64; 3]> = a.iter().map(|p| sub(*p, ca)).collect();
    let b: Vec<[f64; 3]> = b.iter().map(|p| sub(*p, cb)).collect();
    let r = best_rotation(&a, &b);
    let s: f64 = a
        .iter()
        .zip(&b)
        .map(|(p, q)| {
            let rp = [0, 1, 2].map(|i| r[i][0] * p[0] + r[i][1] * p[1] + r[i][2] * p[2]);
            let d = sub(rp, *q);
            dot(d, d)
        })
        .sum();
    (s / n).sqrt()
}

fn grow(x: Surf, rings: usize, h: f64) -> f64 {
    let hd = half_disc(rings);
    let rest = rest_from_fn(&hd, |p| {
        let (a, b) = forms(x, p);
        faces_for(a, b, h)
    });
    let kmax = rest.k_stretch.iter().cloned().fold(0.0, f64::max);
    let free = vec![false; hd.mesh.n];
    let mut pos = hd.pos.clone();
    expand_in_plane(&hd.mesh, &rest, &mut pos, &free, 300_000, 1e-6 * kmax * h);
    let mut rng = Pcg32::new(3, 1);
    for p in pos.iter_mut() {
        p[2] += 1e-3 * (rng.f64() - 0.5);
    }
    shell::fire_until(&mut pos, &free, 300_000, shell::stable_dt(&hd.mesh, &rest), 1e-9 * kmax * h, |p, g| {
        shell::energy(&hd.mesh, &rest, p, g)
    });
    let target: Vec<[f64; 3]> = hd.pos.iter().map(|p| x([p[0], p[1]])).collect();
    aligned_rms(&pos, &target)
}

fn check(name: &str, x: Surf) {
    let h = 0.02;
    let errs: Vec<f64> = [8, 16].iter().map(|&r| grow(x, r, h)).collect();
    eprintln!("{name}: rms error {:.2e} (8 rings), {:.2e} (16 rings)", errs[0], errs[1]);
    assert!(errs[1] < 0.01, "{name}: rms error {:.3e} at 16 rings", errs[1]);
    assert!(errs[1] < errs[0] || errs[1] < 1e-4, "{name}: error does not fall with refinement: {errs:?}");
}

#[test]
fn flat_stretched_sheet() {
    // Anisotropic in-plane growth: 1.4 across, 1.1 along. No face difference.
    check("flat", |p| [1.4 * p[0], 1.1 * p[1], 0.0]);
}

#[test]
fn cylinder() {
    // Rolled across the petal, radius 0.7 (about 0.7 of a turn), toward +z.
    check("cylinder", |p| {
        let r = 0.7;
        [r * (p[0] / r).sin(), p[1], r * (1.0 - (p[0] / r).cos())]
    });
}

#[test]
fn oblique_cylinder() {
    // The same roll about an axis 30 degrees off the petal's axis, bending
    // toward -z: the fields' off-diagonal terms and the other sign.
    check("oblique cylinder", |p| {
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let (u, v) = (c * p[0] - s * p[1], s * p[0] + c * p[1]);
        let r = 0.9;
        let (uu, w) = (r * (u / r).sin(), -r * (1.0 - (u / r).cos()));
        [c * uu + s * v, -s * uu + c * v, w]
    });
}

#[test]
fn sphere_cap() {
    check("sphere cap", |p| {
        let r = 1.5;
        [p[0], p[1], r - (r * r - p[0] * p[0] - p[1] * p[1]).sqrt()]
    });
}

#[test]
fn saddle() {
    check("saddle", |p| [p[0], p[1], (p[0] * p[0] - p[1] * p[1]) / 3.0]);
}
