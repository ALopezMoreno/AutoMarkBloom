// Runs a wasm32-wasip1 binary under Node's built-in WASI, so CI needs no extra runtime.
// Usage: node scripts/run-wasi.mjs path/to/program.wasm [args...]
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";
import { argv, exit } from "node:process";

const [path, ...args] = argv.slice(2);
const wasi = new WASI({ version: "preview1", args: [path, ...args], env: {}, returnOnExit: true });
const module = await WebAssembly.compile(await readFile(path));
const imports = wasi.getImportObject();
// Call fd_write through a JS wrapper. Called directly, V8 takes Node's fast
// API path, and when uvwasi's allocation there triggers a garbage collection
// Node segfaults (seen on Node 22 when one shard writes after two flowers).
const fdWrite = imports.wasi_snapshot_preview1.fd_write;
imports.wasi_snapshot_preview1.fd_write = (...a) => fdWrite(...a);
const instance = await WebAssembly.instantiate(module, imports);
exit(wasi.start(instance));
