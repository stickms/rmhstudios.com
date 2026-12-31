/**
 * What the simulation reads: models, their physics, materials, scenes, captions, surface properties, saves, all
 * made up here byte by byte, then again with bytes of theirs changed at random. And numbers as text.
 */
import {
  createFsAssets,
  normalizeModelPath,
  type SpAssets,
} from "../../../../lib/sp-game/assets";
import { spRegisteredClassnames } from "../../../../lib/sp-game/entities/base";
import "../../../../lib/sp-game/entities/register";
import { stripCaptionTags } from "../../../../lib/sp-game/formats/captions";
import { sceneImageKey } from "../../../../lib/sp-game/formats/scene-image";
import {
  loadSave,
  parseSave,
  saveKey,
  writeSave,
  type SpSave,
} from "../../../../lib/sp-game/client/sp-save";
import { rng, writeFixture } from "../../source-sim/traces/record";
import { SURFACES } from "./map";
import { canonical, hashText } from "./state";

const FUZZ = Number(process.env.FUZZ ?? 60);
const DETAIL = !!process.env.DETAIL;
const rnd = rng(77);
const int = (lo: number, hi: number) => lo + Math.floor(rnd() * (hi - lo + 1));
const pick = <T>(l: readonly T[]): T => l[Math.floor(rnd() * l.length)];
const f = Math.fround;

/** Bytes that grow, with strings kept at the end. */
class Bytes {
  data: number[] = [];
  constructor(size = 0) {
    this.data = new Array(size).fill(0);
  }
  get at() {
    return this.data.length;
  }
  put(size: number, write: (v: DataView) => void, at = this.at) {
    const b = new DataView(new ArrayBuffer(size));
    write(b);
    for (let i = 0; i < size; i++) this.data[at + i] = b.getUint8(i);
  }
  i32 = (v: number, at?: number) =>
    this.put(4, (b) => b.setInt32(0, v, true), at);
  i16 = (v: number, at?: number) =>
    this.put(2, (b) => b.setInt16(0, v, true), at);
  f32 = (v: number, at?: number) =>
    this.put(4, (b) => b.setFloat32(0, v, true), at);
  u8 = (v: number, at?: number) => this.put(1, (b) => b.setUint8(0, v), at);
  text(s: string): number {
    const at = this.at;
    for (const c of s) this.u8(c.charCodeAt(0) & 255);
    this.u8(0);
    return at;
  }
}

interface Seq {
  name: string;
  act: string;
  flags: number;
  anim: number;
  events: Array<[number, number, string, string]>;
}
function mdl(
  seqs: Seq[],
  anims: Array<{
    fps: number;
    frames: number;
    end: number;
    x: number;
    y: number;
  }>,
  attachments: string[],
  includes: string[],
  surface: string,
  keys: string,
  mass: number,
): number[] {
  const b = new Bytes(408);
  b.i32(0x54534449, 0);
  b.i32(48, 4);
  b.i32(1234, 8);
  [..."made/up.mdl"].forEach((c, i) => b.u8(c.charCodeAt(0), 12 + i));
  [-16, -15.5, 0, 16, 15.25, 72.1].forEach((v, i) => b.f32(v, 104 + i * 4));
  const animAt = b.at;
  for (const a of anims) {
    const base = b.at;
    b.data.push(...new Array(100).fill(0));
    b.f32(a.fps, base + 8);
    b.i32(a.frames, base + 16);
    b.i32(a.end ? 1 : 0, base + 20);
  }
  anims.forEach((a, i) => {
    if (!a.end) return;
    const base = animAt + i * 100;
    b.i32(b.at - base, base + 24);
    const m = b.at;
    b.data.push(...new Array(44).fill(0));
    b.i32(a.end, m);
    b.f32(a.x, m + 32);
    b.f32(a.y, m + 36);
  });
  const seqAt = b.at;
  b.data.push(...new Array(212 * seqs.length).fill(0));
  seqs.forEach((s, i) => {
    const at = seqAt + i * 212;
    b.i32(b.text(s.name) - at, at + 4);
    b.i32(b.text(s.act) - at, at + 8);
    b.i32(s.flags, at + 12);
    b.i32(s.events.length, at + 24);
    b.i32(b.at - at, at + 28);
    const events = b.at;
    b.data.push(...new Array(80 * s.events.length).fill(0));
    s.events.forEach(([cycle, event, name, options], e) => {
      const o = events + e * 80;
      b.f32(cycle, o);
      b.i32(event, o + 4);
      [...options]
        .slice(0, 63)
        .forEach((c, k) => b.u8(c.charCodeAt(0), o + 12 + k));
      if (name) b.i32(b.text(name) - o, o + 76);
    });
    b.i32(b.at - at, at + 60);
    b.i16(s.anim);
  });
  const attachAt = b.at;
  b.data.push(...new Array(92 * attachments.length).fill(0));
  attachments.forEach((a, i) =>
    b.i32(b.text(a) - (attachAt + i * 92), attachAt + i * 92),
  );
  const includeAt = b.at;
  b.data.push(...new Array(8 * includes.length).fill(0));
  includes.forEach((n, i) =>
    b.i32(b.text(n) - (includeAt + i * 8), includeAt + i * 8 + 4),
  );
  for (const [at, v] of [
    [180, anims.length],
    [184, animAt],
    [188, seqs.length],
    [192, seqAt],
    [240, attachments.length],
    [244, attachAt],
    [336, includes.length],
    [340, includeAt],
  ])
    b.i32(v, at);
  b.i32(b.text(surface), 308);
  const kv = b.text(keys);
  b.i32(kv, 312);
  b.i32(keys.length + 1, 316);
  b.f32(mass, 328);
  b.i32(1, 332);
  b.i32(b.at, 76);
  return b.data;
}

/** One solid of box pieces, then the text. */
function phy(boxes: number[][], text: string): number[] {
  const b = new Bytes();
  [16, 0, 1, 99].forEach((v) => b.i32(v));
  const sizeAt = b.at;
  b.i32(0);
  const start = b.at;
  b.i32(0x59485056);
  b.i16(0x100);
  b.i16(0);
  b.data.push(...new Array(20).fill(0));
  const surface = b.at;
  b.data.push(...new Array(48).fill(0));
  [0.1, -0.2, 0.3].forEach((v, i) => b.f32(v, surface + i * 4));
  b.i32(48, surface + 32);
  // A chain: a node whose left child follows it and whose right child is further on.
  const leaf: number[] = [];
  boxes.forEach((_, i) => {
    if (i < boxes.length - 1) {
      b.i32(56);
      b.data.push(...new Array(24).fill(0));
    }
    leaf.push(b.at);
    b.data.push(...new Array(28).fill(0));
  });
  boxes.forEach(([x0, y0, z0, x1, y1, z1], i) => {
    b.i32(b.at - leaf[i], leaf[i] + 4);
    const tris = [
      [0, 1, 3],
      [0, 3, 2],
      [4, 6, 7],
      [4, 7, 5],
      [0, 4, 5],
      [0, 5, 1],
      [2, 3, 7],
      [2, 7, 6],
      [0, 2, 6],
      [0, 6, 4],
      [1, 5, 7],
      [1, 7, 3],
    ];
    b.i32(16 + tris.length * 16);
    b.i32(0);
    b.i32(0);
    b.i16(tris.length);
    b.i16(0);
    for (const t of tris) {
      b.i32(0);
      for (const e of t) b.i32(e);
    }
    for (let c = 0; c < 8; c++) {
      const [x, y, z] = [c & 4 ? x1 : x0, c & 2 ? y1 : y0, c & 1 ? z1 : z0];
      b.f32(x * 0.0254);
      b.f32(-z * 0.0254);
      b.f32(y * 0.0254);
      b.f32(0);
    }
  });
  b.i32(b.at - start, sizeAt);
  b.text(text);
  return b.data;
}

function scenesImage(): number[] {
  const strings: string[] = [""];
  const str = (s: string) => {
    if (!strings.includes(s)) strings.push(s);
    return strings.indexOf(s);
  };
  const event = (b: Bytes, type: number) => {
    b.u8(type);
    b.i16(str(`event ${type}`));
    b.f32(int(0, 40) / 7);
    b.f32(pick([-1, int(41, 80) / 9]));
    for (let i = 0; i < 3; i++)
      b.i16(str(pick(["", "Npc.Hello", "!player", "idle", "0.5"])));
    const curve = int(0, 2);
    b.u8(curve);
    for (let i = 0; i < curve * 5; i++) b.u8(int(0, 255));
    b.u8(int(0, 15));
    b.f32(1.5);
    for (let k = 0; k < 2; k++) {
      const n = int(0, 2);
      b.u8(n);
      for (let i = 0; i < n * 3; i++) b.u8(1);
    }
    for (let k = 0; k < 2; k++) {
      const n = int(0, 2);
      b.u8(n);
      for (let i = 0; i < n * 4; i++) b.u8(2);
    }
    if (type === 6) b.f32(2);
    const rel = int(0, 1);
    b.u8(rel);
    if (rel) b.i32(0);
    const tracks = type === 10 ? int(1, 2) : 0;
    b.u8(tracks);
    for (let i = 0; i < tracks; i++) {
      const combo = int(0, 1) * 2;
      b.i16(0);
      b.u8(combo);
      b.f32(0);
      b.f32(1);
      b.i16(2);
      for (let k = 0; k < 14; k++) b.u8(k);
      if (combo) {
        b.i16(1);
        for (let k = 0; k < 7; k++) b.u8(k);
      }
    }
    if (type === 12) b.u8(pick([255, 0, 3]));
    if (type === 5) {
      b.u8(int(0, 2));
      b.i16(str(pick(["", "cc.token"])));
      b.u8(0);
    }
  };
  const scenes = SCENE_PATHS.map(() => {
    const b = new Bytes();
    b.i32(0x64637662);
    b.u8(4);
    b.i32(5);
    const top = int(0, 3);
    b.u8(top);
    for (let i = 0; i < top; i++) event(b, pick([0, 1, 9, 12, 13, 14]));
    const actors = int(0, 2);
    b.u8(actors);
    for (let a = 0; a < actors; a++) {
      b.i16(str(pick(["!target1", "barney"])));
      const channels = int(0, 2);
      b.u8(channels);
      for (let c = 0; c < channels; c++) {
        b.i16(str(`channel ${c}`));
        const n = int(0, 4);
        b.u8(n);
        for (let i = 0; i < n; i++) event(b, int(0, 16));
        b.u8(1);
      }
      b.u8(1);
    }
    b.u8(0);
    b.i32(0);
    return b.data;
  });
  const out = new Bytes();
  const entries = 20 + strings.length * 4;
  out.i32(0x46495356);
  [2, scenes.length, strings.length, entries].forEach((v) => out.i32(v));
  let at = entries + scenes.length * 16;
  for (const s of strings) {
    out.i32(at);
    at += s.length + 1;
  }
  SCENE_PATHS.forEach((p, i) => {
    out.i32(sceneImageKey(p) | 0);
    out.i32(at);
    out.i32(scenes[i].length);
    out.i32(0);
    at += scenes[i].length;
  });
  for (const s of strings) out.text(s);
  for (const s of scenes) out.data.push(...s);
  return out.data;
}
const SCENE_PATHS = [
  "scenes/a.vcd",
  "scenes\\Sub/B.VCD",
  "scenes/c/d.vcd",
  "scenes/e.vcd",
];

const latin = (s: string): number[] => [...s].map((c) => c.charCodeAt(0) & 255);
const utf16 = (s: string, big: boolean): number[] => [
  ...(big ? [0xfe, 0xff] : [0xff, 0xfe]),
  ...[...s].flatMap((c) =>
    big
      ? [c.charCodeAt(0) >> 8, c.charCodeAt(0) & 255]
      : [c.charCodeAt(0) & 255, c.charCodeAt(0) >> 8],
  ),
];
const captions =
  '"lang"\n{\n "Language" "English"\n "Tokens"\n {\n "Npc.Hello" "<clr:1,2,3>Good \\"day\\" — é"\n "[english]Npc.Hello" "x"\n "two" "a<cr>b"\n "two" "last"\n }\n}\n';
const FILES: Record<string, number[]> = {
  "scripts/surfaceproperties_manifest.txt": latin(
    'surfaceproperties_manifest\n{\n "file" "scripts/one.txt"\n "file" "Scripts\\two.txt"\n "file" "scripts/none.txt"\n}\n',
  ),
  "scripts/one.txt": latin(SURFACES),
  "scripts/two.txt": latin(
    '"loop" { "base" "loop2" "friction" "x" } "loop2" { "base" "loop" "density" "7" "climbable" "1" } "metal" { "base" "ice" "impacthard" "New.Hard" }',
  ),
  "models/person.mdl": mdl(
    [
      { name: "idle", act: "ACT_IDLE", flags: 1, anim: 0, events: [] },
      {
        name: "Walk",
        act: "ACT_WALK",
        flags: 1,
        anim: 1,
        events: [
          [0.25, 1003, "", "2"],
          [f(0.7), 0, "AE_FOOT", "left é"],
        ],
      },
      { name: "still", act: "", flags: 0, anim: 9, events: [] },
    ],
    [
      { fps: 30, frames: 61, end: 0, x: 0, y: 0 },
      { fps: 24.5, frames: 33, end: 32, x: 90.5, y: -3 },
    ],
    ["eyes", "chest"],
    ["models\\Shared.mdl", "person.mdl"],
    "flesh",
    'mdlkeyvalue { "prop_data" { "base" "x" "health" "35" } }',
    85,
  ),
  "models/shared.mdl": mdl(
    [
      {
        name: "wave",
        act: "ACT_WAVE",
        flags: 0,
        anim: 0,
        events: [[1, 5004, "", "snd"]],
      },
    ],
    [{ fps: 0, frames: 0, end: 5, x: 1, y: 1 }],
    ["no"],
    [],
    "",
    "",
    0,
  ),
  "models/table.mdl": mdl([], [], [], [], "wood_crate", "", 12),
  "models/table.phy": phy(
    [
      [-20, -10, 30, 20, 10, 34.5],
      [-2, -2, 0, 2, 2, 30],
    ],
    'solid { "index" "0" "mass" "30" "surfaceprop" "metal" "damping" "0.1" "rotdamping" "0.2" "inertia" "1.5" "volume" "1" }\nsolid { "index" "1" "mass" "5" }\n',
  ),
  "models/box.mdl": mdl([], [], [], [], "metal", "", 0),
  "models/box.phy": phy(
    [[-5, -5, -5, 5, 5, 5]],
    'solid { "mass" "0" "inertia" "0" }\neditparams { "totalmass" "44" }',
  ),
  "models/bare.mdl": mdl([], [], [], [], "metal", "", 0),
  "models/bare.phy": phy([[-5, -5, -5, 5, 5, 5]], ""),
  "materials/brick/wall.vmt": latin(
    '"LightmappedGeneric" { "$basetexture" "x" "$surfaceprop" "ice" "%noportal" "1" }',
  ),
  "materials/brick/patch.vmt": latin(
    'patch { include "materials/brick/wall.vmt" insert { "$surfaceprop" "metal" } replace { "$surfaceprop" "rubber" } }',
  ),
  "materials/sky.vmt": latin('"Sky" { "%compilesky" "1" }'),
  "materials/nodraw.vmt": latin(
    '"A" { "%compileNodraw" "1" "$SurfaceProp" "Ladder" }',
  ),
  "materials/tools/toolsskybox.vmt": latin(
    '"A" { "$surfaceprop" "default_silent" }',
  ),
  "materials/broken.vmt": latin('"A" { "$surfaceprop" '),
  "scenes/scenes.image": scenesImage(),
};

const MODELS = [
  "models/person.mdl",
  "Person.mdl",
  "models\\shared.mdl",
  "models/table.mdl",
  "box.mdl",
  "bare.mdl",
  "none.mdl",
];
const MATERIALS = [
  "brick/wall",
  "Brick\\Patch",
  "sky",
  "nodraw",
  "tools/toolsskybox",
  "tools/toolsnodraw",
  "broken",
  "none",
];
const SURFACE_NAMES = [
  "",
  "metal",
  "METAL_BOX",
  "ladder",
  "loop",
  "loop2",
  "unknown",
  "ice",
  "wood_crate",
];
const TOKENS = ["npc.hello", "TWO", "none", "[english]npc.hello"];

function assets(files: Record<string, number[]>): SpAssets {
  const map = new Map(
    Object.entries(files).map(([k, v]) => [k, new Uint8Array(v)]),
  );
  const read = (p: string) =>
    map.get(p.replace(/\\/g, "/").toLowerCase()) ?? null;
  const readText = (p: string) => {
    const b = read(p);
    return b ? new TextDecoder("latin1").decode(b) : null;
  };
  return createFsAssets("hl2", {
    read,
    readText,
    exists: (p: string) => !!read(p),
  } as never);
}

/* eslint-disable @typescript-eslint/no-explicit-any */
function dump(a: SpAssets): string {
  const model = (m: string) => {
    const i = a.model(m) as any;
    return (
      i && {
        ...i,
        physics: i.physics && {
          ...i.physics,
          hulls: i.physics.hulls.map((h: Float32Array) => Array.from(h)),
        },
      }
    );
  };
  return [
    ...MODELS.map((m) => `${m} ${canonical(model(m))}`),
    ...MATERIALS.map((m) => `${m} ${canonical(a.material(m))}`),
    ...SURFACE_NAMES.map((s) => `${s} ${canonical(a.surfaceProps.get(s))}`),
    ...[...SCENE_PATHS, "sub/b.vcd", "x/scenes/e.vcd", "none.vcd"].map(
      (s) => `${s} ${canonical(a.scene(s))}`,
    ),
    ...TOKENS.map((t) => `${t} ${a.caption(t)}`),
  ].join("\n");
}

const variants: unknown[] = [];
const texts: string[] = [];
const names = Object.keys(FILES);
for (let i = 0; i < FUZZ + 1; i++) {
  const files: Record<string, number[]> = Object.fromEntries(
    names.map((k) => [k, FILES[k].slice()]),
  );
  const caption = [
    utf16(captions, false),
    utf16(captions, true),
    [...Buffer.from(captions, "utf8")],
  ][i % 3];
  files["resource/closecaption_english.txt"] = caption;
  const changes: Array<[string, number, number]> = [];
  for (let k = 0; k < (i ? int(1, 40) : 0); k++) {
    const file = pick([
      ...names,
      "models/person.mdl",
      "models/table.phy",
      "scenes/scenes.image",
      "scenes/scenes.image",
    ]);
    // The heads of models hold what everything else goes by.
    const at = int(0, files[file].length - 1);
    if (file.endsWith(".phy") && at < 60) continue;
    const value = pick([0, 1, 2, 3, 255, int(0, 255)]);
    files[file][at] = value;
    changes.push([file, at, value]);
  }
  if (i % 10 === 9) {
    const file = pick(names);
    const size = int(0, files[file].length);
    files[file].length = size;
    changes.push([file, size, -1]);
  }
  let text: string;
  try {
    text = dump(assets(files));
  } catch (e) {
    text = `threw ${(e as Error).message}`;
  }
  variants.push({ caption: i % 3, changes, hash: hashText(text) });
  if (DETAIL) texts.push(text);
}

// ─── Saves ───

const T = {
  fromMap: "a_1",
  toMap: "a_2",
  landmark: "lm",
  player: {
    offset: { x: 1.5, y: 2, z: 3 },
    velocity: { x: 0, y: 0, z: 0 },
    eyeAngles: { x: 0, y: 90, z: 0 },
    ducked: false,
    health: 100,
    armor: 12.5,
    hasSuit: true,
    suitPower: 100,
    flashlight: false,
    portalgun: { canFire1: true, canFire2: false },
    later: [1],
  },
  entities: [
    {
      classname: "prop_physics",
      keyvalues: [["model", "m"]],
      offset: { x: 1, y: 2, z: 3 },
    },
  ],
  globals: { g: 1 },
  newer: "kept",
};
const S = {
  v: 1,
  game: "portal",
  map: "a_2",
  transition: T,
  savedAt: 1700000000123,
  checkpoints: 2,
};
const raws: unknown[] = [
  S,
  { ...S, extra: 1 },
  { ...S, v: 2 },
  { ...S, v: "1" },
  { ...S, game: "hl2" },
  { ...S, map: "other" },
  { ...S, map: "A_2" },
  { ...S, map: "" },
  { ...S, transition: null },
  { ...S, transition: { ...T, toMap: "a_1" } },
  { ...S, transition: { ...T, player: [] } },
  { ...S, transition: { ...T, entities: {} } },
  { ...S, transition: { ...T, globals: null } },
  { ...S, transition: { ...T, landmark: 3 } },
  { ...S, transition: [T] },
  { ...S, savedAt: "5" },
  { ...S, savedAt: 1.25, checkpoints: 3.9 },
  { ...S, checkpoints: -1 },
  { ...S, checkpoints: null },
  { v: 1, game: "portal", map: "a_1" },
  null,
  "nope",
  [S],
  7,
];
const PUBLISHED = ["a_1", "a_2", "A_2", ""];
const store = new Map<string, string>();
const storage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
};
const saves = raws.map((raw) => {
  const read = parseSave(raw, "portal", PUBLISHED);
  let written: string | null = null;
  if (read) {
    writeSave(read, storage);
    written = store.get(saveKey("portal"))!;
    if (canonical(loadSave("portal", PUBLISHED, storage)) !== canonical(read))
      throw new Error("the save did not come back");
  }
  return { raw: JSON.stringify(raw), written };
});

/** `READ=<file>`: saves the Rust test wrote, one a line, which must read here as they do there. */
if (process.env.READ) {
  const { readFileSync } = await import("node:fs");
  const lines = readFileSync(process.env.READ, "utf8").trim().split("\n");
  const good = raws
    .map((r) => parseSave(r, "portal", PUBLISHED))
    .filter((s): s is SpSave => !!s);
  if (lines.length !== good.length)
    throw new Error(`${lines.length} saves, not ${good.length}`);
  lines.forEach((l, i) => {
    const back = parseSave(JSON.parse(l), "portal", PUBLISHED);
    if (canonical(back) !== canonical(good[i]))
      throw new Error(`save ${i} reads as ${canonical(back)}`);
  });
  console.log(`${lines.length} saves written by Rust read the same`);
}

// ─── Text ───

const numbers = [
  0,
  -0,
  0.1,
  1e21,
  1.5e-7,
  123456789012345680000,
  5e-324,
  1.7976931348623157e308,
  0.000001,
  1e-7,
  100,
  -2.5,
  1 / 3,
  2 ** 53,
  0.6863945126533508,
];
const bits = new DataView(new ArrayBuffer(8));
for (let i = 0; i < 400; i++) {
  if (i % 4 === 0) numbers.push(f((rnd() - 0.5) * 10 ** int(-6, 9)));
  else if (i % 4 === 1) numbers.push(int(-1e6, 1e6) / 2 ** int(0, 40));
  else if (i % 4 === 2) numbers.push(Math.round(rnd() * 1e6) / 1000);
  else {
    bits.setUint32(0, Math.floor(rnd() * 2 ** 32));
    bits.setUint32(4, Math.floor(rnd() * 2 ** 32));
    if (Number.isFinite(bits.getFloat64(0))) numbers.push(bits.getFloat64(0));
  }
}
const strips = [
  "<clr:1,2,3>Hi<I> there <",
  "  a\n\tb <sfx> c  ",
  "",
  "<a><b>",
  "a>b<c",
  "\u00a0x\ufeff y",
];
/** entities/props.ts, which does not export it. */
const propDataHealth = (kv: string): number => {
  const m = /"prop_data"\s*\{[^}]*"health"\s*"(\d+)"/i.exec(kv);
  return m ? parseInt(m[1], 10) : 0;
};
const healths = [
  '"prop_data" { "health" "5" }',
  'x "PROP_DATA"\n{ "a" "b" "Health"  "12" "health" "x" }',
  '"prop_data" { } "health" "9"',
  "",
  '"prop_data" { "health" "1" "health" "2" }',
];
writeFixture(process.argv[2], {
  files: Object.fromEntries(
    names.map((k) => [k, Buffer.from(FILES[k]).toString("base64")]),
  ),
  captions,
  models: MODELS,
  materials: MATERIALS,
  surfaces: SURFACE_NAMES,
  scenes: [...SCENE_PATHS, "sub/b.vcd", "x/scenes/e.vcd", "none.vcd"],
  tokens: TOKENS,
  variants,
  texts,
  saves,
  published: PUBLISHED,
  numbers: numbers.map((n) => [n, String(n), n.toFixed(6), n.toFixed(1)]),
  classes: spRegisteredClassnames(),
  strips: strips.map((s) => [s, stripCaptionTags(s)]),
  healths: healths.map((s) => [s, propDataHealth(s)]),
  paths: ["A\\b.mdl", "models/x.mdl", "Models/X"].map((p) => [
    p,
    normalizeModelPath(p),
  ]),
});
