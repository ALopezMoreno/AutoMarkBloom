// Pieces shared by the single-flower view and the four-flower grid: the core
// and shell meshes, how the sepals sit at a given time, and mapping the
// opening clock (t) to a document's steps.
import * as THREE from "three";
import type { FlowerDoc } from "./format";
import type { FlowerMesh } from "./mesh";
import { shapeFactor } from "./shape";

/** A shell of scaled radius `a` in three.js coordinates (y up). */
export function shellGeometry(doc: FlowerDoc, a: number, w: number, h: number): THREE.BufferGeometry {
  const geo = new THREE.SphereGeometry(1, w, h);
  const pos = geo.getAttribute("position") as THREE.BufferAttribute;
  for (let i = 0; i < pos.count; i++) {
    const x = pos.getX(i), y = pos.getY(i), z = pos.getZ(i);
    const r = a * shapeFactor(doc.shells, y);
    pos.setXYZ(i, r * x, r * y * doc.shells.aspect, r * z);
  }
  geo.computeVertexNormals();
  return geo;
}

/** Sepal envelope radius and peel-back (0 closed, 1 open, eased) at `time` in steps. */
export function sepalPose(fm: FlowerMesh, time: number): { wrap: number; open: number } {
  const r = fm.envelope(time);
  // Sepals peel back over the first part of the opening.
  const t = fm.doc.frames[Math.round(time)]?.t ?? 0;
  const open = Math.min(1, Math.max(0, t / 0.4));
  // Sepals wrap whatever the petals reach, which can be a little past the nominal envelope;
  // they stay at the closed bud's size once the flower starts opening.
  const firstOpen = fm.doc.frames.findIndex((f) => f.t > 0);
  const closedAt = firstOpen > 0 ? Math.min(time, firstOpen - 1) : time;
  return { wrap: Math.max(r, fm.outerRadius(closedAt) * 0.99), open: open * open * (3 - 2 * open) };
}

/** Fractional step at which the document reaches opening clock `t` (-1 first bud stage, 0 closed bud, 1 open). */
export function stepAt(doc: FlowerDoc, t: number): number {
  const fr = doc.frames;
  if (t <= fr[0].t) return 0;
  for (let i = 1; i < fr.length; i++) {
    if (t <= fr[i].t) {
      const span = fr[i].t - fr[i - 1].t;
      return span > 0 ? i - 1 + (t - fr[i - 1].t) / span : i;
    }
  }
  return fr.length - 1;
}
