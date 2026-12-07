//! The reference primordium shared by both petal models (Phase 0.4).
//!
//! Every petal starts as the same half-disc of founder tissue, in its own
//! flat plane: the straight edge (y = 0) is where it attaches to the
//! receptacle and psi = 0 points up the petal, as in `blade`. Coordinates
//! are (r, psi) with r in [0, 1] and psi in [-pi/2, pi/2]; in the plane,
//! x = r sin(psi), y = r cos(psi). Nothing about a petal's eventual shape
//! lives here: the bilayer branch puts growth fields on this domain, the
//! colony branch puts founder cells on it.
//!
//! `half_disc` triangulates it in rings, so triangles are near-equilateral
//! everywhere and there is no grid direction for buckling to follow.

use crate::math;
use crate::shell::Mesh;
use std::f64::consts::FRAC_PI_2;

/// A triangulated half-disc.
pub struct HalfDisc {
    pub mesh: Mesh,
    /// Plane coordinates (x, y, 0) of each vertex.
    pub pos: Vec<[f64; 3]>,
    /// (r, psi) of each vertex.
    pub polar: Vec<[f64; 2]>,
    /// Vertices on the attachment edge (y = 0).
    pub base: Vec<bool>,
}

/// Half-disc of radius 1 with `rings` rings: ring i (r = i / rings) has
/// about pi * i + 1 vertices, evenly spaced from psi = -pi/2 to pi/2.
pub fn half_disc(rings: usize) -> HalfDisc {
    let rings = rings.max(1);
    let mut polar: Vec<[f64; 2]> = vec![[0.0, 0.0]];
    let mut ring_start = vec![0usize];
    let mut ring_len = vec![1usize];
    for i in 1..=rings {
        let r = i as f64 / rings as f64;
        let segs = (math::round(std::f64::consts::PI * i as f64) as usize).max(2);
        ring_start.push(polar.len());
        ring_len.push(segs + 1);
        for k in 0..=segs {
            polar.push([r, -FRAC_PI_2 + std::f64::consts::PI * k as f64 / segs as f64]);
        }
    }
    let pos: Vec<[f64; 3]> = polar.iter().map(|p| [p[0] * math::sin(p[1]), p[0] * math::cos(p[1]), 0.0]).collect();
    let mut tris = Vec::new();
    // Zip neighbouring rings by angle: always advance the ring whose next
    // vertex has the smaller angle.
    for i in 0..rings {
        let (a0, na) = (ring_start[i], ring_len[i]);
        let (b0, nb) = (ring_start[i + 1], ring_len[i + 1]);
        let (mut ia, mut ib) = (0usize, 0usize);
        while ia + 1 < na || ib + 1 < nb {
            let adv_b = if ia + 1 >= na {
                true
            } else if ib + 1 >= nb {
                false
            } else {
                polar[b0 + ib + 1][1] <= polar[a0 + ia + 1][1]
            };
            if adv_b {
                tris.push([a0 + ia, b0 + ib, b0 + ib + 1]);
                ib += 1;
            } else {
                tris.push([a0 + ia, b0 + ib, a0 + ia + 1]);
                ia += 1;
            }
        }
    }
    // Orient every triangle counter-clockwise in the plane (normal +z).
    for t in tris.iter_mut() {
        let (p, q, s) = (pos[t[0]], pos[t[1]], pos[t[2]]);
        let area = (q[0] - p[0]) * (s[1] - p[1]) - (q[1] - p[1]) * (s[0] - p[0]);
        if area < 0.0 {
            t.swap(1, 2);
        }
    }
    let base = polar.iter().map(|p| p[0] == 0.0 || (p[1].abs() - FRAC_PI_2).abs() < 1e-12).collect();
    let mesh = Mesh::new(pos.len(), tris).expect("half-disc mesh is valid");
    HalfDisc { mesh, pos, polar, base }
}
