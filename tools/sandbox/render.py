"""Render runs from the ledger: one row per run folder, three views each.

    python tools/sandbox/render.py out.png <ledger>/runs/<run id> [...]

Each run folder is in the exchange format (core/src/petal/exchange.rs):
manifest.json, frames.json (the last frame is drawn), measures.json.
"""
import os
import json
import sys

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
import numpy as np
from matplotlib.colors import LightSource
from mpl_toolkits.mplot3d.art3d import Poly3DCollection

VIEWS = [("front", 20, -90), ("side", 10, 0), ("top", 89, -90)]


def draw(ax, pos, tris, elev, azim):
    light = LightSource(azdeg=315, altdeg=45)
    v = pos[tris]
    n = np.cross(v[:, 1] - v[:, 0], v[:, 2] - v[:, 0])
    n /= np.linalg.norm(n, axis=1, keepdims=True) + 1e-12
    shade = light.shade_normals(n, fraction=1.0)
    base = np.array([0.93, 0.55, 0.62])
    colors = np.clip(base[None, :] * (0.35 + 0.65 * np.abs(shade)[:, None]), 0, 1)
    ax.add_collection3d(Poly3DCollection(v, facecolors=colors, edgecolors="none"))
    lo, hi = pos.min(0), pos.max(0)
    c, s = (lo + hi) / 2, (hi - lo).max() / 2
    ax.set_xlim(c[0] - s, c[0] + s)
    ax.set_ylim(c[1] - s, c[1] + s)
    ax.set_zlim(c[2] - s, c[2] + s)
    ax.set_box_aspect((1, 1, 1))
    ax.view_init(elev=elev, azim=azim)
    ax.set_axis_off()


def main():
    out, files = sys.argv[1], sys.argv[2:]
    fig = plt.figure(figsize=(4 * len(VIEWS), 4 * len(files)), dpi=110)
    for i, f in enumerate(files):
        man = json.load(open(os.path.join(f, "manifest.json")))
        frames = json.load(open(os.path.join(f, "frames.json")))
        meas = json.load(open(os.path.join(f, "measures.json")))
        tris = np.array(next(fr["tris"] for fr in frames if fr.get("tris")))
        pos = np.array(frames[-1]["pos"])
        for j, (name, elev, azim) in enumerate(VIEWS):
            ax = fig.add_subplot(len(files), len(VIEWS), i * len(VIEWS) + j + 1, projection="3d")
            draw(ax, pos, tris, elev, azim)
            if j == 0:
                ax.set_title(
                    f"{man['scenario']['name']} / {man['model']}  ({man['info'].get('vertices', '?')} vertices, {man['seconds']:.1f} s)\n"
                    f"waves {meas['margin_waves']:.1f}, margin rms {meas['margin_rms']:.3f}, total K {meas['total_gaussian']:.2f}"
                    + (f", away |H| {meas['away']['mean_curvature_abs']:.3f}" if meas.get("away") else ""),
                    loc="left",
                    fontsize=10,
                )
            else:
                ax.set_title(name, fontsize=9)
    fig.tight_layout()
    fig.savefig(out)


if __name__ == "__main__":
    main()
