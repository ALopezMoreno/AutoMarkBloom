"""3D petal form, measured the same way on the RIKEN CT rose and on grown
bilayer petals.

A petal's frame: base b, tip t (the point farthest from the base), axis
a = (t - b) / L, and the adaxial normal n (for the CT rose, the side that
faces the flower's axis; for the bilayer, the upper face). The petal is
cut across at heights s = u / L along the axis, and each cut gives:

- cup: how far the cut's middle sits below the chord between its two edges,
  toward the abaxial side, over the cut's width (a spoon facing inward is
  positive);
- margin: how far each edge turns back, the angle (radians) between the
  outer fifth of the cut and the part just inside it, positive when the
  margin rolls toward the abaxial side (reflexed), averaged over both edges;
- bend: the cut's middle above the base-tip chord on the adaxial side,
  over L (a petal that arches outward and back is negative);
- width: the cut's width over L.
"""
import os, json
import numpy as np

OBJ = "/mnt/project-files/automark-bloom/references/raw/riken-ct-rose/20131201_mRay_Rosa/rosa.obj"
CACHE = "/home/user/work/rosa_petals.npz"
S_CUTS = np.array([0.15, 0.3, 0.45, 0.6, 0.75, 0.9])


def load_ct():
    if os.path.exists(CACHE):
        z = np.load(CACHE, allow_pickle=True)
        return z["v"], z["groups"].item()
    verts, groups, cur = [], {}, None
    for line in open(OBJ, errors="ignore"):
        if line.startswith("v "):
            verts.append([float(x) for x in line.split()[1:4]])
        elif line.startswith("g "):
            cur = line.split()[1]
            groups.setdefault(cur, [])
        elif line.startswith("f ") and cur:
            groups[cur].append([int(p.split("/")[0]) - 1 for p in line.split()[1:4]])
    v = np.array(verts)
    groups = {g: np.array(f) for g, f in groups.items() if f}
    os.makedirs(os.path.dirname(CACHE), exist_ok=True)
    np.savez(CACHE, v=v, groups=np.array(groups, dtype=object))
    return v, groups


def ct_petals():
    """Each CT petal's front surface in the flower frame (z up the axis, origin at the receptacle), in mm."""
    v, g = load_ct()
    pts = lambda name: v[np.unique(g[name].ravel())]
    stem, rcpt = pts("stem_0").mean(0), pts("rcpt_0").mean(0)
    axis = (rcpt - stem) / np.linalg.norm(rcpt - stem)
    a = np.array([1.0, 0, 0]) if abs(axis[0]) < 0.9 else np.array([0, 1.0, 0])
    ex = np.cross(axis, a); ex /= np.linalg.norm(ex)
    ey = np.cross(axis, ex)
    out = []
    names = sorted([k for k in g if k.startswith("petF_")], key=lambda k: int(k.split("_")[1]))
    for k in names:
        f = g[k]
        idx = np.unique(f.ravel())
        remap = -np.ones(len(v), int); remap[idx] = np.arange(len(idx))
        p = v[idx] - rcpt
        p = np.stack([p @ ex, p @ ey, p @ axis], -1)
        out.append({"name": k, "x": p, "tris": remap[f]})
    return out


def frame_ct(x):
    r = np.linalg.norm(x, axis=1)
    b = x[r <= np.quantile(r, 0.03)].mean(0)
    t = x[np.argmax(np.linalg.norm(x - b, axis=1))]
    a = (t - b) / np.linalg.norm(t - b)
    phi = np.arctan2(b[1], b[0])
    ephi = np.array([-np.sin(phi), np.cos(phi), 0.0])
    n_ad = np.cross(a, ephi)
    return b, t, a, n_ad


def densify(x, tris, n=4):
    """Points spread over every triangle (barycentric grid with n per side), so
    coarse meshes cut as finely as the CT scan."""
    pts = []
    for i in range(n + 1):
        for j in range(n + 1 - i):
            k = n - i - j
            pts.append((i * x[tris[:, 0]] + j * x[tris[:, 1]] + k * x[tris[:, 2]]) / n)
    return np.concatenate(pts)


def frame_bilayer(x, tris):
    b = x[0]
    t = x[np.argmax(np.linalg.norm(x - b, axis=1))]
    a = (t - b) / np.linalg.norm(t - b)
    tri = x[tris]
    fn = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]).sum(0)  # upper face (+z when flat)
    return b, t, a, fn


def profiles(x, b, t, a, n_hint, cuts=S_CUTS, band=0.03):
    L = np.linalg.norm(t - b)
    c, _, vt = np.linalg.svd(x - x.mean(0), full_matrices=False)
    n = vt[2] - (vt[2] @ a) * a
    n /= np.linalg.norm(n)
    if n @ n_hint < 0:
        n = -n
    ew = np.cross(n, a)
    q = x - b
    u, w, h = q @ a / L, q @ ew / L, q @ n / L
    rec = {k: [] for k in ("cup", "margin", "bend", "width")}
    for s in cuts:
        m = np.abs(u - s) < band
        if m.sum() < 12:
            for k in rec:
                rec[k].append(np.nan)
            continue
        ww, hh = w[m], h[m]
        o = np.argsort(ww); ww, hh = ww[o], hh[o]
        lo, hi = ww[0], ww[-1]
        wid = hi - lo
        wc = 0.5 * (lo + hi)
        # Smooth the cut into a profile h(w) by medians in bins.
        nb = 20
        edges = np.linspace(lo, hi, nb + 1)
        hb = np.array([np.median(hh[(ww >= edges[i]) & (ww <= edges[i + 1])]) if ((ww >= edges[i]) & (ww <= edges[i + 1])).any() else np.nan for i in range(nb)])
        wb = 0.5 * (edges[:-1] + edges[1:])
        ok = ~np.isnan(hb)
        hb = np.interp(wb, wb[ok], hb[ok])
        mid = np.interp(wc, wb, hb)
        chord = 0.5 * (hb[0] + hb[-1])
        rec["cup"].append((chord - mid) / wid)
        rec["bend"].append(mid)
        rec["width"].append(wid)
        # Margin turn: slope of the outer fifth against the next fifth, per side.
        turns = []
        for side in (0, 1):
            seg = hb if side == 0 else hb[::-1]
            ws = (wb - lo) if side == 0 else (hi - wb[::-1])
            outer = np.polyfit(ws[:4], seg[:4], 1)[0]
            inner = np.polyfit(ws[4:9], seg[4:9], 1)[0]
            # Seen from the middle, an edge rolling abaxially goes down (h falls toward the edge).
            # ws grows inward, so falling toward the edge means slope > that of the inner part.
            turns.append(np.arctan(outer) - np.arctan(inner))
        rec["margin"].append(-float(np.mean(turns)))
    return {k: np.array(v) for k, v in rec.items()}


def ct_table():
    rows = []
    for p in ct_petals():
        b, t, a, nh = frame_ct(p["x"])
        pr = profiles(p["x"], b, t, a, nh)
        rows.append({"name": p["name"], "L_mm": float(np.linalg.norm(t - b)), **{k: v.tolist() for k, v in pr.items()}})
    return rows


if __name__ == "__main__":
    rows = ct_table()
    json.dump({"cuts": S_CUTS.tolist(), "petals": rows}, open("/home/user/work/ct_form.json", "w"))
    for r in rows:
        print(r["name"], "%.0f" % r["L_mm"], "cup", np.round(r["cup"], 2), "margin", np.round(r["margin"], 2), "bend", np.round(r["bend"], 2))
