//! Branch B of the petal plan: a petal as a colony of simplified cells.
//!
//! **Cells are material points of the reference half-disc** (the shared
//! primordium, `crate::primordium`), joined by their Delaunay triangulation:
//! a cell-centre model, so the triangulation is directly a shell mesh. A
//! cell never moves in the reference; what it carries is its tissue's
//! accumulated log-growth, one symmetric tensor per face (`upper`, `lower`),
//! in the same convention as the common currency (`petal::Fields`). A cell
//! divides when its grown area passes a threshold: a daughter is inserted
//! next to it along its long axis, so cells get denser in the reference
//! wherever tissue grew, and the triangulation changes only locally.
//!
//! **The three ingredients**, each switchable (`Ingredients`):
//! - *Cellular automaton*: on the cell graph, a signal from the base, one
//!   from the margin and an inhibitor from lobe cells relax by local rules
//!   each step; polarity aligns with neighbours and the base gradient.
//! - *Markov chains*: each cell's growth rate is a mean-reverting random
//!   walk toward a target set by its fate and signals, and its fate
//!   changes by a hazard conditioned on the signals (proliferative to
//!   expanding as the arrest front passes; margin to lobe unless a nearby
//!   lobe inhibits it). Daughters inherit state with small mutations.
//! - *Logistic map*: each cell's cycle variable is iterated by a logistic
//!   map with an inherited parameter, and modulates its division size.
//!
//! Shape is never given: the scenario sets only these rules, and the
//! outline, frills and rolls come out of growth through the shared shell
//! energy (`body` gives the rest state via `petal::rest_from_fields`).

pub mod delaunay;
pub mod relax;

use super::{rest_from_fields, Body, Fields, Ingredients, PetalModel, Signals, Sym2, CANONICAL_RINGS};
use crate::math;
use crate::primordium::{half_disc, HalfDisc};
use crate::rng::Pcg32;
use crate::shell::Mesh;
use delaunay::Delaunay;
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    /// Dividing tissue.
    Proliferative,
    /// Past the arrest front: grows mostly along its polarity, divides rarely.
    Expanding,
    /// On the margin.
    Margin,
    /// A margin cell that won the lateral inhibition: grows faster.
    Lobe,
}

/// One cell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    /// Position in the reference half-disc (fixed for life).
    pub pos: [f64; 2],
    /// Accumulated log-growth of each face.
    pub upper: Sym2,
    pub lower: Sym2,
    pub thick: f64,
    /// Isotropic log-growth rate per face, per unit time (a Markov state).
    pub rate: f64,
    /// Unit polarity in the reference plane (an axis: p and -p are the same).
    pub polarity: [f64; 2],
    pub fate: Fate,
    /// Logistic-map cycle variable in (0, 1) and its parameter.
    pub phase: f64,
    pub mu: f64,
    /// Integrated fate-switch hazard and the level at which it fires.
    pub hazard: f64,
    pub threshold: f64,
    /// Founder this cell descends from, and divisions since it.
    pub clone: u32,
    pub generation: u32,
    pub base_signal: f64,
    pub margin_signal: f64,
    pub inhibitor: f64,
    pub on_base: bool,
    pub on_arc: bool,
}

/// The rules: every input of the model. Read from a scenario's
/// `models.colony` section; anything left out takes its default.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rules {
    /// Development steps from t = 0 to 1.
    pub steps: usize,
    /// Jitter of the interior founders, in primordium radii.
    pub founder_jitter: f64,
    /// Grown area at which a cell divides (boundary cells count double:
    /// half of them lies beyond the edge).
    pub div_area: f64,
    /// Division size factor for expanding cells.
    pub expanding_div_factor: f64,
    /// Division size factor at the margin (scaled by the margin signal).
    pub margin_div_factor: f64,
    /// Target growth rates by fate (log-growth per face per unit time).
    pub rate_proliferative: f64,
    pub rate_expanding: f64,
    pub rate_margin: f64,
    pub rate_lobe: f64,
    /// Extra rate per unit of margin signal, for any cell.
    pub margin_boost: f64,
    /// Growth anisotropy along the polarity by fate (-1 to 1; negative
    /// grows across it).
    pub aniso_proliferative: f64,
    pub aniso_expanding: f64,
    pub aniso_margin: f64,
    /// Markov rate: mean reversion per unit time and noise.
    pub rate_reversion: f64,
    pub rate_noise: f64,
    /// Arrest front: proliferative cells switch to expanding with hazard
    /// `arrest_rate` once t passes `arrest_t0 + arrest_tb * base signal`.
    pub arrest_rate: f64,
    pub arrest_t0: f64,
    pub arrest_tb: f64,
    /// Signal decay per graph step (base, margin, inhibitor) and the
    /// relaxation sweeps per development step.
    pub base_decay: f64,
    pub margin_decay: f64,
    pub inhibitor_decay: f64,
    pub signal_sweeps: usize,
    /// Margin to lobe: hazard per unit time, suppressed linearly by the
    /// inhibitor up to `inhibition_threshold`.
    pub lobe_rate: f64,
    pub inhibition_threshold: f64,
    /// Interior to lobe: the same inhibited hazard for expanding cells
    /// away from the margin. Patches of fast growth then form across the
    /// whole blade, spaced by the inhibitor's range.
    pub interior_lobe_rate: f64,
    /// Polarity: weight of neighbours' polarity and of the base gradient.
    pub polarity_align: f64,
    pub polarity_gradient: f64,
    pub polarity_noise: f64,
    /// Face difference: fraction of a cell's growth added to the upper face
    /// and taken from the lower, uniform plus per unit margin signal, and
    /// how much of it runs across the polarity (0 isotropic, 1 across only).
    pub face_diff: f64,
    pub face_diff_margin: f64,
    pub face_across: f64,
    /// Logistic-map parameter of the founders and how much the cycle
    /// variable scales the division size (1 +- spread).
    pub logistic_mu: f64,
    pub logistic_spread: f64,
    /// Inheritance noise on division.
    pub mutation_rate: f64,
    pub mutation_angle: f64,
    pub mutation_mu: f64,
    /// Symplastic coupling: sweeps of neighbour averaging applied to each
    /// step's growth increments, and the weight of the neighbours.
    pub symplastic_sweeps: usize,
    pub symplastic_weight: f64,
    /// Rings of the reference grid that `from_fields` places cells on.
    pub lift_rings: usize,
    /// How the sheet thickens as the petal grows: every cell's thickness is
    /// multiplied by the tissue's mean linear growth to this power each
    /// step. At 1 the scenario's thickness is relative to the grown petal,
    /// as in the prescribed model, whose petal stays near primordium size;
    /// at 0 it is absolute and a much-grown colony is far thinner.
    pub thickness_scaling: f64,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            steps: 60,
            founder_jitter: 0.04,
            div_area: 0.08,
            expanding_div_factor: 3.0,
            margin_div_factor: 1.0,
            rate_proliferative: 1.8,
            rate_expanding: 2.2,
            rate_margin: 1.8,
            rate_lobe: 2.6,
            margin_boost: 0.0,
            aniso_proliferative: 0.0,
            aniso_expanding: 0.15,
            aniso_margin: 0.0,
            rate_reversion: 6.0,
            rate_noise: 0.15,
            arrest_rate: 25.0,
            arrest_t0: 0.45,
            arrest_tb: 0.45,
            base_decay: 0.995,
            margin_decay: 0.9,
            inhibitor_decay: 0.8,
            signal_sweeps: 20,
            lobe_rate: 0.0,
            inhibition_threshold: 0.3,
            interior_lobe_rate: 0.0,
            polarity_align: 0.5,
            polarity_gradient: 1.0,
            polarity_noise: 0.15,
            face_diff: 0.0,
            face_diff_margin: 0.0,
            face_across: 0.0,
            logistic_mu: 3.7,
            logistic_spread: 0.25,
            mutation_rate: 0.04,
            mutation_angle: 0.15,
            mutation_mu: 0.02,
            symplastic_sweeps: 4,
            symplastic_weight: 0.6,
            lift_rings: 25,
            thickness_scaling: 1.0,
        }
    }
}

/// The colony model: rules plus the scenario's shared settings.
#[derive(Clone, Debug)]
pub struct Colony {
    pub rules: Rules,
    pub ingredients: Ingredients,
    /// Petal thickness, in primordium radii.
    pub thickness: f64,
    /// Radius of the pinned claw, in primordium radii.
    pub claw: f64,
}

/// A colony at one moment.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub cells: Vec<Cell>,
    pub tri: Delaunay,
    /// Development time reached, 0 to 1.
    pub t: f64,
    pub divisions: usize,
}

// --- small tensor helpers -------------------------------------------------

fn sadd(a: Sym2, b: Sym2) -> Sym2 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sscale(a: Sym2, s: f64) -> Sym2 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn outer(p: [f64; 2]) -> Sym2 {
    [p[0] * p[0], p[0] * p[1], p[1] * p[1]]
}
fn unit2(v: [f64; 2]) -> Option<[f64; 2]> {
    let l = math::sqrt(v[0] * v[0] + v[1] * v[1]);
    (l > 1e-12).then(|| [v[0] / l, v[1] / l])
}
fn rotate(p: [f64; 2], a: f64) -> [f64; 2] {
    let (c, s) = (math::cos(a), math::sin(a));
    [c * p[0] - s * p[1], s * p[0] + c * p[1]]
}
/// Unit eigenvector of the larger eigenvalue of a symmetric 2x2.
fn major_axis(t: Sym2) -> [f64; 2] {
    let ang = 0.5 * math::atan2(2.0 * t[1], t[0] - t[2]);
    [math::cos(ang), math::sin(ang)]
}
/// exp of a symmetric 2x2 via its eigen-decomposition.
fn exp_sym(l: Sym2) -> Sym2 {
    let (a, b, d) = (l[0], l[1], l[2]);
    let m = 0.5 * (a + d);
    let r = math::sqrt(0.25 * (a - d) * (a - d) + b * b);
    let (e1, e2) = (math::exp(m + r), math::exp(m - r));
    if r < 1e-12 {
        return [e1, 0.0, e1];
    }
    let p1 = [(a - (m - r)) / (2.0 * r), b / (2.0 * r), (d - (m - r)) / (2.0 * r)];
    [e2 + (e1 - e2) * p1[0], (e1 - e2) * p1[1], e2 + (e1 - e2) * p1[2]]
}
/// A B A for symmetric A, B.
fn sym_mul3(a: Sym2, b: Sym2, c: Sym2) -> Sym2 {
    let m = |x: Sym2, y: [[f64; 2]; 2]| -> [[f64; 2]; 2] {
        let xm = [[x[0], x[1]], [x[1], x[2]]];
        let mut o = [[0.0; 2]; 2];
        for i in 0..2 {
            for j in 0..2 {
                o[i][j] = xm[i][0] * y[0][j] + xm[i][1] * y[1][j];
            }
        }
        o
    };
    let o = m(a, m(b, [[c[0], c[1]], [c[1], c[2]]]));
    [o[0][0], 0.5 * (o[0][1] + o[1][0]), o[1][1]]
}
fn tri_area(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    0.5 * ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))
}
fn exp_draw(rng: &mut Pcg32) -> f64 {
    -math::ln(1.0 - rng.f64())
}

/// Barycentric coordinates of q in triangle abc.
fn bary(a: [f64; 2], b: [f64; 2], c: [f64; 2], q: [f64; 2]) -> [f64; 3] {
    let d = tri_area(a, b, c);
    let (wa, wb) = (tri_area(q, b, c) / d, tri_area(a, q, c) / d);
    [wa, wb, 1.0 - wa - wb]
}

/// Interpolation weights of q on a planar triangle mesh: the containing
/// triangle's barycentrics, or for a point outside every triangle those of
/// the nearest one, clamped onto it.
pub fn locate_weights(pos: &[[f64; 2]], tris: &[[usize; 3]], q: [f64; 2]) -> ([usize; 3], [f64; 3]) {
    let mut best = (f64::INFINITY, 0usize, [0.0; 3]);
    for (i, t) in tris.iter().enumerate() {
        let w = bary(pos[t[0]], pos[t[1]], pos[t[2]], q);
        let out = w.iter().map(|x| (-x).max(0.0)).sum::<f64>();
        if out < best.0 {
            best = (out, i, w);
            if out == 0.0 {
                break;
            }
        }
    }
    let mut w = best.2.map(|x| x.max(0.0));
    let s: f64 = w.iter().sum::<f64>().max(1e-300);
    w.iter_mut().for_each(|x| *x /= s);
    (tris[best.1], w)
}

fn polar(p: [f64; 2]) -> [f64; 2] {
    [math::sqrt(p[0] * p[0] + p[1] * p[1]), math::atan2(p[0], p[1])]
}

impl Colony {
    pub fn new(rules: Rules, ingredients: Ingredients, thickness: f64, claw: f64) -> Colony {
        Colony { rules, ingredients, thickness, claw }
    }

    fn cell(&self, pos: [f64; 2], fate: Fate, clone: u32, rng: &mut Pcg32) -> Cell {
        let r = &self.rules;
        let on_base = pos[1].abs() < 1e-12;
        let on_arc = (pos[0] * pos[0] + pos[1] * pos[1] - 1.0).abs() < 1e-9;
        // Founder polarity points away from the base point.
        let polarity = unit2(pos).unwrap_or([0.0, 1.0]);
        let markov = self.ingredients.markov;
        Cell {
            pos,
            upper: [0.0; 3],
            lower: [0.0; 3],
            thick: self.thickness,
            rate: self.target_rate(fate, 0.0),
            polarity,
            fate,
            phase: if self.ingredients.logistic_map { 0.2 + 0.6 * rng.f64() } else { 0.5 },
            mu: r.logistic_mu,
            hazard: 0.0,
            threshold: if markov { exp_draw(rng) } else { 1.0 },
            clone,
            generation: 0,
            base_signal: if on_base { 1.0 } else { 0.0 },
            margin_signal: if on_arc { 1.0 } else { 0.0 },
            inhibitor: 0.0,
            on_base,
            on_arc,
        }
    }

    fn target_rate(&self, fate: Fate, margin_signal: f64) -> f64 {
        let r = &self.rules;
        let base = match fate {
            Fate::Proliferative => r.rate_proliferative,
            Fate::Expanding => r.rate_expanding,
            Fate::Margin => r.rate_margin,
            Fate::Lobe => r.rate_lobe,
        };
        base + r.margin_boost * margin_signal
    }

    fn aniso(&self, fate: Fate) -> f64 {
        let r = &self.rules;
        match fate {
            Fate::Proliferative => r.aniso_proliferative,
            Fate::Expanding => r.aniso_expanding,
            Fate::Margin | Fate::Lobe => r.aniso_margin,
        }
    }

    /// The 20 founders: 5 on the attachment edge (both corners, the centre
    /// and halfway), 6 more on the arc, 9 inside on two rings.
    pub fn founders(&self, seed: u64) -> State {
        let mut rng = Pcg32::new(seed, 0xC0_10_4E);
        let mut pts: Vec<([f64; 2], Fate)> = Vec::new();
        for x in [0.0, -0.5, 0.5, -1.0, 1.0] {
            pts.push(([x, 0.0], Fate::Proliferative));
        }
        for k in 1..7 {
            let psi = -FRAC_PI_2 + PI * k as f64 / 7.0;
            pts.push(([math::sin(psi), math::cos(psi)], Fate::Margin));
        }
        for (r, n) in [(0.36, 3), (0.7, 6)] {
            for k in 0..n {
                let psi = -FRAC_PI_2 + PI * (k as f64 + 0.5) / n as f64;
                let j = self.rules.founder_jitter;
                let p = [r * math::sin(psi) + j * (rng.f64() - 0.5), r * math::cos(psi) + j * (rng.f64() - 0.5)];
                pts.push((p, Fate::Proliferative));
            }
        }
        let mut st = State { cells: Vec::new(), tri: Delaunay::new(), t: 0.0, divisions: 0 };
        for (i, (p, fate)) in pts.into_iter().enumerate() {
            let c = self.cell(p, fate, i as u32, &mut rng);
            st.tri.insert(p, None);
            st.cells.push(c);
        }
        st
    }

    /// Cell neighbours from the triangulation, each list sorted.
    pub fn neighbours(st: &State) -> Vec<Vec<usize>> {
        let mut nb = vec![Vec::new(); st.cells.len()];
        for t in st.tri.triangles() {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                nb[a].push(b);
                nb[b].push(a);
            }
        }
        for l in nb.iter_mut() {
            l.sort_unstable();
            l.dedup();
        }
        nb
    }

    /// Reference area each cell stands for (a third of each triangle it
    /// is in; doubled on the boundary, where half the cell is beyond it).
    pub fn ref_areas(st: &State) -> Vec<f64> {
        let mut a = vec![0.0; st.cells.len()];
        for t in st.tri.triangles() {
            let ar = tri_area(st.cells[t[0]].pos, st.cells[t[1]].pos, st.cells[t[2]].pos);
            for &v in &t {
                a[v] += ar / 3.0;
            }
        }
        for (ai, c) in a.iter_mut().zip(&st.cells) {
            if c.on_base || c.on_arc {
                *ai *= 2.0;
            }
        }
        a
    }

    /// Grown area: reference area times the mid-surface's area stretch.
    pub fn grown_area(c: &Cell, ref_area: f64) -> f64 {
        ref_area * math::exp(0.5 * (c.upper[0] + c.upper[2] + c.lower[0] + c.lower[2]))
    }

    /// Cellular automaton: relax the three signals and the polarities.
    fn signal(&self, st: &mut State, nb: &[Vec<usize>], rng: &mut Pcg32) {
        let r = &self.rules;
        let n = st.cells.len();
        if !self.ingredients.cellular_automaton {
            // No signalling: every cell sees the same mid-level base signal
            // and only margin cells see the margin; nothing inhibits.
            for c in st.cells.iter_mut() {
                c.base_signal = 0.5;
                c.margin_signal = if c.on_arc { 1.0 } else { 0.0 };
                c.inhibitor = 0.0;
            }
            return;
        }
        for _ in 0..r.signal_sweeps {
            let prev: Vec<(f64, f64, f64)> = st.cells.iter().map(|c| (c.base_signal, c.margin_signal, c.inhibitor)).collect();
            for i in 0..n {
                let m = nb[i].len().max(1) as f64;
                let (sb, sm, si) = nb[i].iter().fold((0.0, 0.0, 0.0), |s, &j| (s.0 + prev[j].0, s.1 + prev[j].1, s.2 + prev[j].2));
                let c = &mut st.cells[i];
                c.base_signal = if c.on_base { 1.0 } else { r.base_decay * sb / m };
                c.margin_signal = if c.on_arc { 1.0 } else { r.margin_decay * sm / m };
                c.inhibitor = if c.fate == Fate::Lobe { 1.0 } else { r.inhibitor_decay * si / m };
            }
        }
        // Polarity: neighbours' axes (sign-matched) and away from the base.
        let prev: Vec<[f64; 2]> = st.cells.iter().map(|c| c.polarity).collect();
        for i in 0..n {
            let (pi, xi, bi) = (prev[i], st.cells[i].pos, st.cells[i].base_signal);
            let (mut avg, mut grad) = ([0.0; 2], [0.0; 2]);
            for &j in &nb[i] {
                let pj = prev[j];
                let s = if pj[0] * pi[0] + pj[1] * pi[1] < 0.0 { -1.0 } else { 1.0 };
                avg = [avg[0] + s * pj[0], avg[1] + s * pj[1]];
                let d = [st.cells[j].pos[0] - xi[0], st.cells[j].pos[1] - xi[1]];
                let l2 = (d[0] * d[0] + d[1] * d[1]).max(1e-300);
                let db = st.cells[j].base_signal - bi;
                grad = [grad[0] + db * d[0] / l2, grad[1] + db * d[1] / l2];
            }
            let mut want = [(1.0 - r.polarity_align) * pi[0], (1.0 - r.polarity_align) * pi[1]];
            if let Some(a) = unit2(avg) {
                want = [want[0] + r.polarity_align * a[0], want[1] + r.polarity_align * a[1]];
            }
            if let Some(g) = unit2([-grad[0], -grad[1]]) {
                let s = if g[0] * want[0] + g[1] * want[1] < 0.0 { -1.0 } else { 1.0 };
                want = [want[0] + r.polarity_gradient * s * g[0], want[1] + r.polarity_gradient * s * g[1]];
            }
            let mut p = unit2(want).unwrap_or(pi);
            if self.ingredients.markov && r.polarity_noise > 0.0 {
                p = rotate(p, r.polarity_noise * rng.normal() * math::sqrt(1.0 / r.steps as f64));
            }
            st.cells[i].polarity = p;
        }
    }

    /// Markov chains: fate switches by hazard, rates by mean reversion.
    fn markov(&self, st: &mut State, t: f64, dt: f64, rng: &mut Pcg32) {
        let r = &self.rules;
        let markov = self.ingredients.markov;
        for c in st.cells.iter_mut() {
            let free = (1.0 - c.inhibitor / r.inhibition_threshold.max(1e-9)).max(0.0);
            let inhibited = move |rate: f64| rate * free;
            let ca = self.ingredients.cellular_automaton;
            // Interior lateral inhibition competes with the arrest front.
            let interior = if ca && !c.on_base && !c.on_arc { inhibited(r.interior_lobe_rate) } else { 0.0 };
            let mut to_lobe = false;
            let h = match c.fate {
                Fate::Proliferative if !c.on_base => {
                    let front = r.arrest_t0 + r.arrest_tb * c.base_signal;
                    let arrest = r.arrest_rate / (1.0 + math::exp(-(t - front) / 0.04));
                    to_lobe = interior > 0.0 && rng.f64() * (arrest + interior) < interior;
                    arrest + interior
                }
                Fate::Margin if ca => inhibited(r.lobe_rate),
                Fate::Expanding => interior,
                _ => 0.0,
            };
            c.hazard += h * dt;
            if h > 0.0 && c.hazard >= c.threshold {
                c.fate = match c.fate {
                    Fate::Proliferative if to_lobe => Fate::Lobe,
                    Fate::Proliferative => Fate::Expanding,
                    Fate::Margin | Fate::Expanding => Fate::Lobe,
                    f => f,
                };
                c.hazard = 0.0;
                c.threshold = if markov { exp_draw(rng) } else { 1.0 };
            }
            let target = self.target_rate(c.fate, c.margin_signal);
            if markov {
                let k = (r.rate_reversion * dt).min(1.0);
                c.rate += k * (target - c.rate) + r.rate_noise * math::sqrt(dt) * rng.normal();
            } else {
                c.rate = target;
            }
            if self.ingredients.logistic_map {
                c.phase = (c.mu * c.phase * (1.0 - c.phase)).clamp(1e-6, 1.0 - 1e-6);
            }
        }
    }

    /// Each cell's growth increment for this step, then symplastic
    /// coupling: cells are glued to their neighbours, so tissue can't
    /// grow differently from one cell to the next; the increments are
    /// averaged with neighbours over `symplastic_sweeps` sweeps. Gradients
    /// over many cells survive; cell-to-cell scatter (which would crumple
    /// a thin sheet at the cell scale) does not.
    fn grow(&self, st: &mut State, nb: &[Vec<usize>], dt: f64) {
        let r = &self.rules;
        let n = st.cells.len();
        let mut inc: Vec<(Sym2, Sym2)> = Vec::with_capacity(n);
        for c in &st.cells {
            let a = self.aniso(c.fate);
            let g = c.rate.max(0.0) * dt;
            let pp = outer(c.polarity);
            let iso = [1.0, 0.0, 1.0];
            // Along p: g (1 + a); across: g (1 - a).
            let dl = sscale(sadd(iso, sscale(sadd(sscale(pp, 2.0), [-1.0, 0.0, -1.0]), a)), g);
            let across = outer([-c.polarity[1], c.polarity[0]]);
            let shape = sadd(sscale(iso, 1.0 - r.face_across), sscale(across, 2.0 * r.face_across));
            let dd = sscale(shape, g * (r.face_diff + r.face_diff_margin * c.margin_signal));
            inc.push((sadd(dl, dd), sadd(dl, sscale(dd, -1.0))));
        }
        for _ in 0..r.symplastic_sweeps {
            let prev = inc.clone();
            for i in 0..n {
                if nb[i].is_empty() {
                    continue;
                }
                let m = 1.0 / nb[i].len() as f64;
                let (su, sl) = nb[i].iter().fold(([0.0; 3], [0.0; 3]), |s, &j| (sadd(s.0, prev[j].0), sadd(s.1, prev[j].1)));
                let w = r.symplastic_weight;
                inc[i] = (sadd(sscale(prev[i].0, 1.0 - w), sscale(su, w * m)), sadd(sscale(prev[i].1, 1.0 - w), sscale(sl, w * m)));
            }
        }
        let mean_linear = inc.iter().map(|(du, dl)| 0.25 * (du[0] + du[2] + dl[0] + dl[2])).sum::<f64>() / n.max(1) as f64;
        let thicken = math::exp(r.thickness_scaling * mean_linear);
        for (c, (du, dl)) in st.cells.iter_mut().zip(inc) {
            c.upper = sadd(c.upper, du);
            c.lower = sadd(c.lower, dl);
            c.thick *= thicken;
        }
    }

    /// Where a dividing cell's daughter goes, or None if there is no room.
    fn daughter_pos(&self, st: &State, nb: &[Vec<usize>], i: usize, ref_area: f64) -> Option<[f64; 2]> {
        let c = &st.cells[i];
        if c.on_arc || c.on_base {
            // Along the boundary, halfway into the wider neighbouring gap.
            let mut best: Option<(f64, [f64; 2])> = None;
            if c.on_arc {
                let psi = polar(c.pos)[1];
                let (mut lo, mut hi) = (-FRAC_PI_2 - 1.0, FRAC_PI_2 + 1.0);
                for o in st.cells.iter().filter(|o| o.on_arc) {
                    let q = polar(o.pos)[1];
                    if q < psi && q > lo {
                        lo = q;
                    }
                    if q > psi && q < hi {
                        hi = q;
                    }
                }
                for nbq in [lo, hi] {
                    if nbq.abs() <= FRAC_PI_2 + 1e-9 {
                        let gap = (nbq - psi).abs();
                        let m = 0.5 * (psi + nbq);
                        if best.map(|b| gap > b.0).unwrap_or(true) {
                            best = Some((gap, [math::sin(m), math::cos(m)]));
                        }
                    }
                }
            }
            if c.on_base {
                let x = c.pos[0];
                let (mut lo, mut hi) = (-2.0, 2.0);
                for o in st.cells.iter().filter(|o| o.on_base) {
                    let q = o.pos[0];
                    if q < x && q > lo {
                        lo = q;
                    }
                    if q > x && q < hi {
                        hi = q;
                    }
                }
                for nbq in [lo, hi] {
                    if nbq.abs() <= 1.0 + 1e-9 {
                        let gap = (nbq - x).abs();
                        if best.map(|b| gap > b.0).unwrap_or(true) {
                            best = Some((gap, [0.5 * (x + nbq), 0.0]));
                        }
                    }
                }
            }
            // Or inward, if the cell reaches deeper into the tissue than
            // along the edge: halfway to the nearest interior cell.
            let inward = if c.on_arc && c.on_base {
                unit2([-c.pos[0], 1.0]).unwrap()
            } else if c.on_arc {
                [-c.pos[0], -c.pos[1]]
            } else {
                [0.0, 1.0]
            };
            let depth = st
                .cells
                .iter()
                .filter(|o| !o.on_arc && !o.on_base)
                .map(|o| {
                    let d = [o.pos[0] - c.pos[0], o.pos[1] - c.pos[1]];
                    math::sqrt(d[0] * d[0] + d[1] * d[1])
                })
                .fold(f64::INFINITY, f64::min);
            let gap = best.map(|b| b.0).unwrap_or(0.0);
            if depth.is_finite() && depth > 2.0 * gap.max(1e-4) {
                let p = [c.pos[0] + 0.5 * depth * inward[0], c.pos[1] + 0.5 * depth * inward[1]];
                let rr = math::sqrt(p[0] * p[0] + p[1] * p[1]);
                if p[1] > 1e-6 && rr < 1.0 - 1e-6 {
                    return Some(p);
                }
            }
            return best.filter(|b| b.0 > 1e-4).map(|b| b.1);
        }
        // Long axis of the grown cell: its neighbourhood's second moment S
        // in the reference, seen through the rest metric M = exp(L+ + L-):
        // the major axis e of M^1/2 S M^1/2, taken back as M^-1/2 e.
        let mut sm = [0.0; 3];
        for &j in &nb[i] {
            let d = [st.cells[j].pos[0] - c.pos[0], st.cells[j].pos[1] - c.pos[1]];
            sm = sadd(sm, outer(d));
        }
        let lsum = sadd(c.upper, c.lower);
        let (mh, mih) = (exp_sym(sscale(lsum, 0.5)), exp_sym(sscale(lsum, -0.5)));
        let e = major_axis(sym_mul3(mh, sm, mh));
        let axis = unit2([mih[0] * e[0] + mih[1] * e[1], mih[1] * e[0] + mih[2] * e[1]])?;
        // Daughter half a cell spacing away (a hexagonal cell of area A
        // has spacing 1.07 sqrt(A)); boundary cells' areas count double.
        let d = 0.54 * math::sqrt(ref_area);
        let clear = |p: [f64; 2]| {
            nb[i].iter().chain(std::iter::once(&i)).all(|&j| {
                let q = st.cells[j].pos;
                (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]) > 0.16 * d * d
            })
        };
        for s in [0.5, -0.5, 0.35, -0.35] {
            let p = [c.pos[0] + s * d * axis[0], c.pos[1] + s * d * axis[1]];
            let rr = math::sqrt(p[0] * p[0] + p[1] * p[1]);
            if p[1] > 0.15 * d && rr < 1.0 - 0.15 * d && clear(p) {
                return Some(p);
            }
        }
        None
    }

    fn divide(&self, st: &mut State, rng: &mut Pcg32) {
        let r = &self.rules;
        let areas = Self::ref_areas(st);
        let n = st.cells.len();
        let mut due = Vec::new();
        for i in 0..n {
            let c = &st.cells[i];
            let mut thr = r.div_area * (1.0 + r.logistic_spread * (2.0 * c.phase - 1.0));
            if c.fate == Fate::Expanding {
                thr *= r.expanding_div_factor;
            }
            // Marginal meristem: cells near the margin divide smaller.
            thr *= 1.0 - (1.0 - r.margin_div_factor) * c.margin_signal;
            if Self::grown_area(c, areas[i]) > thr {
                due.push(i);
            }
        }
        for i in due {
            let nb = Self::neighbours(st);
            let Some(p) = self.daughter_pos(st, &nb, i, areas[i]) else {
                continue;
            };
            let mut d = st.cells[i].clone();
            d.pos = p;
            d.on_base = p[1].abs() < 1e-12;
            d.on_arc = (p[0] * p[0] + p[1] * p[1] - 1.0).abs() < 1e-9;
            if d.on_arc && !st.cells[i].on_arc {
                d.fate = Fate::Margin;
            }
            // A margin cell's inward daughter rejoins the tissue; an
            // interior lobe cell's daughter stays in its patch.
            if !d.on_arc && (d.fate == Fate::Margin || (d.fate == Fate::Lobe && st.cells[i].on_arc)) {
                d.fate = Fate::Proliferative;
            }
            d.generation += 1;
            st.cells[i].generation += 1;
            if self.ingredients.markov {
                d.rate += r.mutation_rate * rng.normal();
                d.polarity = rotate(d.polarity, r.mutation_angle * rng.normal());
                d.mu = (d.mu + r.mutation_mu * rng.normal()).clamp(2.5, 3.99);
                d.threshold = exp_draw(rng);
                d.hazard = 0.0;
            }
            st.tri.insert(p, Some(i));
            st.cells.push(d);
            st.divisions += 1;
        }
    }

    /// The colony as a planar half-disc mesh, and its cells as fields on it.
    pub fn as_fields(st: &State) -> (HalfDisc, Fields) {
        let tris = st.tri.triangles();
        let n = st.cells.len();
        let mesh = Mesh::new(n, tris).expect("colony triangulation is a valid mesh");
        let pos = st.cells.iter().map(|c| [c.pos[0], c.pos[1], 0.0]).collect();
        let polar_c = st.cells.iter().map(|c| polar(c.pos)).collect();
        let base = st.cells.iter().map(|c| c.on_base).collect();
        let fields = Fields { rings: 0, upper: st.cells.iter().map(|c| c.upper).collect(), lower: st.cells.iter().map(|c| c.lower).collect(), thick: st.cells.iter().map(|c| c.thick).collect() };
        (HalfDisc { mesh, pos, polar: polar_c, base }, fields)
    }

    /// Run every development step from the current time to t = 1.
    pub fn develop(&self, st: &mut State, rng: &mut Pcg32) {
        let steps = self.rules.steps.max(1);
        let done = math::round(st.t * steps as f64) as usize;
        for k in done..steps {
            let s = Signals { t: (k as f64 + 0.5) / steps as f64, pressure: None };
            self.step(st, &s, rng);
        }
    }
}

impl PetalModel for Colony {
    type State = State;

    fn name(&self) -> &'static str {
        "colony"
    }

    fn init(&self, seed: u64) -> State {
        self.founders(seed)
    }

    /// One development step of length 1 / steps, at time `signals.t`.
    fn step(&self, st: &mut State, signals: &Signals, rng: &mut Pcg32) {
        let dt = 1.0 / self.rules.steps.max(1) as f64;
        let nb = Self::neighbours(st);
        self.signal(st, &nb, rng);
        self.markov(st, signals.t, dt, rng);
        self.grow(st, &nb, dt);
        self.divide(st, rng);
        st.t = (st.t + dt).min(1.0);
    }

    fn body(&self, st: &State) -> Body {
        let (hd, fields) = Self::as_fields(st);
        let mut rest = rest_from_fields(&hd, &fields);
        // Stiffness from each triangle's area in its mean rest metric
        // rather than from Heron on its rest lengths: where neighbouring
        // cells grew very differently the three lengths need not close a
        // triangle, and a zero area would make a hinge infinitely stiff.
        let area: Vec<f64> = hd
            .mesh
            .tris
            .iter()
            .map(|t| {
                let (a, b, c) = (st.cells[t[0]].pos, st.cells[t[1]].pos, st.cells[t[2]].pos);
                let l = (0..3).fold([0.0; 3], |s, k| sadd(s, sscale(sadd(st.cells[t[k]].upper, st.cells[t[k]].lower), 1.0 / 3.0)));
                tri_area(a, b, c) * math::exp(0.5 * (l[0] + l[2]))
            })
            .collect();
        let mut share = vec![0.0; hd.mesh.edges.len()];
        let index: std::collections::BTreeMap<(usize, usize), usize> = hd.mesh.edges.iter().enumerate().map(|(i, e)| ((e[0], e[1]), i)).collect();
        for (t, tri) in hd.mesh.tris.iter().enumerate() {
            for k in 0..3 {
                let (p, q) = (tri[k], tri[(k + 1) % 3]);
                share[index[&(p.min(q), p.max(q))]] += area[t] / 3.0;
            }
        }
        for (i, e) in hd.mesh.edges.iter().enumerate() {
            let h = 0.5 * (fields.thick[e[0]] + fields.thick[e[1]]);
            rest.k_stretch[i] = h * share[i] / (rest.length[i] * rest.length[i]).max(1e-300);
        }
        for (i, hg) in hd.mesh.hinges.iter().enumerate() {
            let h = 0.5 * (fields.thick[hg.v[0]] + fields.thick[hg.v[1]]);
            let l = rest.length[index[&(hg.v[0], hg.v[1])]];
            rest.k_bend[i] = h * h * h / 12.0 * 3.0 * l * l / (area[hg.tris[0]] + area[hg.tris[1]]).max(1e-300);
        }
        // Start from the reference plane scaled by the mean linear growth,
        // so relaxation needn't inflate the sheet from primordium size.
        let n = st.cells.len().max(1) as f64;
        let s = math::exp(st.cells.iter().map(|c| 0.25 * (c.upper[0] + c.upper[2] + c.lower[0] + c.lower[2])).sum::<f64>() / n);
        let start = hd.pos.iter().map(|p| [s * p[0], s * p[1], 0.0]).collect();
        let pinned = st.cells.iter().map(|c| c.on_base && c.pos[0].abs() <= self.claw + 1e-9).collect();
        Body { mesh: hd.mesh, rest, start, pinned }
    }

    /// Coarse-grain: interpolate the cells' log-growth tensors and
    /// thickness at every vertex of the canonical half-disc.
    fn to_fields(&self, st: &State) -> Fields {
        let hd = half_disc(CANONICAL_RINGS);
        let tris = st.tri.triangles();
        let pos: Vec<[f64; 2]> = st.cells.iter().map(|c| c.pos).collect();
        let mut f = Fields::flat(CANONICAL_RINGS, self.thickness);
        for v in 0..hd.mesh.n {
            let (t, w) = locate_weights(&pos, &tris, [hd.pos[v][0], hd.pos[v][1]]);
            let mix = |g: &dyn Fn(&Cell) -> Sym2| (0..3).fold([0.0; 3], |s, k| sadd(s, sscale(g(&st.cells[t[k]]), w[k])));
            f.upper[v] = mix(&|c| c.upper);
            f.lower[v] = mix(&|c| c.lower);
            f.thick[v] = (0..3).map(|k| w[k] * st.cells[t[k]].thick).sum();
        }
        f
    }

    /// Lift: cells on a jittered ring grid of the half-disc, each taking
    /// the fields' tensors where it sits. Margin cells on the arc, the
    /// rest expanding (fields describe grown tissue), development time 1.
    fn from_fields(&self, fields: &Fields, seed: u64) -> State {
        let mut rng = Pcg32::new(seed, 0x11F7);
        let src = half_disc(fields.rings);
        let spos: Vec<[f64; 2]> = src.pos.iter().map(|p| [p[0], p[1]]).collect();
        let grid = half_disc(self.rules.lift_rings);
        let h = 0.25 / self.rules.lift_rings as f64;
        let mut st = State { cells: Vec::new(), tri: Delaunay::new(), t: 1.0, divisions: 0 };
        for v in 0..grid.mesh.n {
            let mut p = [grid.pos[v][0], grid.pos[v][1]];
            let boundary = grid.base[v] || (grid.polar[v][0] - 1.0).abs() < 1e-12;
            if !boundary {
                p = [p[0] + h * (rng.f64() - 0.5), p[1] + h * (rng.f64() - 0.5)];
            }
            let on_arc = (grid.polar[v][0] - 1.0).abs() < 1e-12;
            let fate = if on_arc { Fate::Margin } else { Fate::Expanding };
            let mut c = self.cell(p, fate, v as u32, &mut rng);
            c.on_arc = on_arc;
            if on_arc {
                c.pos = [math::sin(grid.polar[v][1]), math::cos(grid.polar[v][1])];
            }
            let (t, w) = locate_weights(&spos, &src.mesh.tris, c.pos);
            c.upper = (0..3).fold([0.0; 3], |s, k| sadd(s, sscale(fields.upper[t[k]], w[k])));
            c.lower = (0..3).fold([0.0; 3], |s, k| sadd(s, sscale(fields.lower[t[k]], w[k])));
            c.thick = (0..3).map(|k| w[k] * fields.thick[t[k]]).sum();
            st.tri.insert(c.pos, None);
            st.cells.push(c);
        }
        st
    }

    fn ingredients(&self) -> Ingredients {
        self.ingredients
    }
}

/// Per-cell export (B1): everything a renderer or study needs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Export {
    pub t: f64,
    pub divisions: usize,
    pub cells: Vec<Cell>,
    pub tris: Vec<[usize; 3]>,
}

pub fn export(st: &State) -> Export {
    Export { t: st.t, divisions: st.divisions, cells: st.cells.clone(), tris: st.tri.triangles() }
}
