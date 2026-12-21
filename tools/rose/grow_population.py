"""Grow petals from the fitted outline inputs in the sandbox.

    python3 grow_population.py POPULATION.json OUT.json [N] [LEDGER]

One petal from the fitted mean (no jitter), then N petals with the Blade
term's jitter set to the fitted covariance (seeds 1..N). Flat petals: only
the blade field, so the outline is the in-plane result of growth.
"""
import json, sys
from concurrent.futures import ThreadPoolExecutor
import numpy as np
import runs as R, shapes as S


def inputs(pop, jitter):
    x = pop["mean_fit_x"] if not jitter else pop["jitter"]["mean"]
    K = (len(x) - 1) // 2
    term = {"kind": "blade", "harmonics": [[x[2 * i], x[2 * i + 1]] for i in range(K)], "extension": x[-1]}
    if jitter:
        term["jitter"] = pop["jitter"]["cholesky"]
    return {"complexity": 96, "steps": 48, "frames": 12, "both": [term], "thick_growth": 1.5,
            "noise_mid": {"sigma": 0.003, "patch": 0.3}}


def grow(sc, ledger, seed):
    try:
        d, _ = R.run(sc, ledger, seed=seed, extra=("--iterations", "40000"), timeout=600)
    except Exception as e:  # a petal stuck in relaxation is reported, not fatal
        print(f"seed {seed}: {str(e)[:200]}", file=sys.stderr)
        return None
    xs, tris = R.read(d)
    pts, base = R.projected_outline(xs[-1], tris)
    return S.descriptor(pts, base).tolist(), S.petal_frame(pts, base).tolist(), d


def main():
    pop = json.load(open(sys.argv[1]))
    n = int(sys.argv[3]) if len(sys.argv) > 3 else 16
    ledger = sys.argv[4] if len(sys.argv) > 4 else "/home/user/work/ledger-pop"
    jobs = [("mean", R.scenario("rose-outline-mean", inputs(pop, False)), 1)]
    jobs += [("pop", R.scenario("rose-outline-population", inputs(pop, True)), s) for s in range(1, n + 1)]
    with ThreadPoolExecutor(4) as ex:
        res = list(ex.map(lambda j: grow(j[1], ledger, j[2]), jobs))
    ok = [r for r in res[1:] if r]
    out = {"mean": {"desc": [res[0][0]], "outline": res[0][1], "run": res[0][2]},
           "population": {"desc": [r[0] for r in ok], "outlines": [r[1] for r in ok], "runs": [r[2] for r in ok],
                          "failed_seeds": [s for (_, _, s), r in zip(jobs[1:], res[1:]) if not r]},
           "scenarios": {"mean": jobs[0][1], "population": jobs[1][1]}}
    json.dump(out, open(sys.argv[2], "w"))


if __name__ == "__main__":
    main()
