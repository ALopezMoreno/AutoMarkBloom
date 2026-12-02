"""Measure a segmented flower mesh from the RIKEN Flower CT Volume Library
(Ijiri et al., SIGGRAPH 2014): groups stem_0, rcpt_0 (receptacle), and
petF_i / petB_i (front and back surface of petal i).

    python3 ct_mesh.py FLOWER.obj OUTDIR

Writes measurements.json (keys follow core/src/measure.rs where they mean the
same thing) and views.png (side and top view, each petal its own colour).
The flower axis runs from the stem's centroid through the receptacle's.
Per petal: base = its points nearest the receptacle, tip = its point
farthest from the base; chord angle = angle of base->tip from the axis.
"""
import json, math, os, sys

import numpy as np


def load(path):
    verts, groups, cur = [], {}, None
    for line in open(path, errors="ignore"):
        if line.startswith("v "):
            verts.append([float(x) for x in line.split()[1:4]])
        elif line.startswith("g "):
            cur = line.split()[1]
            groups.setdefault(cur, [])
        elif line.startswith("f ") and cur:
            groups[cur].append([int(p.split("/")[0]) - 1 for p in line.split()[1:]])
    v = np.array(verts)
    return v, {g: np.array(f) for g, f in groups.items() if f}


def main(obj, outdir):
    os.makedirs(outdir, exist_ok=True)
    v, g = load(obj)
    pts = lambda name: v[np.unique(g[name].ravel())]
    stem, rcpt = pts("stem_0").mean(0), pts("rcpt_0").mean(0)
    axis = (rcpt - stem) / np.linalg.norm(rcpt - stem)
    # Orthonormal frame with z along the axis, origin at the receptacle.
    a = np.array([1.0, 0, 0]) if abs(axis[0]) < 0.9 else np.array([0, 1.0, 0])
    ex = np.cross(axis, a); ex /= np.linalg.norm(ex)
    ey = np.cross(axis, ex)
    to_local = lambda p: np.stack([(p - rcpt) @ ex, (p - rcpt) @ ey, (p - rcpt) @ axis], -1)
    petals = sorted([k for k in g if k.startswith("petF_")], key=lambda k: int(k.split("_")[1]))
    rec = []
    allp = []
    for k in petals:
        p = to_local(pts(k))
        allp.append(p)
        r_base = np.linalg.norm(p, axis=1)
        base = p[r_base <= np.quantile(r_base, 0.03)].mean(0)
        tip = p[np.argmax(np.linalg.norm(p - base, axis=1))]
        d = tip - base
        ang = math.atan2(math.hypot(d[0], d[1]), d[2])
        rec.append({"petal": k, "chord_angle": ang, "chord_len_mm": float(np.linalg.norm(d)),
                    "base_azimuth": math.atan2(base[1], base[0]), "base_r_mm": float(math.hypot(base[0], base[1])), "base_z_mm": float(base[2])})
    allp = np.concatenate(allp)
    radial = np.hypot(allp[:, 0], allp[:, 1])
    # Top-view outline over 72 azimuth sectors.
    az = np.mod(np.arctan2(allp[:, 1], allp[:, 0]), 2 * math.pi)
    rmax = np.zeros(72)
    np.maximum.at(rmax, (az / (2 * math.pi) * 72).astype(int).clip(0, 71), radial)
    rmax = rmax[rmax > 0]
    angles = np.array([r["chord_angle"] for r in rec])
    # The library numbers petals from the outside in (petF_0 is outermost;
    # checked on the side and top views).
    n = len(rec)
    k = max(1, n // 4)
    scal = {"petal_count": n,
            "diameter_mm": float(2 * radial.max()), "height_mm": float(allp[:, 2].max() - allp[:, 2].min()),
            "open_aspect": float((allp[:, 2].max() - allp[:, 2].min()) / (2 * radial.max())),
            "top_lobedness": float(rmax.std() / rmax.mean()),
            "angle_outer_quarter": float(angles[:k].mean()), "angle_inner_quarter": float(angles[-k:].mean()),
            "angle_mean": float(angles.mean())}
    doc = {"source": "RIKEN Flower CT Volume Library, 20131201_mRay_Rosa (Ijiri et al. 2014). Academic use with citation.",
           "units": "mm, radians", "scalars": scal, "petals": rec}
    json.dump(doc, open(os.path.join(outdir, "measurements.json"), "w"), indent=1)
    views(v, g, petals, to_local, os.path.join(outdir, "views.png"))
    print(json.dumps(scal, indent=1))


def views(v, g, petals, to_local, path):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.collections import PolyCollection
    fig, ax = plt.subplots(1, 2, figsize=(10, 5))
    cmap = plt.get_cmap("viridis")
    for i, k in enumerate(["stem_0", "rcpt_0"] + petals):
        p = to_local(v)[g[k]]
        col = "#888888" if not k.startswith("pet") else cmap(i / (len(petals) + 2))
        for a, (c0, c1) in zip(ax, [(0, 2), (0, 1)]):
            # Draw back to front along the view direction.
            depth = p[..., 1].mean(1) if c1 == 2 else p[..., 2].mean(1)
            o = np.argsort(depth)
            a.add_collection(PolyCollection(p[o][..., [c0, c1]], facecolors=col, edgecolors="none", alpha=0.9))
    for a, t in zip(ax, ["side (mm)", "top (mm)"]):
        a.autoscale(); a.set_aspect("equal"); a.set_title(t)
    fig.tight_layout()
    fig.savefig(path, dpi=110)


if __name__ == "__main__":
    main(*sys.argv[1:3])
