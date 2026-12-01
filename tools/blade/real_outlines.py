"""Real rose petal outlines for the Fourier growth-field study.

Two sources from the RIKEN Flower CT rose (Ijiri et al. 2014, academic use
with citation), both in the project's references/raw/riken-ct-rose folder:

* petal.bmp, petal1.bmp: photos of single petals laid flat. Segmented by
  yellowness against the grey background.
* rosa.obj: the segmented CT mesh. Each petal's front surface (petF_k) is
  flattened with a least-squares conformal map (Levy et al. 2002), and its
  boundary loop is the outline. The base is the boundary vertex nearest the
  receptacle.

Writes {"outlines": [{"name", "outline", "base", "source", ...}]} for
`blade_study measure`, with outlines y-up and the base index marked.

    python3 real_outlines.py <riken-ct-rose/20131201_mRay_Rosa dir> out.json
"""
import json
import sys
from collections import defaultdict

import numpy as np
from PIL import Image
import contourpy


def otsu(v):
    hist, edges = np.histogram(v, 256)
    c = (edges[:-1] + edges[1:]) / 2
    w0 = np.cumsum(hist)
    w1 = w0[-1] - w0
    m0 = np.cumsum(hist * c) / np.maximum(w0, 1)
    m1 = (np.sum(hist * c) - np.cumsum(hist * c)) / np.maximum(w1, 1)
    return c[np.argmax(w0 * w1 * (m0 - m1) ** 2)]


def largest_component(mask):
    lab = np.zeros(mask.shape, int)
    best, best_n, cur = 0, 0, 0
    h, w = mask.shape
    for sy, sx in zip(*np.nonzero(mask)):
        if lab[sy, sx]:
            continue
        cur += 1
        stack, n = [(sy, sx)], 0
        lab[sy, sx] = cur
        while stack:
            y, x = stack.pop()
            n += 1
            for ny, nx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not lab[ny, nx]:
                    lab[ny, nx] = cur
                    stack.append((ny, nx))
        if n > best_n:
            best, best_n = cur, n
    return lab == best


def photo_outline(path):
    im = np.asarray(Image.open(path).convert("RGB")).astype(float)
    yellow = (im[..., 0] + im[..., 1]) / 2 - im[..., 2]
    # Light blur so the threshold follows the margin, not the pixel noise.
    k = np.ones(5) / 5
    yellow = np.apply_along_axis(lambda r: np.convolve(r, k, "same"), 1, yellow)
    yellow = np.apply_along_axis(lambda r: np.convolve(r, k, "same"), 0, yellow)
    mask = largest_component(yellow > otsu(yellow.ravel()))
    # Fill holes: background is what touches the border.
    filled = ~largest_component(np.pad(~mask, 1))[1:-1, 1:-1]
    lines = contourpy.contour_generator(z=filled.astype(float)).lines(0.5)
    line = max(lines, key=len)
    pts = np.c_[line[:, 0], filled.shape[0] - line[:, 1]]  # y up
    base = int(np.argmin(pts[:, 1]))  # the claw is at the bottom of the photo
    return pts, base, float(filled.mean())


def read_obj(path):
    verts, groups, cur = [], defaultdict(list), None
    with open(path) as f:
        for line in f:
            if line.startswith("v "):
                verts.append([float(x) for x in line.split()[1:4]])
            elif line.startswith("g "):
                cur = line.split()[1]
            elif line.startswith("f "):
                idx = [int(t.split("/")[0]) for t in line.split()[1:]]
                for k in range(1, len(idx) - 1):  # fan-triangulate
                    groups[cur].append((idx[0], idx[k], idx[k + 1]))
    v = np.array(verts)
    return v, {g: np.array(f) - 1 for g, f in groups.items()}


def boundary_loops(faces):
    count = defaultdict(int)
    for a, b, c in faces:
        for e in ((a, b), (b, c), (c, a)):
            count[tuple(sorted(e))] += 1
    nxt = defaultdict(list)
    for (a, b), n in count.items():
        if n == 1:
            nxt[a].append(b)
            nxt[b].append(a)
    seen, loops = set(), []
    for s in nxt:
        if s in seen:
            continue
        loop, prev, cur = [s], None, s
        seen.add(s)
        while True:
            cand = [x for x in nxt[cur] if x != prev and (x not in seen or (x == s and len(loop) > 2))]
            if not cand:
                break
            prev, cur = cur, cand[0]
            if cur == s:
                break
            loop.append(cur)
            seen.add(cur)
        loops.append(loop)
    return loops


def lscm(v3, faces, pin):
    """Least-squares conformal map of a triangle mesh; pin = {vertex: (u, v)}."""
    n = len(v3)
    rows_r, rows_i = [], []
    for a, b, c in faces:
        p0, p1, p2 = v3[a], v3[b], v3[c]
        e1 = p1 - p0
        nrm = np.cross(e1, p2 - p0)
        area2 = np.linalg.norm(nrm)
        if area2 < 1e-12:
            continue
        ex = e1 / np.linalg.norm(e1)
        ey = np.cross(nrm / area2, ex)
        xy = [(0.0, 0.0), (e1 @ ex, e1 @ ey), ((p2 - p0) @ ex, (p2 - p0) @ ey)]
        s = 1 / np.sqrt(area2)
        w = [complex(xy[2][0] - xy[1][0], xy[2][1] - xy[1][1]),
             complex(xy[0][0] - xy[2][0], xy[0][1] - xy[2][1]),
             complex(xy[1][0] - xy[0][0], xy[1][1] - xy[0][1])]
        rows_r.append({k: wk.real * s for k, wk in zip((a, b, c), w)})
        rows_i.append({k: wk.imag * s for k, wk in zip((a, b, c), w)})
    m = len(rows_r)
    m1 = np.zeros((m, n))
    m2 = np.zeros((m, n))
    for t in range(m):
        for k, val in rows_r[t].items():
            m1[t, k] += val
        for k, val in rows_i[t].items():
            m2[t, k] += val
    a = np.block([[m1, -m2], [m2, m1]])
    free = [k for k in range(n) if k not in pin]
    cols = free + [k + n for k in free]
    pcols = list(pin) + [k + n for k in pin]
    pvals = np.array([pin[k][0] for k in pin] + [pin[k][1] for k in pin])
    rhs = -a[:, pcols] @ pvals
    af = a[:, cols]
    sol = np.linalg.solve(af.T @ af, af.T @ rhs)
    uv = np.zeros((n, 2))
    for k in pin:
        uv[k] = pin[k]
    uv[free, 0] = sol[: len(free)]
    uv[free, 1] = sol[len(free):]
    return uv


def tri_areas(p, faces):
    if p.shape[1] == 2:
        p = np.c_[p, np.zeros(len(p))]
    return 0.5 * np.linalg.norm(np.cross(p[faces[:, 1]] - p[faces[:, 0]], p[faces[:, 2]] - p[faces[:, 0]]), axis=1)


def ct_outlines(obj):
    v, groups = read_obj(obj)
    rcpt = v[np.unique(groups["rcpt_0"])]
    out = []
    names = sorted((g for g in groups if g.startswith("petF_")), key=lambda g: int(g.split("_")[1]))
    for g in names:
        f = groups[g]
        used = np.unique(f)
        local = {gv: i for i, gv in enumerate(used)}
        lf = np.vectorize(local.get)(f)
        p3 = v[used]
        loops = boundary_loops(lf)
        loop = max(loops, key=len)
        bl = np.array(loop)
        d = np.min(np.linalg.norm(p3[bl][:, None, :] - rcpt[None, ::7, :], axis=2), axis=1)
        base = int(np.argmin(d))
        tip = int(np.argmax(np.linalg.norm(p3[bl] - p3[bl[base]], axis=1)))
        length = float(np.linalg.norm(p3[bl[tip]] - p3[bl[base]]))
        uv = lscm(p3, lf, {bl[base]: (0.0, 0.0), bl[tip]: (0.0, length)})
        a3, a2 = tri_areas(p3, lf), tri_areas(uv, lf)
        ratio = a2 / np.maximum(a3, 1e-12)
        ratio = ratio / np.median(ratio)
        outline = uv[bl]
        out.append({
            "name": g, "source": "riken-ct-mesh", "outline": outline.tolist(), "base": base,
            "boundary_loops": len(loops), "faces": int(len(lf)),
            "area_mm2": float(a3.sum()),
            # Spread of the flattening's local scale (1 = isometric).
            "area_ratio_p10_p90": [float(np.percentile(ratio, 10)), float(np.percentile(ratio, 90))],
        })
        print(g, len(lf), "faces", len(loops), "loops", "area ratio p10-p90", out[-1]["area_ratio_p10_p90"], file=sys.stderr)
    return out


def main():
    d, dst = sys.argv[1], sys.argv[2]
    outlines = []
    for name in ("petal.bmp", "petal1.bmp"):
        pts, base, frac = photo_outline(f"{d}/{name}")
        outlines.append({"name": name, "source": "riken-photo", "outline": pts.tolist(), "base": base})
        print(name, len(pts), "points, petal covers", round(frac, 3), file=sys.stderr)
    outlines += ct_outlines(f"{d}/rosa.obj")
    json.dump({"outlines": outlines}, open(dst, "w"))


if __name__ == "__main__":
    main()
