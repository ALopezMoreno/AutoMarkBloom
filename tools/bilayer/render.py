"""Render bilayer sandbox runs: one row per run folder.

    python tools/bilayer/render.py out.png <run dir> [<run dir> ...] [--frames N] [--title TEXT]

Columns: up to N development frames seen from the front (default 3), then
the last frame from the side and from above. Run folders are in the
exchange format (core/src/petal/exchange.rs). All frames of one row share
one scale, so growth is visible.
"""
import json
import os
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.colors import LightSource
from mpl_toolkits.mplot3d.art3d import Poly3DCollection


def draw(ax, pos, tris, elev, azim, box):
    light = LightSource(azdeg=315, altdeg=45)
    v = pos[tris]
    n = np.cross(v[:, 1] - v[:, 0], v[:, 2] - v[:, 0])
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    shade = light.shade_normals(n, fraction=1.0)
    # Upper face pink, lower face paler, so rolls and reflexes read.
    up = np.array([0.93, 0.50, 0.60])
    lo = np.array([0.98, 0.82, 0.80])
    facing = n @ np.array(view_dir(elev, azim)) > 0
    base = np.where(facing[:, None], up[None, :], lo[None, :])
    colors = np.clip(base * (0.35 + 0.65 * np.abs(shade)[:, None]), 0, 1)
    ax.add_collection3d(Poly3DCollection(v, facecolors=colors, edgecolors="none"))
    c, s = box
    ax.set_xlim(c[0] - s, c[0] + s)
    ax.set_ylim(c[1] - s, c[1] + s)
    ax.set_zlim(c[2] - s, c[2] + s)
    ax.set_box_aspect((1, 1, 1))
    ax.view_init(elev=elev, azim=azim)
    ax.set_axis_off()


def view_dir(elev, azim):
    e, a = np.radians(elev), np.radians(azim)
    return np.cos(e) * np.cos(a), np.cos(e) * np.sin(a), np.sin(e)


def main():
    args = sys.argv[1:]
    nf, title = 3, None
    if "--frames" in args:
        i = args.index("--frames")
        nf = int(args[i + 1])
        del args[i : i + 2]
    if "--title" in args:
        i = args.index("--title")
        title = args[i + 1]
        del args[i : i + 2]
    out, runs = args[0], args[1:]
    cols = nf + 2
    fig = plt.figure(figsize=(3.2 * cols, 3.8 * len(runs)), dpi=110)
    for i, f in enumerate(runs):
        man = json.load(open(os.path.join(f, "manifest.json")))
        frames = json.load(open(os.path.join(f, "frames.json")))
        meas = json.load(open(os.path.join(f, "measures.json")))
        tris = np.array(next(fr["tris"] for fr in frames if fr.get("tris")))
        all_pos = np.concatenate([np.array(fr["pos"]) for fr in frames])
        lo, hi = all_pos.min(0), all_pos.max(0)
        box = ((lo + hi) / 2, (hi - lo).max() / 2 * 0.9)
        pick = sorted(set(np.linspace(0, len(frames) - 1, nf).round().astype(int)))
        views = [(frames[k], "oblique", 35, -60) for k in pick] + [(frames[-1], "side", 10, 0), (frames[-1], "top", 89, -90)]
        for j, (fr, name, elev, azim) in enumerate(views):
            ax = fig.add_subplot(len(runs), cols, i * cols + j + 1, projection="3d")
            draw(ax, np.array(fr["pos"]), tris, elev, azim, box)
            if j == 0:
                info = man["info"]
                ax.set_title(
                    f"{man['scenario']['name']}  ({info.get('vertices', '?')} vertices, k {info.get('complexity', '?')}, {man['seconds']:.1f} s)\n"
                    f"t {fr['t']:.2f};  waves {meas['margin_waves']:.1f}, margin rms {meas['margin_rms']:.3f}, total K {meas['total_gaussian']:.2f}",
                    loc="left",
                    fontsize=9,
                )
            else:
                ax.set_title(f"{name}, t {fr['t']:.2f}", fontsize=9)
    if title:
        fig.suptitle(title, fontsize=12)
    fig.tight_layout()
    fig.savefig(out)


if __name__ == "__main__":
    main()
