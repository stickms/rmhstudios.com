/**
 * The connectome as the engine holds it: CSR rows (one per presynaptic neuron), each edge a target index and a
 * synapse count, one sign per presynaptic neuron, and per-neuron class, neuropil and front-view position bytes.
 * `decodeGraph` reads the file written by scripts/adaptive-intelligence/build-fly-connectome.py (layout in that
 * script's header); `graphFromEdges` builds the same structure from a list, for tests and small examples.
 */

export interface FlyGraph {
  n: number;
  /** offsets[i] .. offsets[i + 1] are neuron i's outgoing edges */
  offsets: Uint32Array;
  targets: Uint32Array;
  /** synapses per edge (unsigned; the sign is the presynaptic neuron's) */
  counts: Uint16Array;
  /** 1 when the neuron is inhibitory */
  inhibitory: Uint8Array;
  /** index into the dataset's class names, per neuron */
  cls: Uint8Array;
  /** index into the dataset's neuropil names, per neuron */
  neuropil: Uint8Array;
  /** x, y of each neuron's anchor point, 0..255 */
  pos: Uint8Array;
  minSyn: number;
}

export interface Edge {
  pre: number;
  post: number;
  synapses: number;
}

export function graphFromEdges(n: number, edges: readonly Edge[], inhibitory: readonly number[] = []): FlyGraph {
  const sorted = [...edges].sort((a, b) => a.pre - b.pre || a.post - b.post);
  const offsets = new Uint32Array(n + 1);
  for (const e of sorted) offsets[e.pre + 1]!++;
  for (let i = 0; i < n; i++) offsets[i + 1]! += offsets[i]!;
  const targets = new Uint32Array(sorted.length);
  const counts = new Uint16Array(sorted.length);
  sorted.forEach((e, k) => {
    targets[k] = e.post;
    counts[k] = e.synapses;
  });
  const inh = new Uint8Array(n);
  for (const i of inhibitory) inh[i] = 1;
  return {
    n,
    offsets,
    targets,
    counts,
    inhibitory: inh,
    cls: new Uint8Array(n),
    neuropil: new Uint8Array(n),
    pos: new Uint8Array(2 * n),
    minSyn: 1,
  };
}

const MAGIC = 0x57594c46; // "FLYW" read little-endian

/** Decode the uncompressed file. Throws on a file that is not version 1 of the layout. */
export function decodeGraph(buf: ArrayBuffer): FlyGraph {
  const view = new DataView(buf);
  if (view.byteLength < 32 || view.getUint32(0, true) !== MAGIC) throw new Error('not a fly brain file');
  const version = view.getUint32(4, true);
  if (version !== 1) throw new Error(`fly brain file version ${version} is not supported`);
  const n = view.getUint32(8, true);
  const e = view.getUint32(12, true);
  const minSyn = view.getUint32(16, true);
  const bDeg = view.getUint32(20, true);
  const bTgt = view.getUint32(24, true);
  const bW = view.getUint32(28, true);
  const bytes = new Uint8Array(buf);
  let p = 32;

  const offsets = new Uint32Array(n + 1);
  {
    const end = p + bDeg;
    let i = 0;
    while (p < end) {
      let x = 0;
      let shift = 0;
      let b: number;
      do {
        b = bytes[p++]!;
        x += (b & 0x7f) * 2 ** shift;
        shift += 7;
      } while (b & 0x80);
      offsets[i + 1] = offsets[i]! + x;
      i++;
    }
    if (i !== n || offsets[n] !== e) throw new Error('fly brain file: degrees do not add up');
  }

  const targets = new Uint32Array(e);
  {
    const end = p + bTgt;
    let row = 0;
    let k = 0;
    let prev = 0;
    while (p < end) {
      let x = 0;
      let shift = 0;
      let b: number;
      do {
        b = bytes[p++]!;
        x += (b & 0x7f) * 2 ** shift;
        shift += 7;
      } while (b & 0x80);
      while (k >= offsets[row + 1]!) row++;
      prev = k === offsets[row] ? x : prev + x;
      targets[k++] = prev;
    }
    if (k !== e) throw new Error('fly brain file: targets do not add up');
  }

  const counts = new Uint16Array(e);
  {
    const end = p + bW;
    let k = 0;
    while (p < end) {
      let x = 0;
      let shift = 0;
      let b: number;
      do {
        b = bytes[p++]!;
        x += (b & 0x7f) * 2 ** shift;
        shift += 7;
      } while (b & 0x80);
      counts[k++] = Math.min(x, 65535);
    }
    if (k !== e) throw new Error('fly brain file: weights do not add up');
  }

  const inhibitory = new Uint8Array(n);
  for (let i = 0; i < n; i++) inhibitory[i] = (bytes[p + (i >> 3)]! >> (i & 7)) & 1;
  p += Math.ceil(n / 8);
  const cls = bytes.slice(p, p + n);
  p += n;
  const neuropil = bytes.slice(p, p + n);
  p += n;
  const pos = bytes.slice(p, p + 2 * n);
  return { n, offsets, targets, counts, inhibitory, cls, neuropil, pos, minSyn };
}

/** Gunzip when the bytes are gzip (a server may already have undone it), else return them as they are. */
export async function maybeGunzip(buf: ArrayBuffer): Promise<ArrayBuffer> {
  const head = new Uint8Array(buf, 0, Math.min(2, buf.byteLength));
  if (head[0] !== 0x1f || head[1] !== 0x8b) return buf;
  const stream = new Blob([buf]).stream().pipeThrough(new DecompressionStream('gzip'));
  return new Response(stream).arrayBuffer();
}
