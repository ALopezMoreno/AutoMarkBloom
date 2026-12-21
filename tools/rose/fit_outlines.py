"""Fit the bilayer's blade growth field to every clean rose photo outline.

    python3 fit_outlines.py OUT.json [K]

For each of the 3,138 unflagged outlines, find the harmonics of G (K of them,
on theta = 2 psi) and the extension whose target outline (outline.rs, what a
flat bilayer petal grows to) has the closest 8-harmonic descriptor. Also fits
the 49 flattened RIKEN CT petals. Writes the fitted inputs, the residual
distance of each fit and each petal's distance to its nearest other rose.
"""
import json, sys
from multiprocessing import Pool
import numpy as np
from scipy.optimize import least_squares
import shapes as S

K = int(sys.argv[2]) if len(sys.argv) > 2 else 5
EXT = (1.5, 12.0)
STARTS = [
    [0.8, 0, -0.25, 0] + [0] * (2 * K - 4),
    [0.5, 0, 0.1, 0] + [0] * (2 * K - 4),
    [1.0, 0, -0.1, 0, -0.15, 0] + [0] * (2 * K - 6),
]


def unpack(x):
    return [[x[2 * i], x[2 * i + 1]] for i in range(K)], x[-1]


def model_desc(x):
    h, ext = unpack(x)
    return S.descriptor(S.target_outline(h, ext), 0)


def fit_one(target, starts=None, nfev=80):
    best = None
    for x0 in starts if starts is not None else [np.array(s[:2 * K] + [e]) for s in STARTS for e in (4.0, 7.0)]:
        if True:
            lo = np.r_[[-2.0] * 2 * K, EXT[0]]
            hi = np.r_[[2.0] * 2 * K, EXT[1]]
            r = least_squares(lambda x: model_desc(x) - target, x0, bounds=(lo, hi), x_scale=0.1, max_nfev=nfev)
            d = np.linalg.norm(r.fun)
            if best is None or d < best[0]:
                best = (d, r.x)
    return best[0], best[1].tolist()


START = None


def fit_from_mean(target):
    return fit_one(target, starts=[START])


def main():
    out = sys.argv[1]
    roses = S.load_roses()
    desc = np.array([S.descriptor(np.array(r["outline"]), r["base"]) for r in roses])
    ct = S.load_ct_outlines()
    ct_desc = np.array([S.descriptor(np.array(c["outline"]), 0) for c in ct])
    # The fresh mean first, from several starts; every petal then starts there.
    d0, x0 = fit_one(desc[[r["health"] == "fresh" for r in roses]].mean(0), nfev=400)
    print(f"fresh-mean fit: residual {d0:.4f}, x {np.round(x0, 3).tolist()}")
    global START
    START = np.array(x0)
    with Pool(4) as p:
        fits = p.map(fit_from_mean, list(desc) + list(ct_desc), chunksize=8)
    n = len(roses)
    # Nearest other rose for each rose (the spread the fit residual compares against).
    nn = []
    for i in range(0, n, 256):
        d = np.sqrt(((desc[i:i + 256, None] - desc[None]) ** 2).sum(-1))
        for j in range(d.shape[0]):
            d[j, i + j] = np.inf
        nn.append(d.min(1))
    nn = np.concatenate(nn)
    recs = []
    for i, r in enumerate(roses):
        recs.append({"name": r["name"], "health": r["health"], "colour": r["colour"], "desc": desc[i].tolist(),
                     "fit_dist": fits[i][0], "x": fits[i][1], "nearest_rose": float(nn[i])})
    ctrecs = [{"name": c["name"], "desc": ct_desc[i].tolist(), "fit_dist": fits[n + i][0], "x": fits[n + i][1]} for i, c in enumerate(ct)]
    json.dump({"K": K, "fresh_mean_fit": {"dist": d0, "x": x0}, "ext_bounds": EXT, "roses": recs, "ct": ctrecs}, open(out, "w"))
    fd = np.array([f[0] for f in fits[:n]])
    print(f"K={K}: fit residual median {np.median(fd):.4f} p90 {np.quantile(fd, .9):.4f}; nearest-rose median {np.median(nn):.4f}")
    print(f"CT fit residual median {np.median([f[0] for f in fits[n:]]):.4f}")


if __name__ == "__main__":
    main()
