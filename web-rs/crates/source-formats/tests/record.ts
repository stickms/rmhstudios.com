/**
 * Records what lib/tf2-game/formats gives for generated files, for tests/compare.rs:
 *
 *   tsx web-rs/crates/source-formats/tests/record.ts
 *
 * Writes tests/data/: the inputs, and a line of text for every number and string
 * the TypeScript read out of them. Needs python3 (its lzma and zipfile make the
 * compressed inputs) and numpy (scripts/tf2-assets/glb.py makes the GLBs).
 */
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  parseBsp,
  parseStaticProps,
  decompressVis,
} from "../../../../lib/tf2-game/formats/bsp";
import { buildDisplacements } from "../../../../lib/tf2-game/formats/displacement";
import {
  parseEntityLump,
  parseEntityOutput,
  parseKeyValues,
  type KvNode,
} from "../../../../lib/tf2-game/formats/keyvalues";
import {
  parseMdlHeader,
  mdlMaterialPaths,
} from "../../../../lib/tf2-game/formats/mdl-header";
import { parsePhy, phyBounds } from "../../../../lib/tf2-game/formats/phy";
import {
  parseVmt,
  summarizeVmt,
  vmtNumber,
  vmtVector,
} from "../../../../lib/tf2-game/formats/vmt";
import {
  decodeImage,
  decodeVtf,
  imageSize,
  parseVtfHeader,
} from "../../../../lib/tf2-game/formats/vtf";

const here = path.dirname(fileURLToPath(import.meta.url));
const data = (name: string) => path.join(here, "data", name);
const root = path.resolve(here, "../../../..");

let seed = 12345;
const rand = (n: number) => {
  seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
  return (seed >>> 8) % n;
};
const bytes = (n: number) => Uint8Array.from({ length: n }, () => rand(256));
const pick = <T>(a: T[]) => a[rand(a.length)];

/** A number as both sides write it. */
const num = (x: number): string => {
  if (Number.isNaN(x)) return "nan";
  if (Number.isInteger(x) && Math.abs(x) < 1e15) return String(x === 0 ? 0 : x);
  const b = Buffer.alloc(8);
  b.writeDoubleBE(x);
  return "x" + b.toString("hex");
};
const esc = (s: string) => JSON.stringify(s);

/** Any value as lines `path value`. */
function dump(out: string[], at: string, v: unknown): void {
  if (typeof v === "number") out.push(`${at} ${num(v)}`);
  else if (typeof v === "string") out.push(`${at} ${esc(v)}`);
  else if (typeof v === "boolean") out.push(`${at} ${v}`);
  else if (v === null || v === undefined) out.push(`${at} -`);
  else if (ArrayBuffer.isView(v) || Array.isArray(v)) {
    const a = v as ArrayLike<unknown>;
    out.push(`${at} [${a.length}]`);
    for (let i = 0; i < a.length; i++) dump(out, `${at}.${i}`, a[i]);
  } else {
    for (const [k, x] of Object.entries(v)) dump(out, `${at}.${k}`, x);
  }
}

const python = (code: string, input: Uint8Array): Uint8Array =>
  new Uint8Array(
    execFileSync("python3", ["-I", "-c", code], { input, maxBuffer: 1 << 28 }),
  );

/** Valve's LZMA container over Python's raw stream. */
function valveLzma(b: Uint8Array, lc = 3, lp = 0, pb = 2): Uint8Array {
  const alone = python(
    `import lzma,sys;sys.stdout.buffer.write(lzma.compress(sys.stdin.buffer.read(),format=lzma.FORMAT_ALONE,filters=[{'id':lzma.FILTER_LZMA1,'dict_size':65536,'lc':${lc},'lp':${lp},'pb':${pb}}]))`,
    b,
  );
  const out = new Uint8Array(17 + alone.length - 13);
  out.set([0x4c, 0x5a, 0x4d, 0x41]);
  new DataView(out.buffer).setUint32(4, b.length, true);
  new DataView(out.buffer).setUint32(8, alone.length - 13, true);
  out.set(alone.subarray(0, 5), 12);
  out.set(alone.subarray(13), 17);
  return out;
}

class Writer {
  a: number[] = [];
  u8(v: number) {
    this.a.push(v & 255);
    return this;
  }
  u16(v: number) {
    return this.u8(v).u8(v >> 8);
  }
  u32(v: number) {
    return this.u16(v).u16(v >>> 16);
  }
  f32(v: number) {
    const b = new Uint8Array(4);
    new DataView(b.buffer).setFloat32(0, v, true);
    return this.bytes(b);
  }
  str(s: string, size = s.length + 1) {
    for (let i = 0; i < size; i++) this.u8(i < s.length ? s.charCodeAt(i) : 0);
    return this;
  }
  bytes(b: ArrayLike<number>) {
    for (let i = 0; i < b.length; i++) this.a.push(b[i]);
    return this;
  }
  done() {
    return new Uint8Array(this.a);
  }
}

// --- BSP --------------------------------------------------------------------

/** A BSP of the given lumps; `packed` ones are LZMA-compressed. */
function bsp(
  version: number,
  lumps: Record<number, Uint8Array>,
  packed: number[] = [],
  sprp?: [number, Uint8Array],
) {
  const head = 8 + 64 * 16 + 4;
  const body = new Writer();
  const table: number[][] = Array.from({ length: 64 }, () => [0, 0, 0, 0]);
  for (const [k, raw] of Object.entries(lumps)) {
    const i = Number(k);
    const stored = packed.includes(i) && raw.length ? valveLzma(raw) : raw;
    table[i] = [
      head + body.a.length,
      stored.length,
      i === 10 ? (version === 19 ? 0 : 1) : 0,
      stored === raw ? 0 : raw.length,
    ];
    body.bytes(stored);
  }
  if (sprp) {
    const at = head + body.a.length;
    const stored = valveLzma(sprp[1]);
    const dirSize = 4 + 2 * 16;
    const g = new Writer()
      .u32(2)
      .u32(0x73707270)
      .u16(1)
      .u16(sprp[0])
      .u32(at + dirSize)
      .u32(sprp[1].length);
    g.u32(0)
      .u16(0)
      .u16(0)
      .u32(at + dirSize + stored.length)
      .u32(0)
      .bytes(stored);
    const lump = g.done();
    table[35] = [at, lump.length, 0, 0];
    body.bytes(lump);
  }
  const w = new Writer().u32(0x50534256).u32(version);
  for (const e of table) for (const v of e) w.u32(v);
  w.u32(7).bytes(body.a);
  return w.done();
}

/** Every fixed-size lump filled with random bytes: each field's offset is then told apart. */
function randomBsp(version: number): Uint8Array {
  const r = (size: number, n = 3) => bytes(size * n);
  const table = new Writer().u32(0).u32(6).u32(99).u32(0xffffffff).done();
  const names = new Writer().str("TOOLS").str("a/b\x93c").done();
  // Faces whose counts stay small: the dump walks them.
  const faces = r(56);
  for (let i = 0; i < 3; i++) faces.set([i + 3, 0], i * 56 + 8);
  const world = version === 21 ? 100 : 88;
  const lumps: Record<number, Uint8Array> = {
    0: new Writer()
      .str(
        '{ "classname" "worldspawn" "a b" "c\x80" }\n{ "origin" "1 2.5 -3e2" }',
      )
      .done(),
    1: r(20),
    2: (() => {
      const t = r(32);
      for (let i = 0; i < 3; i++) t.set([i, 0, 0, 0], i * 32 + 12);
      return t;
    })(),
    3: r(12),
    4: new Writer()
      .u32(2)
      .u32(20)
      .u32(22)
      .u32(25)
      .u32(0xffffffff)
      .bytes([0xff, 0, 0, 3, 0, 9])
      .done(),
    5: r(32),
    6: r(72),
    7: faces,
    8: r(4),
    10: r(version === 19 ? 56 : 32),
    12: r(4),
    13: r(4),
    14: r(48),
    15: r(world),
    16: r(2),
    17: r(2),
    18: r(12),
    19: r(8),
    26: r(176),
    27: faces,
    33: r(20),
    40: r(1),
    42: r(16),
    43: names,
    44: table,
    45: (() => {
      const o = r(352, 2);
      o.set([70, 64], 6);
      o.set([2, 128], 352 + 6);
      return o;
    })(),
    47: r(2),
    48: r(2),
    51: r(4),
    52: r(4),
    53: r(4),
    54: r(world),
    55: r(28),
    56: r(28),
    58: faces,
    59: r(4, 1),
  };
  return bsp(version, lumps, [1, 5, 8, 53]);
}

/** A two-face map with a displacement on each. */
function dispBsp(): Uint8Array {
  const verts = new Writer();
  for (const [x, y, z] of [
    [0, 0, 0],
    [0, 128, 8],
    [128.5, 128, 16],
    [128, 0.25, 0],
  ])
    verts.f32(x).f32(y).f32(z);
  const edges = new Writer()
    .u16(0)
    .u16(1)
    .u16(1)
    .u16(2)
    .u16(3)
    .u16(2)
    .u16(3)
    .u16(0)
    .done();
  const surf = new Writer()
    .u32(0)
    .u32(1)
    .u32(-2 >>> 0)
    .u32(3)
    .done();
  const face = (disp: number) =>
    new Writer()
      .u16(0)
      .u8(0)
      .u8(0)
      .u32(0)
      .u16(4)
      .u16(0)
      .u16(disp)
      .u16(0)
      .bytes(new Array(56 - 16).fill(0))
      .done();
  const info = (
    power: number,
    vertStart: number,
    triStart: number,
    face: number,
    start: number[],
  ) => {
    const w = new Writer();
    for (const v of start) w.f32(v);
    w.u32(vertStart)
      .u32(triStart)
      .u32(power)
      .u32(0x80000006)
      .f32(0)
      .u32(1)
      .u16(face)
      .u16(0);
    return w.bytes(new Array(176 - w.a.length).fill(0)).done();
  };
  const dverts = new Writer();
  for (let i = 0; i < 25 + 81; i++) {
    dverts
      .f32((rand(200) - 100) / 100)
      .f32((rand(200) - 100) / 100)
      .f32((rand(200) - 100) / 100);
    dverts.f32(rand(4) ? rand(3000) / 100 : 0).f32(rand(256));
  }
  const texinfo = new Writer();
  for (let i = 0; i < 16; i++) texinfo.f32((rand(100) - 50) / 37);
  texinfo.u32(0).u32(0);
  return bsp(20, {
    1: new Writer().f32(0).f32(0).f32(1).f32(0).u32(2).done(),
    3: verts.done(),
    6: texinfo.done(),
    7: new Uint8Array([...face(0), ...face(1)]),
    12: edges,
    13: surf,
    26: new Uint8Array([
      ...info(2, 0, 0, 0, [128, 128, 16]),
      ...info(3, 25, 32, 1, [0, 1, 0]),
    ]),
    33: dverts.done(),
    48: bytes((32 + 128) * 2),
  });
}

function bspDump(file: Uint8Array): string[] {
  const b = parseBsp(file);
  const out: string[] = [];
  const {
    lumps,
    entities,
    gameLumps,
    pakfile,
    lighting,
    lightingHdr,
    visibility,
    ...rest
  } = b as any;
  dump(out, "bsp", rest);
  dump(out, "lighting", lighting);
  dump(out, "lightingHdr", lightingHdr);
  dump(out, "pakfile", pakfile);
  dump(out, "lumps", lumps);
  dump(
    out,
    "entities",
    entities.map((e: any) => e.props),
  );
  dump(out, "gameLumps", gameLumps);
  dump(out, "visibility", visibility);
  if (visibility) {
    for (let c = -1; c <= visibility.numClusters; c++)
      for (const k of [0, 1] as const)
        dump(out, `vis.${c}.${k}`, decompressVis(visibility, c, k));
  }
  dump(out, "disps", buildDisplacements(b));
  return out;
}

const bspCases: Record<string, Uint8Array> = {
  random19: randomBsp(19),
  random20: randomBsp(20),
  random21: randomBsp(21),
  disp: dispBsp(),
};
for (const [name, file] of Object.entries(bspCases)) {
  writeFileSync(data(`${name}.bsp`), file);
  writeFileSync(data(`${name}.bsp.txt`), bspDump(file).join("\n") + "\n");
}

// --- static props ------------------------------------------------------------

function sprpDump(): { blob: Uint8Array; lines: string[] } {
  const blob = new Writer();
  const lines: string[] = [];
  let n = 0;
  for (const [version, size] of [
    [4, 56],
    [5, 60],
    [6, 64],
    [7, 68],
    [8, 68],
    [9, 72],
    [10, 72],
    [10, 76],
    [11, 80],
  ]) {
    const w = new Writer()
      .u32(2)
      .str("models/a.mdl", 128)
      .str("models/b.mdl", 128)
      .u32(2)
      .u16(3)
      .u16(4)
      .u32(3);
    for (let i = 0; i < 3; i++) {
      const rec = bytes(size);
      rec.set([rand(3), 0], 24);
      w.bytes(rec);
    }
    const file = w.done();
    blob.u32(version).u32(file.length).bytes(file);
    dump(lines, `sprp.${n++}`, parseStaticProps(file, version));
  }
  return { blob: blob.done(), lines };
}
const sprp = sprpDump();
writeFileSync(data("sprp.bin"), sprp.blob);
writeFileSync(data("sprp.txt"), sprp.lines.join("\n") + "\n");

// --- VTF ----------------------------------------------------------------------

{
  const lines: string[] = [];
  const blob = new Writer();
  const formats = [
    0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21,
    22, 23, 24, 25, 26,
  ];
  let n = 0;
  for (const format of formats) {
    for (const [w, h] of [
      [1, 1],
      [4, 4],
      [7, 5],
      [16, 8],
    ]) {
      const src = bytes(imageSize(format, w, h));
      // Some keyed pixels for the bluescreen formats, and DXT blocks in both modes.
      if (format === 9) src.set([0, 0, 255], 0);
      if (format === 10) src.set([255, 0, 0], 0);
      blob.u32(format).u32(w).u32(h).u32(src.length).bytes(src);
      dump(lines, `img.${n++}`, decodeImage(src, format, w, h));
    }
  }
  writeFileSync(data("images.bin"), blob.done());
  writeFileSync(data("images.txt"), lines.join("\n") + "\n");
}
{
  // Whole files: mips, frames, faces, slices, the thumbnail and resources.
  const lines: string[] = [];
  const blob = new Writer();
  let n = 0;
  for (const minor of [0, 1, 2, 3, 4, 5]) {
    for (const [flags, startFrame] of [
      [0, 0],
      [0x4000, 0],
      [0x4000, 0xffff],
    ]) {
      const head = new Writer()
        .bytes([86, 84, 70, 0])
        .u32(7)
        .u32(minor)
        .u32(minor >= 3 ? 104 : 80);
      head
        .u16(8)
        .u16(4)
        .u32(flags)
        .u16(2)
        .u16(startFrame)
        .u32(0)
        .f32(0.5)
        .f32(0.25)
        .f32(1)
        .u32(0)
        .f32(2);
      head
        .u32(12)
        .u8(4)
        .u32(13)
        .u8(4)
        .u8(4)
        .u16(minor >= 2 ? 2 : 0);
      while (head.a.length < 68) head.u8(0);
      if (minor >= 3) {
        head
          .u32(3)
          .u32(0)
          .u32(0)
          .bytes([67, 82, 67, 2])
          .u32(77)
          .bytes([1, 0, 0, 0])
          .u32(104)
          .bytes([0x30, 0, 0, 0])
          .u32(112);
        while (head.a.length < 104) head.u8(0);
      } else while (head.a.length < 80) head.u8(0);
      const file = head.bytes(bytes(8000)).done();
      blob.u32(file.length).bytes(file);
      dump(lines, `vtf.${n}.header`, parseVtfHeader(file));
      for (const o of [
        {},
        { mip: 1, frame: 1, face: 3, slice: 1 },
        { mip: 9, frame: 9, face: 9, slice: 9 },
      ]) {
        const img = decodeVtf(file, o);
        dump(lines, `vtf.${n}.${JSON.stringify(Object.values(o))}`, [
          img.width,
          img.height,
          img.rgba,
        ]);
      }
      n++;
    }
  }
  writeFileSync(data("vtf.bin"), blob.done());
  writeFileSync(data("vtf.txt"), lines.join("\n") + "\n");
}

// --- KeyValues, entity lump, VMT ------------------------------------------------

const words = [
  "a",
  "B",
  "patch",
  "include",
  "insert",
  "replace",
  "Proxies",
  "$basetexture",
  "$alpha",
  "%compilesky",
  "{",
  "{",
  "{",
  "}",
  "}",
  '"',
  '"',
  " ",
  " ",
  " ",
  "\n",
  "\t",
  "//",
  "/*",
  "*/",
  "[",
  "]",
  "$WIN32",
  "!$X360",
  "||",
  "#base",
  "#include",
  "\\",
  "\\n",
  "1",
  "0",
  ".5",
  "-2e3",
  "0x1F",
  "Infinity",
  "é",
  "€",
  "\x1b",
  ",",
  "/",
];
const soup = () => Array.from({ length: rand(60) }, () => pick(words)).join("");

const kvTree = (n: KvNode): unknown => [
  n.key,
  n.value,
  n.condition,
  n.children.map(kvTree),
];
{
  const cases: string[] = [];
  const lines: string[] = [];
  for (let i = 0; i < 250; i++) {
    const text = soup();
    cases.push(text);
    for (const [name, o] of [
      ["pc", {}],
      ["all", { evaluate: null, escapes: true }],
    ] as const) {
      const r = parseKeyValues(text, o);
      dump(lines, `kv.${i}.${name}`, [
        kvTree(r.root),
        r.directives.map((d) => [d.type === "base", d.path]),
      ]);
    }
  }
  writeFileSync(data("kv.json"), JSON.stringify(cases));
  writeFileSync(data("kv.txt"), lines.join("\n") + "\n");
}
{
  const parts = [
    "{",
    "{",
    "}",
    "}",
    '"',
    '"',
    " ",
    " ",
    "\n",
    "//",
    "classname",
    "origin",
    "angle",
    "angles",
    "model",
    "targetname",
    "*3",
    "*",
    "-1",
    "-2",
    "90",
    "1.5",
    "x",
    ",",
    "\x1b",
    "é",
    "door*",
  ];
  const cases: string[] = [];
  const lines: string[] = [];
  for (let i = 0; i < 300; i++) {
    let text = Array.from({ length: rand(40) }, () => pick(parts)).join("");
    // Well-formed blocks for most: the TypeScript does not end on a `{` in a key's place.
    if (i % 4) {
      text = Array.from({ length: rand(4) }, () => {
        const kv = Array.from({ length: rand(5) }, () => {
          const key = pick([
            "classname",
            "origin",
            "angle",
            "angles",
            "model",
            "OnX",
            "Targetname",
          ]);
          const value = Array.from({ length: rand(5) }, () =>
            pick(parts.filter((p) => p !== '"')),
          ).join(pick([" ", "", ","]));
          return `"${key}" "${value}"`;
        });
        return `{ ${kv.join("\n")} }`;
      }).join(pick(["", " junk ", "\n// c\n"]));
    } else if (
      /\{[^"}]*\{/.test(text.replace(/"[^"]*"/g, "q")) ||
      text.split("{").length > 2
    )
      continue;
    cases.push(text);
    const at = `ent.${cases.length - 1}`;
    for (const [j, e] of parseEntityLump(text).entries()) {
      dump(lines, `${at}.${j}`, [
        e.props,
        e.classname,
        e.origin,
        e.angles,
        e.brushModelIndex,
        e.getNumber("origin", 7),
      ]);
      for (const [k, v] of e.props.entries())
        dump(
          lines,
          `${at}.${j}.out.${k}`,
          Object.values(parseEntityOutput(v[1])),
        );
    }
  }
  writeFileSync(data("ent.json"), JSON.stringify(cases));
  writeFileSync(data("ent.txt"), lines.join("\n") + "\n");
}
{
  const value = () =>
    pick([
      "1",
      "0",
      "",
      " ",
      "true",
      ".5",
      "[1 0.5 0]",
      "{255 128 0}",
      "[ .1 x 3]",
      '"7"',
      "models/a",
      "B/C",
      "-0",
      "1e400",
    ]);
  const block = (depth: number): string =>
    Array.from({ length: rand(6) }, () => {
      const key = pick([
        "$basetexture",
        "$BumpMap",
        "$alphatest",
        "$alphatestreference",
        "$nocull",
        "%compile2dsky",
        "$surfaceprop",
        "$color2",
        "$translucent",
        "Proxies",
        ">=dx90",
        "insert",
        "replace",
        "include",
      ]);
      if (depth < 3 && rand(4) === 0)
        return `"${key}" {\n${block(depth + 1)}}\n`;
      return `"${key}" "${value().replace(/"/g, "")}"\n`;
    }).join("");
  const files: Record<string, string> = {};
  const vmt = () => {
    const shader = pick([
      "VertexLitGeneric",
      "patch",
      "patch",
      "LightmappedGeneric",
    ]);
    const inc =
      shader === "patch" ? `"include" "materials\\Base/${rand(4)}.vmt"\n` : "";
    return `"${shader}"\n{\n${inc}${block(0)}}`;
  };
  for (let i = 0; i < 4; i++) files[`materials/base/${i}.vmt`] = vmt();
  const cases: string[] = [];
  const lines: string[] = [];
  for (let i = 0; i < 100; i++) {
    const text = vmt();
    cases.push(text);
    for (const resolve of [undefined, (p: string) => files[p] ?? null]) {
      const m = parseVmt(text, resolve);
      const at = `vmt.${i}.${resolve ? 1 : 0}`;
      const sorted = (o: Record<string, unknown>) =>
        Object.keys(o)
          .sort()
          .map((k) => [k, o[k]]);
      dump(lines, at, [
        m.shader,
        sorted(m.params),
        m.proxies.map((p) => [p.name, sorted(p.params)]),
        sorted(m.blocks).map(([k, v]) => [
          k,
          sorted(v as Record<string, string>),
        ]),
        m.includes,
      ]);
      dump(lines, `${at}.s`, Object.values({ ...summarizeVmt(m) }));
      dump(lines, `${at}.n`, [
        vmtNumber(m, "$color2", 9),
        vmtVector(m, "$color2") ?? null,
        vmtVector(m, "$alphatest") ?? null,
      ]);
    }
  }
  writeFileSync(data("vmt.json"), JSON.stringify({ files, cases }));
  writeFileSync(data("vmt.txt"), lines.join("\n") + "\n");
}

// --- PHY and MDL -----------------------------------------------------------------

{
  // Two solids: a tree of two ledges, and one whose model type is not a compact surface.
  const ledge = () => {
    const w = new Writer();
    const nTri = 4;
    w.u32(16 + nTri * 16)
      .u32(0)
      .u32(0)
      .u16(nTri)
      .u16(0);
    for (const t of [
      [0, 1, 2],
      [0, 2, 3],
      [0, 3, 1],
      [1, 3, 2],
    ]) {
      w.u32(0);
      for (const p of t) w.u32((p + 2) | (rand(65536) << 16));
    }
    for (let p = 0; p < 6; p++)
      w.f32(rand(100) / 33)
        .f32(rand(100) / 33)
        .f32((rand(100) - 50) / 33)
        .f32(0);
    return w.done();
  };
  const [a, b] = [ledge(), ledge()];
  const node = (right: number, ledgeAt: number) =>
    new Writer().u32(right).u32(ledgeAt).bytes(new Array(20).fill(0)).done();
  const surface = new Writer()
    .f32(0.5)
    .f32(1)
    .f32(-2)
    .bytes(new Array(20).fill(0))
    .u32(48)
    .bytes(new Array(12).fill(0));
  // root (48), left leaf (76), right leaf (104), then the ledges (132).
  surface
    .bytes(node(56, 0))
    .bytes(node(0, 132 - 76))
    .bytes(node(0, 132 + a.length - 104))
    .bytes(a)
    .bytes(b);
  const s = surface.done();
  const solid = (type: number, body: Uint8Array) =>
    new Writer()
      .u32(28 + body.length)
      .u32(0x59485056)
      .u16(0x100)
      .u16(type)
      .u32(body.length)
      .bytes(new Array(16).fill(0))
      .bytes(body)
      .done();
  const text =
    'solid {\n"index" "0"\n"surfaceprop" "metal"\n}\neditparams { "totalmass" "20" }\n\0';
  const phy = new Writer()
    .u32(16)
    .u32(0)
    .u32(2)
    .u32(99)
    .bytes(solid(0, s))
    .bytes(solid(1, bytes(12)))
    .str(text)
    .done();
  writeFileSync(data("model.phy"), phy);
  const p = parsePhy(phy);
  const lines: string[] = [];
  dump(lines, "phy", [
    p.checksum,
    p.solids.map((x) => [
      x.modelType,
      x.massCenter,
      x.convexes.map((c) => [c.vertices, c.triangles]),
    ]),
    p.text,
    kvTree(p.keyValues),
  ]);
  dump(lines, "bounds", Object.values(phyBounds(p)!));
  writeFileSync(data("phy.txt"), lines.join("\n") + "\n");
}
{
  const file = bytes(2048);
  const v = new DataView(file.buffer);
  const set = (o: number, x: number) => v.setInt32(o, x, true);
  set(0, 0x54534449);
  set(4, 48);
  file.set(new Writer().str("props\\crate.mdl", 64).done(), 12);
  set(204, 2);
  set(208, 500);
  set(212, 2);
  set(216, 640);
  set(220, 2);
  set(224, 2);
  set(228, 660);
  set(308, 700);
  set(312, 720);
  set(316, 9);
  set(500, 200);
  set(564, 160);
  file.set(new Writer().str("Crate01").done(), 700 + 0);
  file.set(new Writer().str("Metal\\x").done(), 724);
  set(640, 800);
  set(644, 820);
  file.set(new Writer().str("models\\Props/").done(), 800);
  file.set(new Writer().str("/models//x").done(), 820);
  for (const [i, t] of [0, 1, 1, 7].entries()) v.setInt16(660 + i * 2, t, true);
  file.set(new Writer().str("wood").done(), 700);
  file.set(new Writer().str("keyvalues here").done(), 720);
  file.set(new Writer().str("Crate01").done(), 700 - 0 + 40);
  set(500, 240);
  set(564, 176);
  writeFileSync(data("model.mdl"), file);
  const h = parseMdlHeader(file);
  const lines: string[] = [];
  dump(lines, "mdl", h);
  for (let s = 0; s < 3; s++) dump(lines, `paths.${s}`, mdlMaterialPaths(h, s));
  writeFileSync(data("mdl.txt"), lines.join("\n") + "\n");
}

// --- LZMA, zip, GLB ----------------------------------------------------------------

{
  const text = new TextEncoder().encode(
    "The quick brown fox jumps over the lazy dog. ".repeat(300),
  );
  const mixed = new Uint8Array([
    ...text,
    ...bytes(3000),
    ...text.subarray(0, 500),
    ...new Uint8Array(70000),
    ...text,
  ]);
  writeFileSync(data("lzma.raw"), mixed);
  let i = 0;
  for (const [lc, lp, pb] of [
    [3, 0, 2],
    [0, 2, 0],
    [2, 1, 4],
    [4, 0, 0],
  ])
    writeFileSync(data(`lzma.${i++}.bin`), valveLzma(mixed, lc, lp, pb));
  writeFileSync(
    data("pak.zip"),
    python(
      `import io,sys,zipfile
src=sys.stdin.buffer.read();out=io.BytesIO()
with zipfile.ZipFile(out,'w') as z:
    z.writestr(zipfile.ZipInfo('materials/'),b'')
    z.writestr(zipfile.ZipInfo('Materials/Maps/Foo.VMT'),src,compress_type=zipfile.ZIP_LZMA)
    z.writestr(zipfile.ZipInfo('readme.txt'),b'hello pakfile')
    z.writestr(zipfile.ZipInfo('maps\\\\bad.bin'),src[:100],compress_type=zipfile.ZIP_DEFLATED)
    z.comment=b'XZP1 0'
sys.stdout.buffer.write(out.getvalue())`,
      mixed,
    ),
  );
}
execFileSync("python3", [
  path.join(here, "record-glb.py"),
  path.join(root, "scripts/tf2-assets"),
  path.join(here, "data"),
]);
