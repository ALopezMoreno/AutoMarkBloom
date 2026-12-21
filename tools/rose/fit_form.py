"""Fit the bilayer's curvature inputs to the 3D form of the RIKEN CT rose.

    python3 fit_form.py OUT.json [group ...]

The CT petals (front surfaces, outer to inner) are split into whorl groups,
and each group's mean cup, margin and bend profiles (form3d.py) are the
target. The petal outline is the CT rose's own fitted blade field (from
fit_outlines.py). Five inputs set the faces' growth difference, all smooth
fields of the half-disc (no per-petal handles):

- cup:     the lower face grows `cup` more across the petal, everywhere
           (the upper face comes out concave: a spoon facing inward);
- reflex:  the upper face grows `reflex * r^p` more across (p = `reflex_p`),
           so toward the tip the difference flips and the margins roll back;
- bend:    the upper face grows `bend` more along the petal near its base
           (y < 0.3), so the petal leans out from the claw;
- arch:    the upper face grows `arch * r^2` more along, so the blade arches
           back toward the tip;
- dome:    both faces grow `dome * r^2` less along the margin's direction
           (tangential), so the outer blade is short of circumference and
           the petal can curve both ways at once (a spoon has positive
           Gaussian curvature, which bending alone cannot give).

Levenberg-Marquardt with finite differences, runs in parallel. All but
reflex_p (kept at 4) are fitted.
"""
import json, sys, os
from concurrent.futures import ThreadPoolExecutor
import numpy as np
import shapes as S, runs as R, form3d as F

LEDGER = "/home/user/work/ledger-form"
NAMES = ["cup", "reflex", "reflex_p", "bend", "arch", "dome"]
GROUPS = {"outer": range(5, 15), "middle": range(15, 31), "inner": range(31, 47)}
KEYS = ("cup", "margin", "bend")
WEIGHT = {"cup": 1.0, "margin": 0.0, "bend": 1.0}  # the CT margin turn is too noisy to fit; reported only


def ct_targets():
    d = json.load(open("/home/user/work/ct_form.json"))
    out = {}
    for g, idx in GROUPS.items():
        rows = [p for p in d["petals"] if int(p["name"].split("_")[1]) in idx]
        out[g] = {k: np.nanmean([r[k] for r in rows], 0) for k in KEYS + ("width",)}
        out[g]["sd"] = {k: np.nanstd([r[k] for r in rows], 0) for k in KEYS}
    return out


def outline_inputs():
    f = json.load(open("/home/user/work/fits_k5.json"))
    x = np.mean([c["x"] for c in f["ct"]], 0)
    K = f["K"]
    return [[x[2 * i], x[2 * i + 1]] for i in range(K)], float(x[-1])


def bilayer(p, h, ext, light=True):
    cup, reflex, rp, bend, arch, dome = p
    up = [{"kind": "profile", "dir": "across", "amp": reflex, "power": rp},
          {"kind": "profile", "dir": "along", "amp": bend, "of": "y", "band": [-0.5, 0.3], "soft": 0.15},
          {"kind": "profile", "dir": "along", "amp": arch, "power": 2.0}]
    lo = [{"kind": "profile", "dir": "across", "amp": cup}]
    return {"complexity": 64 if light else 96, "steps": 48, "frames": 12,
            "both": [{"kind": "blade", "harmonics": h, "extension": ext},
                     {"kind": "profile", "dir": "tangential", "amp": -dome, "power": 2.0}],
            "upper": up, "lower": lo, "thick_growth": 1.5,
            "noise_mid": {"sigma": 0.002, "patch": 0.3}, "noise_diff": {"sigma": 0.0002, "patch": 0.3}}


def grow(p, h, ext, tag, light=True, seed=1):
    sc = R.scenario(tag, bilayer(p, h, ext, light), rings=20 if light else 28, thickness=0.02)
    # A cap on relaxation iterations per frame: a petal that would need more
    # is snapping through contact, far from any CT petal.
    d, _ = R.run(sc, LEDGER, seed=seed, extra=("--iterations", "40000"))
    xs, tris = R.read(d)
    x = xs[-1]
    b, t, a, nh = F.frame_bilayer(x, tris)
    return F.profiles(F.densify(x, tris), b, t, a, nh), d


def resid(pr, tg):
    r = []
    for k in KEYS:
        v = np.nan_to_num(pr[k] - tg[k], nan=0.5)
        r.append(np.sqrt(WEIGHT[k]) * v)
    return np.concatenate(r)


FREE = [0, 1, 3, 4, 5]    # all but reflex_p
STEP = np.array([0.004, 0.004, 0.5, 0.004, 0.004, 0.01])
MAXSTEP = np.array([0.015, 0.015, 2, 0.015, 0.015, 0.05])


def fit(group, tg, h, ext, p0, iters=3):
    """Levenberg-Marquardt: one batch of finite differences, then one batch
    of trial steps at four dampings; the best trial is kept only if it
    lowers the cost."""
    p = np.array(p0, float)
    hist = []
    with ThreadPoolExecutor(4) as ex:
        pr, d = grow(p, h, ext, f"form-{group}-start")
        r0 = resid(pr, tg)
        cost = float(r0 @ r0)
        hist.append({"p": p.tolist(), "cost": cost, "run": d})
        print(group, "start cost %.4f" % cost, dict(zip(NAMES, np.round(p, 4))), flush=True)
        for it in range(iters):
            pts = [p + np.eye(len(p))[i] * STEP[i] for i in FREE]
            res = list(ex.map(lambda ij: grow(ij[1], h, ext, f"form-{group}-{it}-j{ij[0]}"), enumerate(pts)))
            J = np.stack([(resid(res[j][0], tg) - r0) / STEP[i] for j, i in enumerate(FREE)], 1)
            A, g = J.T @ J, J.T @ r0
            trials = []
            for lam in (0.01, 0.1, 1.0, 10.0):
                dp = -np.linalg.solve(A + lam * np.diag(np.diag(A)) + 1e-9 * np.eye(len(FREE)), g)
                q = p.copy()
                q[FREE] += np.clip(dp, -MAXSTEP[FREE], MAXSTEP[FREE])
                trials.append(q)
            res = list(ex.map(lambda ij: grow(ij[1], h, ext, f"form-{group}-{it}-t{ij[0]}"), enumerate(trials)))
            costs = [float(resid(r[0], tg) @ resid(r[0], tg)) for r in res]
            b = int(np.argmin(costs))
            print(group, it, "trial costs", np.round(costs, 4), flush=True)
            if costs[b] < cost:
                p, cost, r0 = trials[b], costs[b], resid(res[b][0], tg)
                hist.append({"p": p.tolist(), "cost": cost, "run": res[b][1]})
                print(group, it, "cost %.4f" % cost, dict(zip(NAMES, np.round(p, 4))), flush=True)
            else:
                print(group, it, "no trial improved; stop", flush=True)
                break
    return p, hist


def main():
    out = sys.argv[1]
    groups = sys.argv[2:] or list(GROUPS)
    tgs = ct_targets()
    h, ext = outline_inputs()
    res = json.load(open(out)) if os.path.exists(out) else {}
    for g in groups:
        p0 = list(res[g]["params"].values()) if g in res else [0.03, 0.0, 4.0, 0.0, 0.0]
        p0 = (p0 + [0.0])[:6]
        p, hist = fit(g, tgs[g], h, ext, p0)
        if g in res:
            hist = res[g]["history"] + hist
        res[g] = {"params": dict(zip(NAMES, p.tolist())), "history": hist,
                  "target": {k: np.asarray(v).tolist() for k, v in tgs[g].items() if k != "sd"}}
        json.dump(res, open(out, "w"), indent=1)


if __name__ == "__main__":
    main()
