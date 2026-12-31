// Writes tests/trig.txt: Math.sin and Math.cos under Node, for tests/trig.rs.
//   node web-rs/crates/source-formats/tests/record-trig.mjs
import { writeFileSync } from 'node:fs';

const view = new DataView(new ArrayBuffer(8));
const hex = (x) => {
  view.setFloat64(0, x);
  return view.getBigUint64(0).toString(16).padStart(16, '0');
};

// The same arguments as tests/trig.rs makes.
let state = 0x2545f491;
const next = () => {
  state ^= state << 13;
  state >>>= 0;
  state ^= state >>> 17;
  state ^= state << 5;
  state >>>= 0;
  return state;
};
const argument = (kind) => {
  const unit = next() / 4294967296;
  if (kind === 0) return (unit - 0.5) * 7; // near the first quadrants
  if (kind === 1) return (unit - 0.5) * 1440 * (Math.PI / 180); // game angles
  if (kind === 2) return (unit - 0.5) * 2e6; // the medium reduction
  if (kind === 3) return Math.round((unit - 0.5) * 4000) * (Math.PI / 2); // near multiples of π/2
  if (kind === 4) return (unit - 0.5) * 2e-7; // tiny
  // Any exponent, any mantissa.
  const hi = next();
  view.setUint32(0, hi);
  view.setUint32(4, next());
  const x = view.getFloat64(0);
  return Number.isFinite(x) ? x : unit;
};

const COUNT = 200_000;
const KEPT = 3000;
const lines = [];
let hash = 0xcbf29ce484222325n;
const mix = (h) => {
  hash = ((hash ^ BigInt(`0x${h}`)) * 0x100000001b3n) & 0xffffffffffffffffn;
};
for (let i = 0; i < COUNT; i++) {
  const x = argument(i % 6);
  const s = hex(Math.sin(x));
  const c = hex(Math.cos(x));
  mix(s);
  mix(c);
  if (i < KEPT) lines.push(`${hex(x)} ${s} ${c}`);
}
lines.push(`hash ${COUNT} ${hash.toString(16)}`);
writeFileSync(new URL('./trig.txt', import.meta.url), `${lines.join('\n')}\n`);
