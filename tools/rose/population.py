"""How typical are bilayer petal outlines among the 3,138 clean rose photos?

    python3 population.py FITS.json OUT.json

Unusualness of an outline = mean descriptor distance to its 10 nearest real
roses (8 harmonics, petal frame). Typicality = % of real roses (each scored
against the others) that are more unusual: 50 is a typical rose. Scores:

- before: the hand-set rose preset as grown at ext 5 (bilayer gate run);
- fitted mean: the blade field fitted to the mean fresh rose, one petal;
- fitted population: petals drawn from the fitted inputs' mean and
  covariance over fresh roses (the Blade term's `jitter`), as target outlines,
  with the covariance shrunk so the outlines spread as much as fresh roses.
"""
import json, sys
import numpy as np
import shapes as S

rng = np.random.default_rng(1)


def main():
    fits = json.load(open(sys.argv[1]))
    roses = fits["roses"]
    ref = np.array([r["desc"] for r in roses])
    real_u = S.knn_unusualness(ref, ref, self_in_ref=True)
    real_nn = np.array([r["nearest_rose"] for r in roses])
    typ = lambda u: [float((real_u > x).mean() * 100) for x in u]
    K = fits["K"]
    hx = lambda x: ([[x[2 * i], x[2 * i + 1]] for i in range(K)], x[-1])

    before = json.load(open("/mnt/project-files/automark-bloom/bilayer/outline-vs-blade.json"))
    rs = before["species"][before["names"].index("rose")]
    bdesc = np.array([S.efd(np.array(o)) for o in rs["bilayer_outlines"]])

    xm = np.array(fits["fresh_mean_fit"]["x"])
    mdesc = S.descriptor(S.target_outline(*hx(xm)), 0)[None]

    X = np.array([r["x"] for r in roses if r["health"] == "fresh" and r["fit_dist"] < 0.06])
    mu, C = X.mean(0), np.cov(X.T)
    Lc = np.linalg.cholesky(C + 1e-9 * np.eye(len(mu)))
    sp = lambda d: float(np.sqrt(((d - d.mean(0)) ** 2).sum(1).mean()))
    fresh = np.array([r["desc"] for r in roses if r["health"] == "fresh"])
    z = rng.standard_normal((300, len(mu)))

    def population(scale):
        draws = mu + scale * z @ Lc.T
        draws[:, -1] = np.clip(draws[:, -1], *fits["ext_bounds"])
        return np.array([S.descriptor(S.target_outline(*hx(x)), 0) for x in draws])

    # The fits' covariance also holds their residuals (and wrong bases), so
    # the drawn outlines spread wider than fresh roses do; shrink the factor
    # until the spreads match.
    scale = 1.0
    for _ in range(3):
        pdesc = population(scale)
        scale *= sp(fresh) / sp(pdesc)
    pdesc = population(scale)
    Lc = Lc * scale
    print(f"jitter scale {scale:.3f}")

    out = {"real": {"typicality_median": 50.0, "nearest_median": float(np.median(real_nn))}}
    for name, d in (("before", bdesc), ("fitted_mean", mdesc), ("fitted_population", pdesc)):
        u = S.knn_unusualness(ref, d)
        out[name] = {"typicality": typ(u), "nearest": S.nearest(ref, d).tolist(),
                     "typicality_median": float(np.median(typ(u))), "nearest_median": float(np.median(S.nearest(ref, d)))}
        print(f"{name:18s} typicality median {out[name]['typicality_median']:5.1f}%  nearest median {out[name]['nearest_median']:.4f}")
    # The population's spread against the real spread (rms distance to own mean).
    out["spread"] = {"fresh_roses": sp(fresh), "all_roses": sp(ref), "fitted_population": sp(pdesc)}
    print("spread", out["spread"])
    out["jitter"] = {"mean": mu.tolist(), "cholesky": Lc.tolist(), "n": len(X), "scale": scale}
    out["mean_fit_x"] = xm.tolist()
    json.dump(out, open(sys.argv[2], "w"))


if __name__ == "__main__":
    main()
