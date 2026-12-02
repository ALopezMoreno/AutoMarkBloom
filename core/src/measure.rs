//! Statistics that reduce a bud or an opening flower to numbers that can
//! also be measured on a real flower (a dissection, a photo, a time-lapse
//! or a scan), so generated flowers can be compared with references.
//!
//! Everything is a ratio or an angle: generator lengths are in core radii,
//! references in millimetres or pixels. The bud's width is the unit where
//! a length is needed. The flower axis is +z (base at the bottom).
//!
//! Names are stable: references in `refs/` use the same keys. Scalars go in
//! `Stats::scalars`, per-frame curves in `Stats::series` (sampled at
//! `Stats::series["t"]`, 0 = the packed bud).

use crate::bloom::Opening;
use crate::math;
use crate::sheet::{idx, NU, NV};
use crate::Bud;
use serde::Serialize;
use std::collections::BTreeMap;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct Stats {
    pub scalars: BTreeMap<String, f64>,
    pub series: BTreeMap<String, Vec<f64>>,
}

impl Stats {
    fn set(&mut self, k: &str, v: f64) {
        self.scalars.insert(k.to_string(), v);
    }
    /// Scalars and series of `other` added under the same names.
    pub fn merge(&mut self, other: Stats) {
        self.scalars.extend(other.scalars);
        self.series.extend(other.series);
    }
}

type P = [f64; 3];

fn dist(a: P, b: P) -> f64 {
    math::sqrt((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2))
}

fn polyline(pts: impl Iterator<Item = P>) -> f64 {
    let mut len = 0.0;
    let mut last: Option<P> = None;
    for p in pts {
        if let Some(q) = last {
            len += dist(p, q);
        }
        last = Some(p);
    }
    len
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    v.iter().sum::<f64>() / v.len() as f64
}

fn std(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return 0.0;
    }
    let m = mean(v);
    math::sqrt(v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / v.len() as f64)
}

/// Angle of a petal's base-to-tip chord from straight up (+z), radians.
/// 0 = closed upright, pi/2 = horizontal, beyond = reflexed down.
pub fn chord_angle(pos: &[P]) -> f64 {
    let m = NU / 2;
    let (b, t) = (pos[idx(m, 0)], pos[idx(m, NV - 1)]);
    let (dx, dy, dz) = (t[0] - b[0], t[1] - b[1], t[2] - b[2]);
    math::atan2(math::sqrt(dx * dx + dy * dy), dz)
}

/// Shape of one petal's sheet: (midline length, widest row, where the
/// widest row is along the petal 0..1, margin length / midline length).
pub fn petal_shape(pos: &[P]) -> (f64, f64, f64, f64) {
    let m = NU / 2;
    let length = polyline((0..NV).map(|v| pos[idx(m, v)]));
    let (mut width, mut at) = (0.0, 0.0);
    for v in 0..NV {
        let w = polyline((0..NU).map(|u| pos[idx(u, v)]));
        if w > width {
            width = w;
            at = v as f64 / (NV - 1) as f64;
        }
    }
    let margin = 0.5 * (polyline((0..NV).map(|v| pos[idx(0, v)])) + polyline((0..NV).map(|v| pos[idx(NU - 1, v)])));
    (length, width, at, margin / length.max(1e-12))
}

/// Side-view extents with the camera looking along +y (orthographic):
/// (width along x, height along z).
pub fn side_extent<'a>(petals: impl Iterator<Item = &'a Vec<P>>) -> (f64, f64) {
    let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in petals.flatten() {
        x0 = x0.min(p[0]);
        x1 = x1.max(p[0]);
        z0 = z0.min(p[2]);
        z1 = z1.max(p[2]);
    }
    (x1 - x0, z1 - z0)
}

/// What a side-view video sees of the opening: the petals whose tips make
/// the left and right ends of the silhouette, and the angle of their chord
/// in the image plane (x, z) from straight up, averaged over both sides.
pub fn outline_angle(petals: &[Vec<P>]) -> f64 {
    let m = NU / 2;
    let tip = |p: &Vec<P>| p[idx(m, NV - 1)][0];
    let (mut lo, mut hi) = (0, 0);
    for (i, p) in petals.iter().enumerate() {
        if tip(p) < tip(&petals[lo]) {
            lo = i;
        }
        if tip(p) > tip(&petals[hi]) {
            hi = i;
        }
    }
    let ang = |p: &Vec<P>| {
        let (b, t) = (p[idx(m, 0)], p[idx(m, NV - 1)]);
        math::atan2((t[0] - b[0]).abs(), t[2] - b[2])
    };
    0.5 * (ang(&petals[lo]) + ang(&petals[hi]))
}

/// The same as `outline_angle`, but measured on the silhouette alone, so a
/// video mask gives exactly the same number: from the bottom of the flower
/// on its axis to the leftmost and to the rightmost point of the side view
/// (camera along +y), angle from straight up, averaged over both sides.
pub fn silhouette_angle(petals: &[Vec<P>]) -> f64 {
    let pts = petals.iter().flatten();
    let (mut lo, mut hi, mut z0) = ([f64::MAX, 0.0, 0.0], [f64::MIN, 0.0, 0.0], f64::MAX);
    let mut xs = (f64::MAX, f64::MIN);
    for p in pts {
        if p[0] < lo[0] {
            lo = *p;
        }
        if p[0] > hi[0] {
            hi = *p;
        }
        z0 = z0.min(p[2]);
        xs = (xs.0.min(p[0]), xs.1.max(p[0]));
    }
    let xc = 0.5 * (xs.0 + xs.1);
    0.5 * (math::atan2(xc - lo[0], lo[2] - z0) + math::atan2(hi[0] - xc, hi[2] - z0))
}

/// Top-view outline: the farthest point from the axis in each of `bins`
/// azimuth sectors. Returns (mean radius, std / mean). Empty sectors are skipped.
pub fn top_profile<'a>(petals: impl Iterator<Item = &'a Vec<P>>, bins: usize) -> (f64, f64) {
    let mut r = vec![0.0f64; bins];
    for p in petals.flatten() {
        let a = math::atan2(p[1], p[0]).rem_euclid(TAU);
        let b = ((a / TAU * bins as f64) as usize).min(bins - 1);
        r[b] = r[b].max(math::sqrt(p[0] * p[0] + p[1] * p[1]));
    }
    let r: Vec<f64> = r.into_iter().filter(|x| *x > 0.0).collect();
    let m = mean(&r);
    (m, std(&r) / m)
}

fn ang_gap(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

/// Layout and bud statistics.
///
/// Layout: `petal_count`, `layers`, `petals_outer_layer`,
/// `outer_gap_cv` (regularity of spacing around the outer layer),
/// `stagger` (1 = each petal sits midway between two of the layer inside,
/// 0 = right in front of one).
/// Bud: `bud_aspect` (height / width), `bud_width` (core radii, the unit for
/// the opening), petal shape per outer and inner layer: `petal_lw_*`
/// (length / widest width), `petal_widest_at_*`, `petal_margin_*`
/// (margin / midline length, ruffling), `petal_len_rel_*` (length / bud width).
pub fn bud_stats(bud: &Bud) -> Stats {
    let mut s = Stats::default();
    let sheets = &bud.sheets;
    let layers: Vec<usize> = {
        let mut l: Vec<usize> = sheets.iter().map(|x| x.layer).collect();
        l.sort_unstable();
        l.dedup();
        l
    };
    let (inner, outer) = (layers.first().copied().unwrap_or(0), layers.last().copied().unwrap_or(0));
    s.set("petal_count", sheets.len() as f64);
    s.set("layers", layers.len() as f64);

    let angles = |layer: usize| -> Vec<f64> {
        let mut a: Vec<f64> = sheets.iter().filter(|x| x.layer == layer).map(|x| bud.layout.petals[x.petal].base_angle.rem_euclid(TAU)).collect();
        a.sort_by(|x, y| x.total_cmp(y));
        a
    };
    let outer_a = angles(outer);
    s.set("petals_outer_layer", outer_a.len() as f64);
    let gaps: Vec<f64> = (0..outer_a.len()).map(|i| (outer_a[(i + 1) % outer_a.len()] - outer_a[i]).rem_euclid(TAU)).collect();
    s.set("outer_gap_cv", if gaps.len() > 1 { std(&gaps) / mean(&gaps) } else { 0.0 });
    let mut stag = Vec::new();
    for w in layers.windows(2) {
        let (below, here) = (angles(w[0]), angles(w[1]));
        if below.len() < 2 {
            continue;
        }
        let half = PI / below.len() as f64;
        for a in &here {
            let d = below.iter().map(|b| ang_gap(*a, *b)).fold(f64::MAX, f64::min);
            stag.push((d / half).min(1.0));
        }
    }
    s.set("stagger", mean(&stag));

    let (w, h) = side_extent(sheets.iter().map(|x| &x.pos));
    let width = {
        let r = sheets.iter().flat_map(|x| x.pos.iter()).map(|p| math::sqrt(p[0] * p[0] + p[1] * p[1])).fold(0.0, f64::max);
        2.0 * r
    };
    let _ = w;
    s.set("bud_width", width);
    s.set("bud_aspect", h / width);

    for (name, layer) in [("outer", outer), ("inner", inner)] {
        let shapes: Vec<(f64, f64, f64, f64)> = sheets.iter().filter(|x| x.layer == layer).map(|x| petal_shape(&x.pos)).collect();
        let col = |f: fn(&(f64, f64, f64, f64)) -> f64| shapes.iter().map(f).collect::<Vec<f64>>();
        s.set(&format!("petal_lw_{name}"), mean(&col(|x| x.0 / x.1)));
        s.set(&format!("petal_widest_at_{name}"), mean(&col(|x| x.2)));
        s.set(&format!("petal_margin_{name}"), mean(&col(|x| x.3)));
        s.set(&format!("petal_len_rel_{name}"), mean(&col(|x| x.0)) / width);
    }
    s
}

/// Linear interpolation of the time where `y` (rising) first reaches `level`.
fn crossing(t: &[f64], y: &[f64], level: f64) -> f64 {
    for i in 1..y.len() {
        if y[i] >= level && y[i - 1] < level {
            let f = (level - y[i - 1]) / (y[i] - y[i - 1]);
            return t[i - 1] + f * (t[i] - t[i - 1]);
        }
    }
    if y.first().is_some_and(|v| *v >= level) {
        t[0]
    } else {
        f64::NAN
    }
}

/// Progress 0..1 of a curve from its first to its last value.
fn progress(y: &[f64]) -> Vec<f64> {
    let (a, b) = (y[0], *y.last().unwrap());
    let d = if (b - a).abs() < 1e-12 { 1.0 } else { b - a };
    y.iter().map(|v| (v - a) / d).collect()
}

/// Opening statistics, with the packed bud as frame t = 0.
///
/// Series (one value per frame): `t`, `angle_outer`, `angle_inner`,
/// `angle_mean` (chord angle from straight up, radians, mean over the layer),
/// `outline_angle` (what a side video sees, see `outline_angle`),
/// `silhouette_angle` (the same from the silhouette alone, see `silhouette_angle`),
/// `side_width`, `side_height` (side silhouette, in bud widths),
/// `side_aspect` (height / width).
/// Scalars: `t50_outer`, `t50_inner` (time each layer is half way open),
/// `open_duration_outer` (t90 - t10 of the outer layer), `onset_lag`
/// ((t50_inner - t50_outer) / open_duration_outer), `final_angle_outer`,
/// `final_angle_inner`, `open_diameter` (final top-view diameter / bud width),
/// `open_aspect` (final side height / width), `top_lobedness` (std / mean of
/// the final top outline radius), `final_overlap` (max interpenetration).
pub fn opening_stats(bud: &Bud, o: &Opening) -> Stats {
    let mut s = Stats::default();
    let layers: Vec<usize> = bud.sheets.iter().map(|x| x.layer).collect();
    let outer = layers.iter().copied().max().unwrap_or(0);
    let inner = layers.iter().copied().min().unwrap_or(0);
    let bud_pos: Vec<Vec<P>> = bud.sheets.iter().map(|x| x.pos.clone()).collect();
    let mut frames: Vec<(f64, &Vec<Vec<P>>)> = vec![(0.0, &bud_pos)];
    frames.extend(o.frames.iter().map(|f| (f.t, &f.pos)));
    let width = {
        let r = bud_pos.iter().flatten().map(|p| math::sqrt(p[0] * p[0] + p[1] * p[1])).fold(0.0, f64::max);
        2.0 * r
    };

    let layer_angle = |pos: &Vec<Vec<P>>, l: usize| mean(&pos.iter().zip(&layers).filter(|(_, x)| **x == l).map(|(p, _)| chord_angle(p)).collect::<Vec<_>>());
    let mut ser: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for (t, pos) in &frames {
        let (w, h) = side_extent(pos.iter());
        ser.entry("t").or_default().push(*t);
        ser.entry("angle_outer").or_default().push(layer_angle(pos, outer));
        ser.entry("angle_inner").or_default().push(layer_angle(pos, inner));
        ser.entry("angle_mean").or_default().push(mean(&pos.iter().map(|p| chord_angle(p)).collect::<Vec<_>>()));
        ser.entry("outline_angle").or_default().push(outline_angle(pos));
        ser.entry("silhouette_angle").or_default().push(silhouette_angle(pos));
        ser.entry("side_width").or_default().push(w / width);
        ser.entry("side_height").or_default().push(h / width);
        ser.entry("side_aspect").or_default().push(h / w);
    }
    let t = ser["t"].clone();
    let po = progress(&ser["angle_outer"]);
    let pi = progress(&ser["angle_inner"]);
    let t50o = crossing(&t, &po, 0.5);
    let t50i = crossing(&t, &pi, 0.5);
    let dur = crossing(&t, &po, 0.9) - crossing(&t, &po, 0.1);
    s.set("t50_outer", t50o);
    s.set("t50_inner", t50i);
    s.set("open_duration_outer", dur);
    s.set("onset_lag", (t50i - t50o) / dur);
    s.set("final_angle_outer", *ser["angle_outer"].last().unwrap());
    s.set("final_angle_inner", *ser["angle_inner"].last().unwrap());
    let last = frames.last().unwrap().1;
    let (r, lobed) = top_profile(last.iter(), 72);
    s.set("open_diameter", 2.0 * r / width);
    s.set("open_aspect", *ser["side_aspect"].last().unwrap());
    s.set("top_lobedness", lobed);
    s.set("final_overlap", o.frames.last().map_or(0.0, |f| f.max_overlap));
    s.series = ser.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    s
}
