"""Measure a side-view time-lapse of a flower opening, the same way
`core/src/measure.rs` measures a generated flower.

    python3 video_measure.py measure CLIP OUTDIR [--n 60] [--start S] [--end S] [--roi x,y,w,h]
    python3 video_measure.py render FLOWER.json OUTDIR      # silhouettes of a generated flower, for a self-test

`measure` writes, into OUTDIR:
  measurements.json  per-frame series and scalars (keys match measure.rs)
  contact.png        sampled frames with the mask outline and measured points drawn on
  curves.png         the series against video time

Per frame it finds the flower silhouette (pixels far in colour from the
background sampled at the image border, largest blob, stem and vase cut off
below the flower), then:
  side_width, side_height  silhouette extent, in units of the first frame's width
  side_aspect              height / width
  silhouette_angle         from the bottom of the flower on its axis to the leftmost
                           and rightmost silhouette points, angle from straight up,
                           mean of both sides (radians), as measure::silhouette_angle
  cut                      True where the frame differs sharply from the previous
                           one (an edit), so timing is not trusted across it

Video time is not flower time (clips are sped up by unknown amounts), so the
comparison uses normalised time from `progress` of silhouette_angle; see compare.py.
"""
import argparse, json, math, os, subprocess, sys, tempfile

import cv2
import numpy as np


def probe(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
                          "stream=width,height,r_frame_rate:format=duration", "-of", "json", path],
                         capture_output=True, text=True, check=True).stdout
    d = json.loads(out)
    s = d["streams"][0]
    num, den = s["r_frame_rate"].split("/")
    return int(s["width"]), int(s["height"]), float(d["format"]["duration"]), float(num) / float(den)


def sample_frames(path, n, start, end):
    """n frames evenly spaced in [start, end) seconds, as (time, BGR image)."""
    w, h, dur, _ = probe(path)
    end = dur if end is None else min(end, dur)
    times = [start + (end - start) * (i + 0.5) / n for i in range(n)]
    frames = []
    with tempfile.TemporaryDirectory() as tmp:
        for i, t in enumerate(times):
            f = os.path.join(tmp, f"{i:04d}.png")
            subprocess.run(["ffmpeg", "-v", "error", "-ss", f"{t:.3f}", "-i", path, "-frames:v", "1", "-y", f], check=True)
            img = cv2.imread(f)
            if img is not None:
                frames.append((t, img))
    return frames


def mask_flower(img, seed=None, not_green=True, hue=None):
    """Foreground mask of the flower, stem cut off. Returns (mask, flower_rows) or (None, None).

    Foreground is colour far from the background sampled at the image border.
    With `not_green`, green pixels (leaves, stems) never count, which separates
    a flower from foliage. With `seed` (x, y in pixels), the blob containing or
    nearest to it is the flower; otherwise the largest blob."""
    h, w = img.shape[:2]
    lab = cv2.cvtColor(cv2.GaussianBlur(img, (5, 5), 0), cv2.COLOR_BGR2LAB).astype(np.float32)
    b = max(2, int(0.04 * min(h, w)))
    border = np.concatenate([lab[:b].reshape(-1, 3), lab[-b:].reshape(-1, 3), lab[:, :b].reshape(-1, 3), lab[:, -b:].reshape(-1, 3)])
    bg = np.median(border, axis=0)
    dist = np.linalg.norm(lab - bg, axis=2)
    d8 = np.clip(dist * (255.0 / max(dist.max(), 1e-6)), 0, 255).astype(np.uint8)
    thr, m = cv2.threshold(d8, 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)
    if hue is not None:
        # Petal colour instead of background distance, for strongly coloured
        # flowers on a background that changes (light drifts, foliage behind).
        hsv = cv2.cvtColor(cv2.GaussianBlur(img, (5, 5), 0), cv2.COLOR_BGR2HSV)
        lo, hi = hue
        hh = hsv[..., 0]
        inside = (hh >= lo) & (hh <= hi) if lo <= hi else (hh >= lo) | (hh <= hi)
        m = ((inside & (hsv[..., 1] >= 60) & (hsv[..., 2] >= 50)) * 255).astype(np.uint8)
    if not_green:
        hsv = cv2.cvtColor(img, cv2.COLOR_BGR2HSV)
        green = (hsv[..., 0] >= 30) & (hsv[..., 0] <= 90) & (hsv[..., 1] >= 60)
        m[green] = 0
    m = cv2.morphologyEx(m, cv2.MORPH_OPEN, np.ones((3, 3), np.uint8))
    m = cv2.morphologyEx(m, cv2.MORPH_CLOSE, np.ones((7, 7), np.uint8))
    n, lbl, stats, _ = cv2.connectedComponentsWithStats(m)
    if n < 2:
        return None, None
    if seed is None:
        k = 1 + int(np.argmax(stats[1:, cv2.CC_STAT_AREA]))
    else:
        sx, sy = int(np.clip(seed[0], 0, w - 1)), int(np.clip(seed[1], 0, h - 1))
        k = int(lbl[sy, sx])
        if k == 0:  # seed on background: the blob nearest to it, among sizeable ones
            big = [i for i in range(1, n) if stats[i, cv2.CC_STAT_AREA] >= 0.002 * h * w] or list(range(1, n))
            ys, xs = np.nonzero(np.isin(lbl, big))
            j = int(np.argmin((xs - sx) ** 2 + (ys - sy) ** 2))
            k = int(lbl[ys[j], xs[j]])
    m = (lbl == k).astype(np.uint8)
    # Fill holes so dark petal shadows inside the flower count as flower.
    cnts, _ = cv2.findContours(m, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
    m = np.zeros_like(m)
    cv2.drawContours(m, cnts, -1, 1, thickness=-1)
    rows = m.sum(axis=1)
    if rows.max() == 0:
        return None, None
    # Stem and vase: from the bottom, drop rows narrower than a quarter of the widest row.
    wide = np.nonzero(rows >= 0.25 * rows.max())[0]
    top, bottom = wide[0], wide[-1]
    m[bottom + 1:] = 0
    return m, (top, bottom)


def measure_mask(m, rows):
    top, bottom = rows
    ys, xs = np.nonzero(m)
    x0, x1 = xs.min(), xs.max()
    xc = 0.5 * (x0 + x1)
    yl = ys[xs == x0].mean()
    yr = ys[xs == x1].mean()
    # Image y grows downward; heights are measured up from the flower's bottom row.
    al = math.atan2(xc - x0, bottom - yl)
    ar = math.atan2(x1 - xc, bottom - yr)
    return {"width": float(x1 - x0), "height": float(bottom - top), "angle": 0.5 * (al + ar),
            "points": [(float(xc), float(bottom)), (float(x0), float(yl)), (float(x1), float(yr))]}


def measure(args):
    os.makedirs(args.outdir, exist_ok=True)
    w, h, dur, fps = probe(args.clip)
    frames = sample_frames(args.clip, args.n, args.start, args.end)
    roi = [int(v) for v in args.roi.split(",")] if args.roi else None
    rec, thumbs, prev = [], [], None
    seed = None
    last_area = None
    run = 0
    hue = tuple(int(v) for v in args.hue.split(",")) if args.hue else None
    for t, img in frames:
        if roi:
            x, y, rw, rh = roi
            img = img[y:y + rh, x:x + rw]
        small = cv2.resize(img, (64, 64)).astype(np.float32)
        diff = None if prev is None else float(np.abs(small - prev).mean())
        prev = small
        if seed is None:
            fx, fy = (float(v) for v in args.seed.split(","))
            seed = (fx * img.shape[1], fy * img.shape[0])
        m, rows = mask_flower(img, seed, not args.keep_green, hue)
        # A mask that suddenly grows by more than half has swallowed something
        # touching the flower (a table edge, a neighbour): skip that frame.
        # After three skips in a row the growth is taken as real (fast opening).
        if m is not None and last_area and m.sum() > 1.5 * last_area and run < 3:
            m, rows = None, None
            r_skip = True
            run += 1
        else:
            r_skip = False
            run = 0
        if m is not None:
            last_area = float(m.sum())
        if m is not None:  # follow the flower: next frame's seed is this mask's centre
            ys_, xs_ = np.nonzero(m)
            seed = (float(xs_.mean()), float(ys_.mean()))
        r = {"t_video": t, "diff": diff, "skipped": r_skip}
        vis = img.copy()
        if m is not None:
            mm = measure_mask(m, rows)
            r.update(width_px=mm["width"], height_px=mm["height"], silhouette_angle=mm["angle"])
            cnts, _ = cv2.findContours(m, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
            cv2.drawContours(vis, cnts, -1, (0, 255, 255), max(1, img.shape[1] // 300))
            base, l, rr = [tuple(int(v) for v in p) for p in mm["points"]]
            for p in (l, rr):
                cv2.line(vis, base, p, (255, 0, 255), max(1, img.shape[1] // 250))
        rec.append(r)
        thumbs.append(vis)
    # Edits: a frame-to-frame change far above the clip's typical change.
    diffs = np.array([r["diff"] for r in rec[1:] if r["diff"] is not None])
    med = float(np.median(diffs)) if len(diffs) else 0.0
    for r in rec:
        r["cut"] = bool(r["diff"] is not None and med > 0 and r["diff"] > 6 * med and r["diff"] > 8)
    # A frame whose width jumps away from its neighbours' (median of 3 either
    # side) by over 20% has a mask that swallowed something: drop it.
    meas = [r for r in rec if "width_px" in r]
    for i, r in enumerate(meas):
        nb = [q["width_px"] for q in meas[max(0, i - 3):i] + meas[i + 1:i + 4]]
        if nb and abs(r["width_px"] / float(np.median(nb)) - 1) > 0.2:
            r["skipped"] = True
    ok = [r for r in meas if not r.get("skipped")]
    w0 = ok[0]["width_px"] if ok else float("nan")
    series = {"t_video": [r["t_video"] for r in ok],
              "side_width": [r["width_px"] / w0 for r in ok],
              "side_height": [r["height_px"] / w0 for r in ok],
              "side_aspect": [r["height_px"] / r["width_px"] for r in ok],
              "silhouette_angle": [r["silhouette_angle"] for r in ok]}
    scalars = {"open_diameter_side": series["side_width"][-1] if ok else None,
               "open_aspect": series["side_aspect"][-1] if ok else None,
               "frames_measured": len(ok), "frames_sampled": len(rec),
               "frames_skipped_jump": sum(1 for r in rec if r.get("skipped")),
               "cuts": [r["t_video"] for r in rec if r["cut"]]}
    doc = {"clip": os.path.basename(args.clip), "video": {"width": w, "height": h, "duration_s": dur, "fps": fps},
           "roi": roi, "series": series, "scalars": scalars}
    json.dump(doc, open(os.path.join(args.outdir, "measurements.json"), "w"), indent=1)
    contact_sheet(thumbs, [r["t_video"] for r in rec], [r["cut"] for r in rec], os.path.join(args.outdir, "contact.png"), skipped=[r["skipped"] for r in rec])
    plot_curves(series, scalars["cuts"], os.path.join(args.outdir, "curves.png"), doc["clip"])
    print(json.dumps(scalars))


def contact_sheet(imgs, times, cuts, path, cols=6, width=1500, skipped=None):
    if not imgs:
        return
    every = max(1, len(imgs) // 24)
    sel = list(range(0, len(imgs), every))[:24]
    tw = width // cols
    th = int(tw * imgs[0].shape[0] / imgs[0].shape[1])
    rows = (len(sel) + cols - 1) // cols
    sheet = np.full((rows * (th + 22), cols * tw, 3), 245, np.uint8)
    for k, i in enumerate(sel):
        r, c = divmod(k, cols)
        im = cv2.resize(imgs[i], (tw, th), interpolation=cv2.INTER_AREA)
        y = r * (th + 22)
        sheet[y:y + th, c * tw:(c + 1) * tw] = im
        label = f"{times[i]:.1f}s" + ("  CUT" if cuts[i] else "") + ("  skipped" if skipped and skipped[i] else "")
        cv2.putText(sheet, label, (c * tw + 4, y + th + 16), cv2.FONT_HERSHEY_SIMPLEX, 0.45, (40, 40, 40), 1, cv2.LINE_AA)
    cv2.imwrite(path, sheet)


def plot_curves(series, cuts, path, title):
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    fig, ax = plt.subplots(1, 3, figsize=(12, 3.2))
    t = series["t_video"]
    for a, k, lab in zip(ax, ["silhouette_angle", "side_width", "side_aspect"], ["outline angle (deg)", "width / first width", "height / width"]):
        y = np.degrees(series[k]) if k == "silhouette_angle" else series[k]
        a.plot(t, y, "-o", ms=2)
        for c in cuts:
            a.axvline(c, color="r", lw=0.8)
        a.set_xlabel("video time (s)")
        a.set_title(lab, fontsize=10)
    fig.suptitle(title, fontsize=9)
    fig.tight_layout()
    fig.savefig(path, dpi=110)


def render(args):
    """Side-view silhouettes (camera along +y) of every frame of a generated flower,
    as an mp4, to check that `measure` recovers measure.rs's numbers."""
    d = json.load(open(args.flower))
    nu, nv = d["grid"]["nu"], d["grid"]["nv"]
    frames = [f for f in d["frames"] if f["stage"] == "open" or f["t"] == 0.0]
    pts_all = [np.array(p["mid"]).reshape(-1, 3) for f in frames for p in f["petals"]]
    allp = np.concatenate(pts_all)
    lo, hi = allp[:, [0, 2]].min(axis=0), allp[:, [0, 2]].max(axis=0)
    size, pad = 720, 40
    s = (size - 2 * pad) / (hi - lo).max()
    os.makedirs(args.outdir, exist_ok=True)
    for k, f in enumerate(frames):
        img = np.full((size, size, 3), 25, np.uint8)
        for p in f["petals"]:
            q = np.array(p["mid"]).reshape(nu, nv, 3)
            px = ((q[..., 0] - lo[0]) * s + pad)
            py = (size - pad - (q[..., 2] - lo[1]) * s)
            for i in range(nu - 1):
                for j in range(nv - 1):
                    quad = np.array([[px[i, j], py[i, j]], [px[i + 1, j], py[i + 1, j]], [px[i + 1, j + 1], py[i + 1, j + 1]], [px[i, j + 1], py[i, j + 1]]], np.int32)
                    cv2.fillConvexPoly(img, quad, (190, 170, 235))
        cv2.imwrite(os.path.join(args.outdir, f"f{k:03d}.png"), img)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-framerate", "8", "-i", os.path.join(args.outdir, "f%03d.png"),
                    "-pix_fmt", "yuv420p", os.path.join(args.outdir, "render.mp4")], check=True)
    print(os.path.join(args.outdir, "render.mp4"), len(frames), "frames")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    m = sub.add_parser("measure")
    m.add_argument("clip")
    m.add_argument("outdir")
    m.add_argument("--n", type=int, default=60)
    m.add_argument("--start", type=float, default=0.0)
    m.add_argument("--end", type=float, default=None)
    m.add_argument("--roi", default=None)
    m.add_argument("--seed", default="0.5,0.5", help="where the flower is in the first frame, as fractions of width,height")
    m.add_argument("--hue", default=None, help="mask by petal hue lo,hi (OpenCV 0-179, wraps if lo > hi), e.g. 140,10 for pink")
    m.add_argument("--keep-green", action="store_true", help="count green pixels as flower (for green flowers)")
    r = sub.add_parser("render")
    r.add_argument("flower")
    r.add_argument("outdir")
    a = ap.parse_args()
    {"measure": measure, "render": render}[a.cmd](a)
