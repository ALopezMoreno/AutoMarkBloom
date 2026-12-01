// "Four flowers" tab: four bundled bud-to-open runs playing side by side in a
// 2×2 grid, on one shared clock so they all open together. One renderer draws
// each cell in its own viewport; dragging any cell turns all four cameras.
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import { decodeAmb } from "./amb";
import { validate } from "./format";
import { FlowerMesh } from "./mesh";
import { PlantParts } from "./plant";
import { sepalPose, shellGeometry, stepAt } from "./stage";

export const GRID_SAMPLES = [
  { url: "samples/flower_11_0.amb.txt", seed: "11" },
  { url: "samples/flower_2027_0.amb.txt", seed: "2027" },
  { url: "samples/flower_42_0.amb.txt", seed: "42" },
  { url: "samples/flower_7_0.amb.txt", seed: "7" },
];

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

interface Cell {
  scene: THREE.Scene;
  camera: THREE.PerspectiveCamera;
  flower?: FlowerMesh;
  plant?: PlantParts;
  /** Bounding sphere of the open flower, for framing. */
  fit?: THREE.Sphere;
  label: HTMLElement;
}

let renderer: THREE.WebGLRenderer | null = null;
let cells: Cell[] = [];
let controls: OrbitControls;
/** Drives the shared view direction and zoom; each cell copies it around its own flower. */
const master = new THREE.PerspectiveCamera();
let on = false;
let playing = false;
/** Opening clock: -1 first bud stage, 0 closed bud, 1 fully open. */
let clock = -1;
const timer = new THREE.Clock();

export const gridOn = () => on;

const petalMat = new THREE.MeshPhysicalMaterial({
  vertexColors: true, roughness: 0.5, side: THREE.DoubleSide, sheen: 1, sheenRoughness: 0.4, sheenColor: new THREE.Color("#ffd7e4"),
});
const stemMat = new THREE.MeshStandardMaterial({ color: "#56853d", roughness: 0.7 });
const sepalMat = new THREE.MeshStandardMaterial({ color: "#4a7a36", roughness: 0.6, side: THREE.DoubleSide });
const coreMat = new THREE.MeshStandardMaterial({ color: "#e7c25a", roughness: 0.8 });

function init() {
  const host = $("grid");
  renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  renderer.setScissorTest(true);
  host.prepend(renderer.domElement);
  const env = new THREE.PMREMGenerator(renderer).fromScene(new RoomEnvironment(), 0.04).texture;
  cells = GRID_SAMPLES.map((s, i) => {
    const scene = new THREE.Scene();
    scene.environment = env;
    scene.environmentIntensity = 0.6;
    const sun = new THREE.DirectionalLight(0xfff4ea, 2.2);
    sun.position.set(3, 6, 4);
    scene.add(sun, new THREE.HemisphereLight(0xfff6f0, 0x6b5a60, 0.6));
    const label = $(`gridLabel${i}`);
    label.textContent = `Seed ${s.seed} · loading…`;
    return { scene, camera: new THREE.PerspectiveCamera(30, 1, 0.05, 200), label };
  });
  master.position.set(0.62, 0.55, 0.75).normalize().multiplyScalar(10);
  controls = new OrbitControls(master, renderer.domElement);
  controls.target.set(0, 0, 0);
  controls.enableDamping = true;
  controls.enablePan = false;
  new ResizeObserver(resize).observe(host);
  resize();
  GRID_SAMPLES.forEach((s, i) => load(i, s.url));
  renderer.setAnimationLoop(render);
}

async function load(i: number, url: string) {
  const cell = cells[i];
  try {
    const r = await fetch(url);
    if (!r.ok) throw new Error(`${r.status} ${r.statusText}`);
    const doc = validate(await decodeAmb(new Uint8Array(await r.arrayBuffer())));
    const fm = new FlowerMesh(doc, petalMat);
    fm.setTime(fm.frameCount - 1);
    cell.fit = fm.geometry.boundingSphere!.clone();
    const core = new THREE.Mesh(shellGeometry(doc, doc.shells.core * 0.97, 48, 32), coreMat);
    const plant = new PlantParts(doc.shells, `${doc.seed}/${doc.flower_index ?? 0}`, { stem: stemMat, sepal: sepalMat });
    cell.scene.add(fm.mesh, core, plant.group);
    Object.assign(cell, { flower: fm, plant });
    cell.label.textContent = `Seed ${doc.seed} · ${doc.petals.length} petals in ${new Set(doc.petals.map((p) => p.layer)).size} layers`;
    setClock(clock);
  } catch (e) {
    cell.label.textContent = `Seed ${GRID_SAMPLES[i].seed}: ${String((e as Error).message ?? e)}`;
  }
}

function setClock(t: number) {
  clock = Math.min(1, Math.max(-1, t));
  for (const c of cells) {
    if (!c.flower) continue;
    const step = stepAt(c.flower.doc, clock);
    c.flower.setTime(step);
    const { wrap, open } = sepalPose(c.flower, step);
    c.plant?.update(wrap, open, 0);
  }
  $<HTMLInputElement>("gridTime").value = String((clock + 1) / 2);
  $("gridFrame").textContent = clock <= 0 ? `bud t=${clock.toFixed(2)}` : `open t=${clock.toFixed(2)}`;
}

/** 2×2 cells, or 1×4 / 4×1 when the space is very wide or tall. */
function layout(w: number, h: number): [number, number] {
  const r = w / h;
  return r > 2.6 ? [4, 1] : r < 0.4 ? [1, 4] : [2, 2];
}

function resize() {
  if (!renderer) return;
  const host = $("grid");
  const w = host.clientWidth, h = host.clientHeight;
  renderer.setSize(w, h);
  const [cols, rows] = layout(w, h);
  cells.forEach((c, i) => {
    const cw = w / cols, ch = h / rows;
    const x = (i % cols) * cw, y = Math.floor(i / cols) * ch;
    Object.assign(c.label.style, { left: `${x + 10}px`, top: `${y + 8}px`, maxWidth: `${cw - 20}px` });
    c.camera.aspect = cw / ch;
    c.camera.updateProjectionMatrix();
    c.camera.userData.rect = [x, h - y - ch, cw, ch];
  });
}

function render() {
  if (!on || !renderer) return;
  const dt = timer.getDelta();
  if (playing) {
    // Same pace as the single view: the speed menu counts steps, and a run has about 36.
    setClock(clock + (dt * Number($<HTMLSelectElement>("gridSpeed").value) * 2) / 36);
    if (clock >= 1) stop();
  }
  controls.update();
  const dir = master.position.clone().sub(controls.target);
  const zoom = dir.length() / 10;
  dir.normalize();
  for (const c of cells) {
    const [x, y, w, h] = c.camera.userData.rect as number[];
    if (c.fit) {
      const halfV = THREE.MathUtils.degToRad(c.camera.fov / 2);
      const halfH = Math.atan(Math.tan(halfV) * c.camera.aspect);
      const dist = (c.fit.radius / Math.sin(Math.min(halfV, halfH))) * 1.1 * zoom;
      c.camera.position.copy(c.fit.center).addScaledVector(dir, dist);
      c.camera.near = dist / 100;
      c.camera.far = dist * 10;
      c.camera.updateProjectionMatrix();
      c.camera.lookAt(c.fit.center);
    }
    renderer.setViewport(x, y, w, h);
    renderer.setScissor(x, y, w, h);
    renderer.render(c.scene, c.camera);
  }
}

function stop() {
  playing = false;
  $("gridPlay").textContent = "Play";
}

export function setGrid(v: boolean) {
  on = v;
  document.body.classList.toggle("grid", v);
  $("grid").hidden = !v;
  $("single").hidden = v;
  $("gridCtl").hidden = !v;
  $("tabOne").setAttribute("aria-selected", String(!v));
  $("tabGrid").setAttribute("aria-selected", String(v));
  if (!v) return stop();
  if (!renderer) init();
  else resize();
  timer.getDelta();
}

$("gridPlay").addEventListener("click", () => {
  if (!playing && clock >= 1) setClock(-1);
  playing = !playing;
  $("gridPlay").textContent = playing ? "Pause" : "Play";
});
$("gridTime").addEventListener("input", (e) => {
  stop();
  setClock(Number((e.target as HTMLInputElement).value) * 2 - 1);
});
$("gridBud").addEventListener("click", () => { stop(); setClock(0); });

// Hooks for headless checks.
(window as any).automarkGrid = { setGrid, setClock, get loaded() { return cells.filter((c) => c.flower).length; } };
