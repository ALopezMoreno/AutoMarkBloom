//! Relaxation for colony meshes: L-BFGS on any energy.
//!
//! On a colony's irregular mesh, `shell::fire_until` needs hundreds of
//! thousands of steps for a thin sheet to bend (bending is a far softer
//! mode than stretching); on the cylinder check it got a quarter of the
//! way in 200,000 steps (20 s) where this reaches the exact rest state in
//! 3.5 s. Deterministic: plain loops in vertex order.

use crate::math;

/// L-BFGS (memory `m`) with a backtracking line search, `pinned` vertices
/// held fixed. Bending a thin sheet is a very soft mode next to its
/// stretching, which first-order dynamics like FIRE resolve only after
/// hundreds of thousands of steps; a quasi-Newton step sees both scales.
/// Stops once the largest force on a free vertex is below `ftol`. No
/// trial step moves any vertex further than `max_move` (keeps contact
/// search local). Returns the final energy and iterations used.
pub fn lbfgs<F: FnMut(&[[f64; 3]], &mut [[f64; 3]]) -> f64>(x: &mut [[f64; 3]], pinned: &[bool], iterations: usize, ftol: f64, m: usize, max_move: f64, mut f: F) -> (f64, usize) {
    let n = x.len();
    let free: Vec<usize> = (0..n).filter(|&i| !pinned.get(i).copied().unwrap_or(false)).collect();
    let pack = |v: &[[f64; 3]]| -> Vec<f64> { free.iter().flat_map(|&i| v[i]).collect() };
    let mut grad = vec![[0.0; 3]; n];
    let mut eval = |x: &[[f64; 3]], grad: &mut Vec<[f64; 3]>| -> f64 {
        grad.iter_mut().for_each(|g| *g = [0.0; 3]);
        f(x, grad)
    };
    let mut e = eval(x, &mut grad);
    let mut g = pack(&grad);
    let mut s_hist: Vec<Vec<f64>> = Vec::new();
    let mut y_hist: Vec<Vec<f64>> = Vec::new();
    let mut failures = 0usize;
    let vdot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(p, q)| p * q).sum::<f64>();
    let gmax = |g: &[f64]| g.chunks(3).map(|c| math::sqrt(c[0] * c[0] + c[1] * c[1] + c[2] * c[2])).fold(0.0, f64::max);
    for it in 0..iterations {
        if gmax(&g) < ftol {
            return (e, it);
        }
        // Two-loop recursion: d = -H g.
        let mut q = g.clone();
        let k = s_hist.len();
        let mut alpha = vec![0.0; k];
        for j in (0..k).rev() {
            let rho = 1.0 / vdot(&y_hist[j], &s_hist[j]);
            alpha[j] = rho * vdot(&s_hist[j], &q);
            for (qi, yi) in q.iter_mut().zip(&y_hist[j]) {
                *qi -= alpha[j] * yi;
            }
        }
        let gamma = if k > 0 { vdot(&s_hist[k - 1], &y_hist[k - 1]) / vdot(&y_hist[k - 1], &y_hist[k - 1]) } else { 1e-3 / gmax(&g).max(1e-300) };
        q.iter_mut().for_each(|v| *v *= gamma);
        for j in 0..k {
            let rho = 1.0 / vdot(&y_hist[j], &s_hist[j]);
            let b = rho * vdot(&y_hist[j], &q);
            for (qi, si) in q.iter_mut().zip(&s_hist[j]) {
                *qi += (alpha[j] - b) * si;
            }
        }
        let mut d: Vec<f64> = q.iter().map(|v| -v).collect();
        let mut slope = vdot(&g, &d);
        if slope >= 0.0 {
            // Not a descent direction: restart from steepest descent.
            s_hist.clear();
            y_hist.clear();
            let sc = 1e-3 / gmax(&g).max(1e-300) * 0.1f64.powi(failures as i32);
            d = g.iter().map(|v| -sc * v).collect();
            slope = vdot(&g, &d);
        }
        // Backtracking (Armijo) from the full step, capped at max_move.
        let x0: Vec<[f64; 3]> = x.to_vec();
        let mut step = (max_move / gmax(&d).max(1e-300)).min(1.0);
        let mut accepted = false;
        for _ in 0..30 {
            for (j, &i) in free.iter().enumerate() {
                for c in 0..3 {
                    x[i][c] = x0[i][c] + step * d[3 * j + c];
                }
            }
            let e_new = eval(x, &mut grad);
            if e_new.is_finite() && e_new <= e + 1e-4 * step * slope {
                e = e_new;
                accepted = true;
                break;
            }
            step *= 0.5;
        }
        if !accepted {
            // No decrease along this direction: drop the history and try
            // again from steepest descent; give up only after several
            // failures in a row (the caller sees the force left over).
            x.copy_from_slice(&x0);
            e = eval(x, &mut grad);
            failures += 1;
            if failures >= 8 {
                return (e, it);
            }
            s_hist.clear();
            y_hist.clear();
            g = pack(&grad);
            continue;
        }
        failures = 0;
        let g_new = pack(&grad);
        let s: Vec<f64> = d.iter().map(|v| step * v).collect();
        let y: Vec<f64> = g_new.iter().zip(&g).map(|(a, b)| a - b).collect();
        if vdot(&s, &y) > 1e-12 * vdot(&y, &y).max(1e-300) {
            s_hist.push(s);
            y_hist.push(y);
            if s_hist.len() > m {
                s_hist.remove(0);
                y_hist.remove(0);
            }
        }
        g = g_new;
    }
    (e, iterations)
}
