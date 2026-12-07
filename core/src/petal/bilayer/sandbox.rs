//! A4: one bilayer petal through development, in the single-petal sandbox.
//!
//! The petal's chain is stepped from t = 0 to 1; at each of `frames` evenly
//! spaced times its rest state is rebuilt and relaxed with the shared shell
//! energy and self-contact, starting from the previous frame's shape (the
//! first starts from the flat primordium with a tiny random lift so it can
//! leave the plane). The claw is pinned. The run is returned in the
//! exchange format, so it can go straight into the ledger.

use super::Bilayer;
use crate::petal::exchange::{self, Frame, Manifest, Scenario};
use crate::petal::measure::{self, Measures};
use crate::petal::{PetalModel, Signals};
use crate::rng::Pcg32;
use crate::shell::{self, Mesh, Rest, SelfContact};
use std::collections::BTreeMap;
use std::time::Instant;

/// Overrides for resolution checks and batch runs.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub rings: Option<usize>,
    pub complexity: Option<usize>,
    pub seed: Option<u64>,
    /// Most FIRE iterations per frame.
    pub iterations: Option<usize>,
}

pub struct Run {
    pub manifest: Manifest,
    pub frames: Vec<Frame>,
    pub measures: Measures,
    /// The model as run (after overrides).
    pub model: Bilayer,
}

/// Run `sc` with the bilayer model. `branch` and `commit` go into the
/// manifest (the caller knows them; the library doesn't call git).
pub fn run(sc: &Scenario, opts: &Options, branch: &str, commit: &str) -> Result<Run, String> {
    let mut model = Bilayer::from_scenario(sc)?;
    if let Some(r) = opts.rings {
        model.rings = r;
    }
    if let Some(k) = opts.complexity {
        model.inputs.complexity = k;
    }
    let seed = opts.seed.unwrap_or(sc.seed);
    let iterations = opts.iterations.unwrap_or(200_000);
    let t0 = Instant::now();
    let mut state = model.init(seed);
    let steps = model.inputs.steps.max(1);
    let nframes = model.inputs.frames.clamp(1, steps);
    let mut rng = Pcg32::new(seed, 7);
    let mut x: Option<Vec<[f64; 3]>> = None;
    let mut frames = Vec::with_capacity(nframes);
    let mut iters = Vec::new();
    let mut rebuilds = 0;
    let mut energy = 0.0;
    let mut last_mesh = None;
    let mut prev: Option<shell::Rest> = None;
    for f in 1..=nframes {
        let until = (f * steps + nframes - 1) / nframes;
        while (state.step as usize) < until {
            let sig = Signals { t: state.t, pressure: None };
            model.step(&mut state, &sig, &mut rng);
        }
        let body = model.body(&state);
        let (mesh, rest) = (&body.mesh, &body.rest);
        let h = model.thickness * crate::math::exp(model.inputs.thick_growth * state.t);
        let kmax = rest.k_stretch.iter().cloned().fold(0.0, f64::max);
        let mut contact = SelfContact::new(mesh, h, 5.0 * kmax, 2);
        let ftol = 1e-5 * kmax * h;
        let (pos, e, used) = match (x.take(), prev.take()) {
            (Some(mut pos), Some(from)) => {
                let (e, used) = grow_into(mesh, &from, rest, &mut pos, &body.pinned, &mut contact, iterations, ftol);
                (pos, e, used)
            }
            _ => {
                let mut pos = body.start.clone();
                let mut used = expand_in_plane(mesh, rest, &mut pos, &body.pinned, iterations, ftol);
                for q in pos.iter_mut() {
                    q[2] += 0.1 * h * (rng.f64() - 0.5);
                }
                let (e, u) = minimise(mesh, rest, &mut pos, &body.pinned, &mut contact, iterations, ftol);
                used += u;
                (pos, e, used)
            }
        };
        iters.push(used);
        rebuilds += contact.rebuilds;
        energy = e;
        frames.push(Frame {
            t: state.t,
            pos: pos.clone(),
            tris: if f == 1 { Some(mesh.tris.clone()) } else { None },
            fields: Some(model.to_fields(&state)),
        });
        x = Some(pos);
        prev = Some(body.rest.clone());
        last_mesh = Some(body);
    }
    let secs = t0.elapsed().as_secs_f64();
    let body = last_mesh.expect("at least one frame");
    let pos = x.expect("at least one frame");
    let hd = crate::primordium::half_disc(model.rings);
    let margin: Vec<bool> = (0..body.mesh.n).map(|v| !hd.base[v]).collect();
    let measures = measure::measure(&body.mesh, &pos, &margin, 0);

    let mut info = BTreeMap::new();
    info.insert("iterations".into(), serde_json::json!(iters));
    info.insert("energy".into(), serde_json::json!(energy));
    info.insert("contact_rebuilds".into(), serde_json::json!(rebuilds));
    info.insert("vertices".into(), serde_json::json!(body.mesh.n));
    info.insert("rings".into(), serde_json::json!(model.rings));
    info.insert("complexity".into(), serde_json::json!(model.inputs.complexity));
    info.insert("steps".into(), serde_json::json!(steps));
    info.insert("cone_lift".into(), serde_json::json!(state.cone_lift));
    let tag = format!("{}__r{}k{}", model.name(), model.rings, model.inputs.complexity);
    let manifest = Manifest {
        run_id: exchange::run_id(&sc.name, &tag, seed, commit),
        model: model.name().into(),
        branch: branch.into(),
        commit: commit.into(),
        scenario: sc.clone(),
        seed,
        ingredients: model.ingredients(),
        seconds: secs,
        frames: frames.len(),
        info,
    };
    Ok(Run { manifest, frames, measures, model })
}

/// Shell energy plus self-contact, minimised by L-BFGS (`BILAYER_FIRE=1`
/// switches to FIRE for comparison). Steps are capped at half the contact
/// gap so the sheet can't step through itself.
fn minimise(mesh: &Mesh, rest: &Rest, x: &mut [[f64; 3]], pinned: &[bool], contact: &mut SelfContact, iterations: usize, ftol: f64) -> (f64, usize) {
    if std::env::var("BILAYER_FIRE").is_ok() {
        let dt = shell::stable_dt(mesh, rest) / 3.0;
        return shell::fire_until(x, pinned, iterations, dt, ftol, |p, g| shell::energy(mesh, rest, p, g) + contact.energy(mesh, p, g));
    }
    let step = 0.5 * contact.gap;
    lbfgs_until(x, pinned, iterations, ftol, step, |p, g| shell::energy(mesh, rest, p, g) + contact.energy(mesh, p, g))
}

/// Grow a relaxed sheet from rest state `from` to `to` quasi-statically:
/// rest lengths are ramped geometrically and rest angles linearly in stages
/// of at most 2% strain, each relaxed loosely, the last to `ftol`. Returns
/// the final energy and the iterations used.
#[allow(clippy::too_many_arguments)]
pub fn grow_into(mesh: &Mesh, from: &Rest, to: &Rest, x: &mut [[f64; 3]], pinned: &[bool], contact: &mut SelfContact, iterations: usize, ftol: f64) -> (f64, usize) {
    let strain = to.length.iter().zip(&from.length).map(|(l, f)| (l / f.max(1e-300)).ln().abs()).fold(0.0, f64::max);
    let stages = ((strain / 0.02).ceil() as usize).clamp(1, 64);
    let mut used = 0;
    let mut e = 0.0;
    for s in 1..=stages {
        let w = s as f64 / stages as f64;
        let stage = Rest {
            length: to.length.iter().zip(&from.length).map(|(l, f)| f.max(1e-300).powf(1.0 - w) * l.powf(w)).collect(),
            k_stretch: to.k_stretch.clone(),
            angle: to.angle.iter().zip(&from.angle).map(|(a, f)| f + w * (a - f)).collect(),
            k_bend: to.k_bend.clone(),
        };
        let tol = if s == stages { ftol } else { 30.0 * ftol };
        let (en, u) = minimise(mesh, &stage, x, pinned, contact, iterations, tol);
        e = en;
        used += u;
    }
    (e, used)
}

/// Relax a flat sheet within its own plane (z held): the in-plane growth
/// is taken up without buckling. Starting 3D relaxation from here, instead
/// of from the primordium, keeps a sheet that is only asked to expand from
/// crumpling: a thin sheet compressed by even a little growth buckles, and
/// the wrinkles can trap it. Out-of-plane shape then comes only from what
/// the plane can't hold: rest curvature and incompatible growth.
pub fn expand_in_plane(mesh: &Mesh, rest: &Rest, x: &mut [[f64; 3]], pinned: &[bool], iterations: usize, ftol: f64) -> usize {
    let z: Vec<f64> = x.iter().map(|p| p[2]).collect();
    x.iter_mut().for_each(|p| p[2] = 0.0);
    // Ramp rest lengths from the sheet's current ones in small geometric
    // stages: a large step compresses the mesh enough to fold triangles
    // over, even in the plane.
    let from = mesh.edge_lengths(x);
    let ratio = rest.length.iter().zip(&from).map(|(l, f)| (l / f.max(1e-300)).ln().abs()).fold(0.0, f64::max);
    let stages = ((ratio / 0.02).ceil() as usize).clamp(1, 64);
    let mut used = 0;
    for s in 1..=stages {
        let w = s as f64 / stages as f64;
        let length: Vec<f64> = rest.length.iter().zip(&from).map(|(l, f)| f.max(1e-300).powf(1.0 - w) * l.powf(w)).collect();
        let stage = Rest {
            length,
            k_stretch: rest.k_stretch.clone(),
            angle: vec![0.0; rest.angle.len()],
            k_bend: vec![0.0; rest.k_bend.len()],
        };
        let dt = shell::stable_dt(mesh, &stage);
        let tol = if s == stages { ftol } else { 1e3 * ftol };
        let (_, u) = shell::fire_until(x, pinned, iterations, dt, tol, |p, g| {
            let e = shell::energy(mesh, &stage, p, g);
            g.iter_mut().for_each(|v| v[2] = 0.0);
            e
        });
        used += u;
    }
    x.iter_mut().zip(z).for_each(|(p, z)| p[2] = z);
    used
}

/// L-BFGS minimisation of any energy `f(x, grad) -> E` (grad arrives
/// cleared), with `pinned` vertices held fixed, until the largest force on a
/// free vertex is below `ftol` or `max_evals` energy evaluations are used.
/// Steps are capped so no vertex moves more than `max_step` at once (so a
/// step can't jump a sheet through itself past the contact), and each is
/// accepted by backtracking on the Armijo condition. Returns the final
/// energy and the evaluations used. Same interface as `shell::fire_until`;
/// deterministic (fixed-order sums only).
pub fn lbfgs_until<F: FnMut(&[[f64; 3]], &mut [[f64; 3]]) -> f64>(x: &mut [[f64; 3]], pinned: &[bool], max_evals: usize, ftol: f64, max_step: f64, mut f: F) -> (f64, usize) {
    const M: usize = 10;
    let n = x.len();
    let free = |i: usize| !pinned.get(i).copied().unwrap_or(false);
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
    let mut grad = vec![[0.0; 3]; n];
    let mut eval = |x: &[[f64; 3]], grad: &mut Vec<[f64; 3]>| -> (f64, Vec<f64>) {
        grad.iter_mut().for_each(|g| *g = [0.0; 3]);
        let e = f(x, grad);
        let mut g = Vec::with_capacity(3 * n);
        for (i, gi) in grad.iter().enumerate() {
            if free(i) {
                g.extend_from_slice(gi);
            } else {
                g.extend_from_slice(&[0.0; 3]);
            }
        }
        (e, g)
    };
    let fmax = |g: &[f64]| g.chunks(3).map(|c| (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt()).fold(0.0, f64::max);
    let (mut e, mut g) = eval(x, &mut grad);
    let mut used = 1;
    let mut hist: std::collections::VecDeque<(Vec<f64>, Vec<f64>, f64)> = std::collections::VecDeque::new();
    while used < max_evals {
        if fmax(&g) < ftol {
            break;
        }
        // Two-loop recursion.
        let mut q = g.clone();
        let mut alphas = Vec::with_capacity(hist.len());
        for (s, y, rho) in hist.iter().rev() {
            let a = rho * dot(s, &q);
            q.iter_mut().zip(y).for_each(|(qi, yi)| *qi -= a * yi);
            alphas.push(a);
        }
        let gamma = hist.back().map(|(s, y, _)| dot(s, y) / dot(y, y).max(1e-300)).unwrap_or(1.0);
        q.iter_mut().for_each(|v| *v *= gamma);
        for ((s, y, rho), a) in hist.iter().zip(alphas.iter().rev()) {
            let b = rho * dot(y, &q);
            q.iter_mut().zip(s).for_each(|(qi, si)| *qi += (a - b) * si);
        }
        let mut d: Vec<f64> = q.iter().map(|v| -v).collect();
        let mut gd = dot(&g, &d);
        if gd >= 0.0 || !gd.is_finite() {
            hist.clear();
            d = g.iter().map(|v| -v).collect();
            gd = dot(&g, &d);
        }
        let dmax = fmax(&d);
        let mut t = if dmax > max_step { max_step / dmax } else { 1.0 };
        let x0: Vec<[f64; 3]> = x.to_vec();
        let mut accepted = None;
        for _ in 0..40 {
            for i in 0..n {
                for c in 0..3 {
                    x[i][c] = x0[i][c] + t * d[3 * i + c];
                }
            }
            let (en, gn) = eval(x, &mut grad);
            used += 1;
            if en <= e + 1e-4 * t * gd {
                accepted = Some((en, gn));
                break;
            }
            t *= 0.5;
            if used >= max_evals {
                break;
            }
        }
        match accepted {
            Some((en, gn)) => {
                let s: Vec<f64> = d.iter().map(|v| t * v).collect();
                let y: Vec<f64> = gn.iter().zip(&g).map(|(a, b)| a - b).collect();
                let sy = dot(&s, &y);
                if sy > 1e-12 * dot(&s, &s).sqrt() * dot(&y, &y).sqrt() {
                    hist.push_back((s, y, 1.0 / sy));
                    if hist.len() > M {
                        hist.pop_front();
                    }
                }
                e = en;
                g = gn;
            }
            None => {
                x.copy_from_slice(&x0);
                if hist.is_empty() {
                    break;
                }
                hist.clear();
            }
        }
    }
    (e, used)
}
