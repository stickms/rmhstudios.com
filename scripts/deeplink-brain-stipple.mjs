/**
 * Build RMH Deeplink's engraved brain (public/deeplink/brain-stipple.bin) from a glTF brain mesh.
 *
 *   node scripts/deeplink-brain-stipple.mjs <brain.glb> [count]
 *
 * The source is the brain model the June 2026 RMHlink page used: `public/models/brain.glb`, added in 6d33242c77 and
 * removed in 67f260367d (`git show 6d33242c77:public/models/brain.glb > /tmp/brain.glb`). It is Draco-compressed, so the
 * decoder that three.js ships (`three/examples/jsm/libs/draco/draco_decoder.js`) reads it here, once, offline: the site
 * never loads a Draco decoder or the 1 MB mesh. What it loads is a stipple: `count` points sampled area-weighted from
 * the triangles (the way an engraver stipples a surface), each with its surface normal, centred and scaled to fit a
 * unit sphere.
 *
 * The glTF node turns the mesh -90 degrees about x; that is applied here, so +y is up and -z is the front.
 *
 * Each point also carries a region index (the order of `REGIONS` below, matching `components/deeplink/data/regions.ts`)
 * from the same coarse box rules the June 2026 page used. They mark regions approximately, for orientation; they are not
 * an anatomical parcellation, and the page says so.
 *
 * Format (little-endian): `u32 count`, then `count` x (`i16 x, y, z`) in units of 1/32767, then `count` x (`i8 nx,
 * ny, nz`) in units of 1/127, then `count` x `u8 region`: ten bytes a point.
 */
/* eslint-disable no-console -- CLI generator: stdout reports what it wrote */
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import vm from 'node:vm';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const [, , glbPath, countArg] = process.argv;
if (!glbPath) {
  console.error('usage: node scripts/deeplink-brain-stipple.mjs <brain.glb> [count]');
  process.exit(1);
}
const COUNT = Number(countArg ?? 40000);

const glb = readFileSync(glbPath);
const jsonLen = glb.readUInt32LE(12);
const gltf = JSON.parse(glb.subarray(20, 20 + jsonLen).toString('utf8'));
const binStart = 20 + jsonLen + 8;
const bin = glb.subarray(binStart, binStart + glb.readUInt32LE(20 + jsonLen));

const prim = gltf.meshes[0].primitives[0];
const draco = prim.extensions?.KHR_draco_mesh_compression;
if (!draco) throw new Error('expected a KHR_draco_mesh_compression primitive');
const view = gltf.bufferViews[draco.bufferView];
const compressed = bin.subarray(view.byteOffset ?? 0, (view.byteOffset ?? 0) + view.byteLength);

const require = createRequire(import.meta.url);
const decoderSrc = readFileSync(require.resolve('three/examples/jsm/libs/draco/draco_decoder.js'), 'utf8');
const sandbox = { module: {}, exports: {}, console };
vm.runInNewContext(`${decoderSrc}\nthis.DracoDecoderModule = DracoDecoderModule;`, sandbox);
const D = await new Promise((resolve) => {
  sandbox.DracoDecoderModule({ onModuleLoaded: resolve });
});

const buffer = new D.DecoderBuffer();
buffer.Init(new Int8Array(compressed.buffer, compressed.byteOffset, compressed.byteLength), compressed.byteLength);
const decoder = new D.Decoder();
const mesh = new D.Mesh();
const status = decoder.DecodeBufferToMesh(buffer, mesh);
if (!status.ok()) throw new Error(`draco: ${status.error_msg()}`);

const nv = mesh.num_points();
const nf = mesh.num_faces();
const posAttr = decoder.GetAttributeByUniqueId(mesh, draco.attributes.POSITION);
const posArr = new D.DracoFloat32Array();
decoder.GetAttributeFloatForAllPoints(mesh, posAttr, posArr);
const P = new Float32Array(nv * 3);
for (let i = 0; i < nv * 3; i++) P[i] = posArr.GetValue(i);
const faceArr = new D.DracoInt32Array();
const F = new Uint32Array(nf * 3);
for (let f = 0; f < nf; f++) {
  decoder.GetFaceFromMesh(mesh, f, faceArr);
  F[f * 3] = faceArr.GetValue(0);
  F[f * 3 + 1] = faceArr.GetValue(1);
  F[f * 3 + 2] = faceArr.GetValue(2);
}

// Centre on the bounding box and scale into the unit sphere.
const min = [Infinity, Infinity, Infinity];
const max = [-Infinity, -Infinity, -Infinity];
for (let i = 0; i < nv; i++) {
  for (let k = 0; k < 3; k++) {
    min[k] = Math.min(min[k], P[i * 3 + k]);
    max[k] = Math.max(max[k], P[i * 3 + k]);
  }
}
const cx = (min[0] + max[0]) / 2;
const cy = (min[1] + max[1]) / 2;
const cz = (min[2] + max[2]) / 2;
let r = 0;
for (let i = 0; i < nv; i++) r = Math.max(r, Math.hypot(P[i * 3] - cx, P[i * 3 + 1] - cy, P[i * 3 + 2] - cz));

// Area-weighted triangle sampling with a fixed-seed generator (mulberry32), so the file is reproducible.
let seed = 0x9e3779b9;
const rand = () => {
  seed = (seed + 0x6d2b79f5) | 0;
  let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
const cum = new Float64Array(nf);
const N = new Float32Array(nf * 3);
let total = 0;
for (let f = 0; f < nf; f++) {
  const a = F[f * 3] * 3;
  const b = F[f * 3 + 1] * 3;
  const c = F[f * 3 + 2] * 3;
  const ux = P[b] - P[a], uy = P[b + 1] - P[a + 1], uz = P[b + 2] - P[a + 2];
  const vx = P[c] - P[a], vy = P[c + 1] - P[a + 1], vz = P[c + 2] - P[a + 2];
  const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
  const len = Math.hypot(nx, ny, nz) || 1;
  N[f * 3] = nx / len;
  N[f * 3 + 1] = ny / len;
  N[f * 3 + 2] = nz / len;
  total += len / 2;
  cum[f] = total;
}
// The June 2026 page's region rules, in its units (the longest extent scaled to 3.35); front is -z, top is +y.
const REGIONS = ['prefrontal', 'motor', 'somatosensory', 'visual', 'temporal', 'hippocampus', 'thalamus', 'cerebellum'];
const longest = Math.max(max[0] - min[0], max[1] - min[1], max[2] - min[2]) / r;
const OLD_SCALE = 3.35 / longest;
function regionOf(x, y, z) {
  let id = 'temporal';
  if (z > 0.52 && y < -0.05) id = 'cerebellum';
  else if (z > 0.82) id = 'visual';
  else if (z < -0.88) id = 'prefrontal';
  else if (y > 0.6 && z < 0.08) id = 'motor';
  else if (y > 0.6) id = 'somatosensory';
  else if (Math.abs(x) < 0.52 && y > -0.08 && y < 0.58 && Math.abs(z) < 0.42) id = 'thalamus';
  else if (y < -0.12 && Math.abs(x) < 0.72 && z > -0.55) id = 'hippocampus';
  return REGIONS.indexOf(id);
}

const out = Buffer.alloc(4 + COUNT * 10);
const NORMALS = 4 + COUNT * 6;
const REGION_AT = 4 + COUNT * 9;
out.writeUInt32LE(COUNT, 0);
const q = (v) => Math.max(-32767, Math.min(32767, Math.round(v * 32767)));
for (let i = 0; i < COUNT; i++) {
  const pick = rand() * total;
  let lo = 0;
  let hi = nf - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (cum[mid] < pick) lo = mid + 1;
    else hi = mid;
  }
  const f = lo;
  let u = rand();
  let v = rand();
  if (u + v > 1) {
    u = 1 - u;
    v = 1 - v;
  }
  const a = F[f * 3] * 3;
  const b = F[f * 3 + 1] * 3;
  const c = F[f * 3 + 2] * 3;
  // Mesh space, centred and scaled, then the node's -90 degree turn about x: (x, y, z) -> (x, z, -y).
  const mx = (P[a] + u * (P[b] - P[a]) + v * (P[c] - P[a]) - cx) / r;
  const my = (P[a + 1] + u * (P[b + 1] - P[a + 1]) + v * (P[c + 1] - P[a + 1]) - cy) / r;
  const mz = (P[a + 2] + u * (P[b + 2] - P[a + 2]) + v * (P[c + 2] - P[a + 2]) - cz) / r;
  const [x, y, z] = [mx, mz, -my];
  const o = 4 + i * 6;
  out.writeInt16LE(q(x), o);
  out.writeInt16LE(q(y), o + 2);
  out.writeInt16LE(q(z), o + 4);
  const q8 = (v) => Math.max(-127, Math.min(127, Math.round(v * 127)));
  out.writeInt8(q8(N[f * 3]), NORMALS + i * 3);
  out.writeInt8(q8(N[f * 3 + 2]), NORMALS + i * 3 + 1);
  out.writeInt8(q8(-N[f * 3 + 1]), NORMALS + i * 3 + 2);
  out.writeUInt8(regionOf(x * OLD_SCALE, y * OLD_SCALE, z * OLD_SCALE), REGION_AT + i);
}
const dest = join(ROOT, 'public/deeplink/brain-stipple.bin');
mkdirSync(dirname(dest), { recursive: true });
writeFileSync(dest, out);
const counts = REGIONS.map((_, k) => out.subarray(REGION_AT).filter((b) => b === k).length);
console.log(REGIONS.map((name, k) => `${name} ${counts[k]}`).join(', '));
console.log(`${nv} vertices, ${nf} faces -> ${COUNT} stipple points, ${out.length} bytes, ${dest}`);
console.log(
  `extent / radius: x ${((max[0] - min[0]) / r).toFixed(3)} y ${((max[1] - min[1]) / r).toFixed(3)} z ${((max[2] - min[2]) / r).toFixed(3)}`,
);
