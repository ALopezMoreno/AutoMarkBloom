//! Incremental Delaunay triangulation of the cell centres (Bowyer-Watson
//! with triangle adjacency), so a division only touches the triangles
//! around the new cell.
//!
//! Points live in the reference half-disc. Three far "super" vertices
//! (internal indices 0, 1, 2) enclose everything; `triangles` returns only
//! triangles between real points, counter-clockwise, indexed from 0 by
//! insertion order. Every step runs in a fixed order, so the same inserts
//! give the same triangulation, bit for bit.

use serde::{Deserialize, Serialize};

/// Half-size of the super triangle, in primordium radii. Large enough
/// that hull edges between nearly collinear points survive, small enough
/// that the in-circle test keeps its precision.
const SUPER: f64 = 50.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Tri {
    v: [usize; 3],
    /// Neighbour across the edge opposite v[k].
    nb: [Option<usize>; 3],
    alive: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Delaunay {
    pts: Vec<[f64; 2]>,
    tris: Vec<Tri>,
    free: Vec<usize>,
    /// A live triangle touching each point (internal index), for walks.
    touch: Vec<usize>,
}

fn orient(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// > 0 when d is strictly inside the circumcircle of the CCW triangle abc.
fn in_circle(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    let (ax, ay) = (a[0] - d[0], a[1] - d[1]);
    let (bx, by) = (b[0] - d[0], b[1] - d[1]);
    let (cx, cy) = (c[0] - d[0], c[1] - d[1]);
    let (a2, b2, c2) = (ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy);
    ax * (by * c2 - b2 * cy) - ay * (bx * c2 - b2 * cx) + a2 * (bx * cy - by * cx)
}

impl Delaunay {
    pub fn new() -> Delaunay {
        let s = SUPER;
        let pts = vec![[-3.0 * s, -s], [3.0 * s, -s], [0.0, 3.0 * s]];
        let tris = vec![Tri { v: [0, 1, 2], nb: [None; 3], alive: true }];
        Delaunay { pts, tris, free: Vec::new(), touch: vec![0, 0, 0] }
    }

    /// Number of real points.
    pub fn len(&self) -> usize {
        self.pts.len() - 3
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn point(&self, i: usize) -> [f64; 2] {
        self.pts[i + 3]
    }

    fn contains(&self, t: usize, p: [f64; 2]) -> bool {
        let v = self.tris[t].v;
        (0..3).all(|k| orient(self.pts[v[(k + 1) % 3]], self.pts[v[(k + 2) % 3]], p) >= 0.0)
    }

    /// A live triangle containing p: a visibility walk from `start`, with
    /// a full scan as the fallback if the walk ever cycles.
    fn locate(&self, start: usize, p: [f64; 2]) -> usize {
        let mut t = if self.tris[start].alive { start } else { self.tris.iter().position(|t| t.alive).expect("a live triangle") };
        for _ in 0..4 * self.tris.len() + 16 {
            let v = self.tris[t].v;
            let mut moved = false;
            for k in 0..3 {
                if orient(self.pts[v[(k + 1) % 3]], self.pts[v[(k + 2) % 3]], p) < 0.0 {
                    if let Some(n) = self.tris[t].nb[k] {
                        t = n;
                        moved = true;
                        break;
                    }
                }
            }
            if !moved {
                return t;
            }
        }
        (0..self.tris.len()).find(|&t| self.tris[t].alive && self.contains(t, p)).expect("point inside the super triangle")
    }

    fn alloc(&mut self, tri: Tri) -> usize {
        if let Some(i) = self.free.pop() {
            self.tris[i] = tri;
            i
        } else {
            self.tris.push(tri);
            self.tris.len() - 1
        }
    }

    /// Insert a point; `near` is a real point index to start the walk
    /// from (the dividing cell). Returns the new point's index.
    pub fn insert(&mut self, p: [f64; 2], near: Option<usize>) -> usize {
        let start = near.map(|i| self.touch[i + 3]).unwrap_or(0);
        let t0 = self.locate(start, p);
        // Cavity: every triangle whose circumcircle holds p, grown from t0
        // through neighbours (connected and star-shaped from p).
        let mut cavity = vec![t0];
        let mut in_cav = std::collections::BTreeSet::from([t0]);
        let mut i = 0;
        while i < cavity.len() {
            let t = cavity[i];
            i += 1;
            for k in 0..3 {
                if let Some(n) = self.tris[t].nb[k] {
                    if in_cav.contains(&n) {
                        continue;
                    }
                    let v = self.tris[n].v;
                    if in_circle(self.pts[v[0]], self.pts[v[1]], self.pts[v[2]], p) > 0.0 {
                        in_cav.insert(n);
                        cavity.push(n);
                    }
                }
            }
        }
        let pi = self.pts.len();
        self.pts.push(p);
        self.touch.push(t0);
        // Boundary edges of the cavity, each with the triangle outside it.
        let mut border: Vec<(usize, usize, Option<usize>)> = Vec::new();
        for &t in &cavity {
            let tri = self.tris[t].clone();
            for k in 0..3 {
                let n = tri.nb[k];
                if n.map(|n| !in_cav.contains(&n)).unwrap_or(true) {
                    border.push((tri.v[(k + 1) % 3], tri.v[(k + 2) % 3], n));
                }
            }
        }
        for &t in &cavity {
            self.tris[t].alive = false;
        }
        // Free in reverse so reuse order is fixed.
        let mut freed: Vec<usize> = cavity.clone();
        freed.sort_unstable_by(|a, b| b.cmp(a));
        self.free.extend(freed);
        // New fan (a, b, p) per border edge; link to outside and to each other.
        let mut by_start: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
        let mut made = Vec::with_capacity(border.len());
        for &(a, b, out) in &border {
            let nt = self.alloc(Tri { v: [a, b, pi], nb: [None, None, out], alive: true });
            if let Some(o) = out {
                for k in 0..3 {
                    let ov = self.tris[o].v;
                    if (ov[(k + 1) % 3] == b && ov[(k + 2) % 3] == a) || (ov[(k + 1) % 3] == a && ov[(k + 2) % 3] == b) {
                        self.tris[o].nb[k] = Some(nt);
                    }
                }
            }
            by_start.insert(a, nt);
            made.push(nt);
        }
        for &nt in &made {
            let [a, b, _] = self.tris[nt].v;
            // Edge (b, p) is opposite a: shared with the fan triangle starting at b.
            self.tris[nt].nb[0] = by_start.get(&b).copied();
            // Edge (p, a) is opposite b: shared with the fan triangle ending at a.
            let prev = made.iter().copied().find(|&m| self.tris[m].v[1] == a);
            self.tris[nt].nb[1] = prev;
            for &v in &[a, b, pi] {
                self.touch[v] = nt;
            }
        }
        pi - 3
    }

    /// Triangles between real points, counter-clockwise, in a fixed order.
    pub fn triangles(&self) -> Vec<[usize; 3]> {
        let mut out: Vec<[usize; 3]> = self
            .tris
            .iter()
            .filter(|t| t.alive && t.v.iter().all(|&v| v >= 3))
            .map(|t| {
                let v = [t.v[0] - 3, t.v[1] - 3, t.v[2] - 3];
                // Rotate so the smallest index comes first (orientation kept).
                let k = (0..3).min_by_key(|&k| v[k]).unwrap();
                [v[k], v[(k + 1) % 3], v[(k + 2) % 3]]
            })
            .collect();
        out.sort_unstable();
        out
    }
}

impl Default for Delaunay {
    fn default() -> Self {
        Delaunay::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Pcg32;

    #[test]
    fn random_points_give_a_delaunay_triangulation() {
        let mut d = Delaunay::new();
        let mut rng = Pcg32::new(3, 1);
        let mut pts = Vec::new();
        for _ in 0..400 {
            let p = [rng.range(-1.0, 1.0), rng.range(0.0, 1.0)];
            pts.push(p);
            d.insert(p, None);
        }
        let tris = d.triangles();
        let mut area = 0.0;
        for t in &tris {
            let a = orient(pts[t[0]], pts[t[1]], pts[t[2]]);
            assert!(a > 0.0, "triangle {t:?} not counter-clockwise");
            area += 0.5 * a;
            for (i, p) in pts.iter().enumerate() {
                if !t.contains(&i) {
                    assert!(in_circle(pts[t[0]], pts[t[1]], pts[t[2]], *p) <= 1e-12, "point {i} inside circumcircle of {t:?}");
                }
            }
        }
        // Euler: a triangulated point set has 2n - 2 - h triangles.
        assert!(tris.len() > 2 * pts.len() - 40, "{} triangles", tris.len());
        assert!(area > 1.8 && area <= 2.0 + 1e-9, "area {area}");
    }
}
