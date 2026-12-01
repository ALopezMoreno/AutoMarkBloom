"""Compare generated opening curves with clip measurements on normalised time.

    python3 compare.py BASELINE.json OUT.png [CLIP_DIR/measurements.json ...] [--json OUT.json]

BASELINE.json is `tune stats` output. Each curve's time is normalised by its
own silhouette width: tau = (t - t50) / (t90 - t10), where tN is when the
width has made N% of its rise. A uniform speed-up of a clip cancels out, so
real clips (seconds of video) and generated flowers (t in 0..1) line up.
The JSON output has, per clip and for the generator, the curves resampled on
a common tau grid and the scalars that do not need a clock.
"""
import json, math, sys

import numpy as np

TAU = np.linspace(-1.5, 2.0, 36)


def crossing(t, y, level):
    for i in range(1, len(y)):
        if y[i] >= level > y[i - 1]:
            f = (level - y[i - 1]) / (y[i] - y[i - 1])
            return t[i - 1] + f * (t[i] - t[i - 1])
    return float("nan")


def normalise(t, series):
    # Time runs on the rise of the silhouette width: every view shows it, and
    # real flowers that stay cup-shaped hardly change their outline angle.
    a = np.array(series["side_width"], float)
    # Light smoothing so mask noise in the closed bud doesn't fake an early crossing.
    if len(a) >= 5:
        a = np.convolve(np.pad(a, 2, mode="edge"), np.ones(5) / 5, mode="valid")
    lo, hi = a[: max(1, len(a) // 10)].mean(), a[-max(1, len(a) // 10):].mean()
    ang = np.array(series["silhouette_angle"], float)
    alo, ahi = ang[: max(1, len(ang) // 10)].mean(), ang[-max(1, len(ang) // 10):].mean()
    p = (a - lo) / (hi - lo if abs(hi - lo) > 1e-9 else 1.0)
    t10, t50, t90 = (crossing(t, p, q) for q in (0.1, 0.5, 0.9))
    tau = (np.array(t) - t50) / (t90 - t10)
    out = {}
    for k in ("silhouette_angle", "side_width", "side_aspect"):
        y = np.array(series[k], float)
        if k == "side_width":
            y = y / y[0]
        out[k] = np.interp(TAU, tau, y, left=np.nan, right=np.nan).tolist()
    return out, {"angle_closed": float(alo), "angle_open": float(ahi), "open_width": float(np.array(series["side_width"])[-1] / series["side_width"][0]),
                 "open_aspect": float(series["side_aspect"][-1]), "rise_fraction": float((t90 - t10) / (t[-1] - t[0]))}


def main(argv):
    base, out, rest = argv[0], argv[1], argv[2:]
    jout = None
    if "--json" in rest:
        i = rest.index("--json")
        jout = rest[i + 1]
        rest = rest[:i] + rest[i + 2:]
    b = json.load(open(base))
    gen = [normalise(f["stats"]["series"]["t"], f["stats"]["series"]) for f in b["flowers"]]
    clips = []
    for p in rest:
        m = json.load(open(p))
        clips.append((m["clip"], normalise(m["series"]["t_video"], m["series"])))

    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig, ax = plt.subplots(1, 3, figsize=(13, 3.6))
    titles = {"silhouette_angle": "outline angle (deg)", "side_width": "width / closed width", "side_aspect": "height / width"}
    for a, k in zip(ax, titles):
        g = np.array([c[0][k] for c in gen], float)
        if k == "silhouette_angle":
            g = np.degrees(g)
        a.fill_between(TAU, np.nanmin(g, 0), np.nanmax(g, 0), color="#a8325f", alpha=0.18, lw=0, label=f"generator, {len(gen)} seeds")
        a.plot(TAU, np.nanmedian(g, 0), color="#a8325f", lw=1.5)
        for name, (cur, _) in clips:
            y = np.array(cur[k], float)
            a.plot(TAU, np.degrees(y) if k == "silhouette_angle" else y, lw=1.2, label=name[:40])
        a.set_title(titles[k], fontsize=10)
        a.set_xlabel("normalised time (0 = half open)")
    ax[0].legend(fontsize=7, loc="upper left")
    fig.tight_layout()
    fig.savefig(out, dpi=110)
    if jout:
        json.dump({"tau": TAU.tolist(),
                   "generator": [{"seed": f["seed"], "curves": c, "scalars": s} for f, (c, s) in zip(b["flowers"], gen)],
                   "clips": [{"clip": n, "curves": c, "scalars": s} for n, (c, s) in clips]}, open(jout, "w"), indent=1)


if __name__ == "__main__":
    main(sys.argv[1:])
