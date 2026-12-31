/** Made-up game files: models, materials, scenes and captions, as JSON that both sides read. */
import type {
  SpAssets,
  SpMaterialInfo,
  SpModelInfo,
} from "../../../../lib/sp-game/assets";
import { SurfacePropsTable } from "../../../../lib/sp-game/physics/surface-props";
import type { VcdScene } from "../../../../lib/sp-game/formats/scene-image";
import type { SpGame } from "../../../../lib/sp-game/constants";
import { boxPoints } from "../../../../lib/tf2-game/world/convex";
import { SURFACES } from "./map";

const v = (x: number, y: number, z: number) => ({ x, y, z });
type Ev = [cycle: number, event: number, name: string, options: string];
const seq = (
  name: string,
  activity: string,
  frames: number,
  looping = false,
  groundSpeed = 0,
  events: Ev[] = [],
) => ({
  name,
  activity,
  flags: looping ? 1 : 0,
  looping,
  fps: 30,
  frames,
  duration: Math.max((frames - 1) / 30, 0.015),
  events: events.map(([cycle, event, name, options]) => ({
    cycle,
    event,
    name,
    options,
  })),
  groundSpeed,
});
const model = (
  lo: number[],
  hi: number[],
  sequences: unknown[],
  hulls: number[][] | null,
  extra: Record<string, unknown> = {},
  keyValues = "",
) => ({
  mins: v(lo[0], lo[1], lo[2]),
  maxs: v(hi[0], hi[1], hi[2]),
  surfaceProp: "metal",
  sequences,
  attachments: ["eyes", "muzzle"],
  keyValues,
  physics: hulls && {
    hulls,
    mass: 20,
    damping: 0.1,
    rotDamping: 0.2,
    inertia: 1.5,
    surfaceProp: "wood_crate",
    massCenter: v(0, 0, 0),
    ...extra,
  },
});
const cube = (s: number) => Array.from(boxPoints(v(-s, -s, -s), v(s, s, s)));
const human = [
  seq("idle_all", "ACT_IDLE", 61, true),
  seq("walk_all", "ACT_WALK", 31, true, 73.5),
  seq("run_all", "ACT_RUN", 21, true, 188.25),
  seq("wave", "ACT_SIGNAL", 41, false, 0, [
    [0.25, 1003, "", "2"],
    [0.5, 1100, "", "FireUser1"],
    [0.75, 0, "SCRIPT_EVENT_FIREEVENT", "3"],
  ]),
  seq("sit", "ACT_SIT", 51, true),
  seq("open_door", "", 26, false, 0, [
    [0.1, 1003, "", "1"],
    [0.9, 5004, "", "x"],
  ]),
];

export const MODELS: Record<string, ReturnType<typeof model>> = {
  "models/actor.mdl": model([-13, -13, 0], [13, 13, 72], human, null),
  "models/crate.mdl": model(
    [-16, -16, -16],
    [16, 16, 16],
    [],
    [cube(16)],
    {},
    '"prop_data" { "base" "Wooden.Medium" "health" "40" }',
  ),
  "models/metal_box.mdl": model(
    [-18.5, -18.5, -18.5],
    [18.5, 18.5, 18.5],
    [],
    [cube(18.5)],
    { surfaceProp: "metal_box", mass: 40 },
  ),
  "models/can.mdl": model(
    [-4, -4, -6],
    [4, 4, 6],
    [],
    [Array.from(boxPoints(v(-4, -4, -6), v(4, 4, 6)))],
    { mass: 1, inertia: 1 },
  ),
  "models/table.mdl": model(
    [-30, -20, 0],
    [30, 20, 40],
    [],
    [
      Array.from(boxPoints(v(-30, -20, 34), v(30, 20, 40))),
      Array.from(boxPoints(v(-4, -4, 0), v(4, 4, 34))),
    ],
    { mass: 60 },
  ),
  "models/heavy.mdl": model(
    [-24, -24, 0],
    [24, 24, 60],
    [],
    [Array.from(boxPoints(v(-24, -24, 0), v(24, 24, 60)))],
    { mass: 300 },
  ),
  "models/lamp.mdl": model(
    [-6, -6, 0],
    [6, 6, 50],
    [
      seq("off", "", 1),
      seq("swing", "", 46, true),
      seq("open", "ACT_OPEN", 31),
      seq("close", "ACT_CLOSE", 31),
    ],
    null,
  ),
  "models/machine.mdl": model(
    [-20, -20, 0],
    [20, 20, 80],
    [
      seq("idle", "", 31, true),
      seq("down", "", 11),
      seq("up", "", 11),
      seq("open", "", 31),
      seq("close", "", 31),
    ],
    [Array.from(boxPoints(v(-20, -20, 0), v(20, 20, 80)))],
  ),
  "models/door.mdl": model(
    [-2, 0, 0],
    [2, 48, 100],
    [],
    [Array.from(boxPoints(v(-2, 0, 0), v(2, 48, 100)))],
    { mass: 80 },
  ),
};

const MATERIALS: Record<string, Partial<SpMaterialInfo>> = {
  "a/wall": { surfaceProp: "" },
  "a/ice": { surfaceProp: "ice" },
  "a/metal": { surfaceProp: "metal" },
  "a/noportal": { surfaceProp: "metal", noportal: true },
  "a/ladder": { surfaceProp: "ladder" },
};

/** A scene's event as the scene image gives it. */
const ev = (
  type: number,
  start: number,
  end: number,
  actor = "",
  param1 = "",
  param2 = "",
  more: Record<string, unknown> = {},
) => ({
  type,
  name: `e${type}`,
  start,
  end,
  param1,
  param2,
  param3: "",
  actor,
  channel: "",
  ccToken: "",
  ccType: 0,
  loopCount: 0,
  active: true,
  resumeCondition: false,
  ...more,
});

export const SCENES = {
  "scenes/talk.vcd": {
    events: [
      ev(5, 0.1, 1.2, "!target1", "npc.hello", "", { ccToken: "greet" }),
      ev(3, 0.2, 0.9, "!target1", "!player"),
      ev(6, 0.3, 0.8, "npc_citizen", "wave"),
      ev(9, 0.5, -1, "", "1"),
      ev(5, 0.6, 1.5, "!target2", "npc.plain"),
      ev(9, 1.6, -1, "", "x"),
    ],
    actors: ["!target1", "!target2"],
    duration: 1.6,
  },
  "scenes/walk.vcd": {
    events: [
      ev(4, 0, 0.5, "!target1", "!target3", "Run"),
      ev(7, 0.4, 1, "!target2", "sit"),
      ev(8, 0.5, 1.4, "!target2", "!target1"),
      ev(12, 1.2, -1, "", "0.35", "", { loopCount: 2 }),
      ev(9, 1.3, -1, "", "4"),
    ],
    actors: [],
    duration: 1.4,
  },
  "scenes/stop.vcd": {
    events: [
      ev(1, 0, 1),
      ev(5, 0, 0, "!player", "npc.me"),
      ev(14, 0.3, -1),
      ev(9, 0.4, -1, "", "2"),
    ],
    actors: [],
    duration: 1,
  },
};
export const CAPTIONS: Record<string, string> = {
  greet: "<clr:255,100,100><I>Hello<I> there.<cr>Sit.",
  "npc.plain": "<sfx>[steps]<len:2.5>",
  "npc.me": "Me",
};

export const GAME = {
  surfaces: SURFACES,
  models: MODELS,
  materials: MATERIALS,
  scenes: SCENES,
  captions: CAPTIONS,
};

export class FakeAssets implements SpAssets {
  readonly surfaceProps = new SurfacePropsTable();
  private readonly models = new Map<string, SpModelInfo>();
  constructor(readonly game: SpGame) {
    this.surfaceProps.addFile(SURFACES);
    for (const [path, m] of Object.entries(MODELS))
      this.models.set(path, {
        path,
        ...m,
        physics: m.physics && {
          ...m.physics,
          hulls: m.physics.hulls.map((h) => new Float32Array(h)),
        },
      } as SpModelInfo);
  }
  /** Any other model is a person, but for `missing`. */
  model(path: string): SpModelInfo | null {
    const key = path.replace(/\\/g, "/").toLowerCase();
    if (key.includes("missing") || key === "") return null;
    return this.models.get(key) ?? this.models.get("models/actor.mdl")!;
  }
  material(name: string): SpMaterialInfo {
    return {
      surfaceProp: "",
      noportal: false,
      nodraw: false,
      sky: false,
      ...MATERIALS[name.toLowerCase()],
    };
  }
  scene(path: string): VcdScene | null {
    return (SCENES as unknown as Record<string, VcdScene>)[path] ?? null;
  }
  caption(token: string): string | null {
    return CAPTIONS[token] ?? null;
  }
}
