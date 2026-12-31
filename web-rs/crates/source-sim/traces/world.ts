/**
 * Records the TypeScript `GameWorld` running a made map of logic entities wired to each other, for
 * `tests/world_traces.rs`. Run with `web-rs/crates/source-sim/traces/run.sh world`.
 */
import "../../../../lib/tf2-game/sim/entities/logic";
import { MASK_SOLID } from "../../../../lib/tf2-game/core/constants";
import { emptyTrace } from "../../../../lib/tf2-game/core/types";
import { BspEntity } from "../../../../lib/tf2-game/formats/keyvalues";
import {
  boxBrush,
  BoxWorld,
} from "../../../../lib/tf2-game/sim/__fixtures__/box-world";
import { formatFloat } from "../../../../lib/tf2-game/sim/entities/base";
import { GameWorld } from "../../../../lib/tf2-game/sim/world";
import { hashNumbers, hashString, rng, writeFixture } from "./record";

const INPUTS: Record<string, string[]> = {
  logic_relay: [
    "Trigger",
    "Enable",
    "Disable",
    "Toggle",
    "CancelPending",
    "Kill",
    "FireUser1",
  ],
  logic_case: ["InValue", "PickRandom"],
  logic_compare: ["SetValue", "SetValueCompare", "SetCompareValue", "Compare"],
  logic_branch: ["SetValue", "SetValueTest", "Toggle", "ToggleTest", "Test"],
  logic_multicompare: ["InValue", "CompareIntegers"],
  math_counter: [
    "Add",
    "Subtract",
    "Multiply",
    "Divide",
    "SetValue",
    "SetValueNoFire",
    "SetHitMax",
    "SetHitMin",
    "GetValue",
    "Enable",
    "Disable",
  ],
  math_remap: ["InValue", "Enable", "Disable"],
  logic_timer: [
    "Enable",
    "Disable",
    "Toggle",
    "FireTimer",
    "RefireTime",
    "ResetTimer",
    "LowerRandomBound",
    "UpperRandomBound",
    "AddToTimer",
    "SubtractFromTimer",
  ],
  game_text: ["Display", "SetText"],
  game_text_tf: ["Display"],
  game_end: ["EndGame"],
  info_target: [
    "Kill",
    "KillHierarchy",
    "SetParent",
    "ClearParent",
    "SetTeam",
    "Alpha",
    "Color",
    "DisableDraw",
    "EnableDraw",
    "Skin",
    "SetHealth",
    "AddHealth",
    "RemoveHealth",
    "AddOutput",
    "FireUser2",
  ],
  logic_auto: ["FireUser1"],
};
const OUTPUTS: Record<string, string[]> = {
  logic_relay: ["OnTrigger", "OnSpawn", "OnUser1"],
  logic_case: ["OnCase01", "OnCase02", "OnCase03", "OnDefault"],
  logic_compare: ["OnEqualTo", "OnNotEqualTo", "OnGreaterThan", "OnLessThan"],
  logic_branch: ["OnTrue", "OnFalse"],
  logic_multicompare: ["OnEqual", "OnNotEqual"],
  math_counter: ["OutValue", "OnHitMin", "OnHitMax", "OnGetValue"],
  math_remap: ["OutValue"],
  logic_timer: ["OnTimer", "OnTimerHigh", "OnTimerLow"],
  logic_auto: ["OnMapSpawn", "OnMultiNewMap", "OnNewGame"],
  info_target: ["OnUser2"],
  game_text: [],
  game_text_tf: [],
  game_end: [],
};

function valueHash(v: unknown): number {
  if (typeof v === "boolean") return hashNumbers([1, +v]);
  if (typeof v === "number") return hashNumbers([2, v]);
  if (typeof v === "string") return hashNumbers([3, hashString(v)]);
  if (Array.isArray(v)) return hashNumbers([5, v.length, ...v.map(valueHash)]);
  const o = v as Record<string, unknown>;
  if (Object.keys(o).length === 3 && typeof o.x === "number")
    return hashNumbers([4, o.x, o.y as number, o.z as number]);
  return hashNumbers([
    6,
    ...Object.keys(o)
      .filter((k) => o[k] !== undefined)
      .sort()
      .flatMap((k) => [hashString(k), valueHash(o[k])]),
  ]);
}

function run(seed: number) {
  const r = rng(seed * 31 + 7);
  const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
  const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;
  const classes = Object.keys(INPUTS);
  const n = 36;
  const names: string[] = [];
  const kinds: string[] = [];
  for (let i = 0; i < n; i++) {
    const cls =
      i < classes.length
        ? classes[i]!
        : pick(classes.filter((c) => c !== "game_end" || r() < 0.2));
    kinds.push(cls);
    names.push(r() < 0.15 && i > 3 ? names[int(0, i - 1)]! : `e${i}`);
  }
  const value = () =>
    pick([
      "",
      "0",
      "1",
      "2",
      "3",
      "7",
      "-4",
      "0.5",
      "1.5",
      "100.25",
      "1000000",
      "0.00001234",
      "abc",
      "Red",
      "12abc",
      "9999999",
      "123456.5",
    ]);
  const target = () =>
    pick([
      ...names,
      "!self",
      "!activator",
      "!caller",
      "e1*",
      "logic_branch",
      "math_*",
      "nobody",
      "",
    ]);
  const props: [string, string][][] = [[["classname", "worldspawn"]]];
  for (let i = 0; i < n; i++) {
    const cls = kinds[i]!;
    const p: [string, string][] = [
      ["classname", cls],
      ["targetname", names[i]!],
    ];
    if (r() < 0.2)
      p.push(["origin", `${int(-200, 200)} ${int(-200, 200)} ${int(0, 100)}`]);
    if (r() < 0.1)
      p.push(["angles", `${int(-90, 90)} ${int(-180, 180)} ${int(-10, 10)}`]);
    if (r() < 0.1) p.push(["spawnflags", String(pick([1, 2, 3]))]);
    if (cls === "logic_relay" && r() < 0.2) p.push(["StartDisabled", "1"]);
    if (cls === "logic_auto" && r() < 0.2) p.push(["globalstate", "x"]);
    if (cls === "logic_case")
      p.push(["Case01", "1"], ["Case02", "red"], ["case03", value()]);
    if (cls === "logic_compare")
      p.push(["InitialValue", value()], ["CompareValue", value()]);
    if (cls === "logic_branch") p.push(["InitialValue", pick(["0", "1"])]);
    if (cls === "logic_multicompare" && r() < 0.5)
      p.push(["IntegerValue", pick(["0", "1"])]);
    if (cls === "math_counter") {
      p.push(["startvalue", value()]);
      if (r() < 0.6) p.push(["min", value()], ["max", value()]);
      if (r() < 0.1) p.push(["StartDisabled", "1"]);
    }
    if (cls === "math_remap")
      p.push(
        ["in1", "0"],
        ["in2", pick(["10", "1"])],
        ["out1", value()],
        ["out2", value()],
      );
    if (cls === "logic_timer") {
      p.push(["RefireTime", pick(["0", "0.1", "0.5", "2"])]);
      if (r() < 0.3)
        p.push(
          ["UseRandomTime", "1"],
          ["LowerRandomBound", "0.05"],
          ["UpperRandomBound", "0.9"],
        );
      if (r() < 0.2) p.push(["StartDisabled", "1"]);
    }
    if (cls === "game_text")
      p.push(["message", "hi\\nthere"], ["holdtime", "3"], ["fadein", "0.5"]);
    if (cls === "game_text_tf")
      p.push(
        ["message", "go"],
        ["icon", "ico"],
        ["display_to_team", pick(["0", "2", "3"])],
      );
    if (cls === "info_target" && r() < 0.5) p.push(["parentname", pick(names)]);
    const outs = OUTPUTS[cls]!;
    for (let k = outs.length ? int(0, 4) : 0; k > 0; k--) {
      const to = int(0, n - 1);
      const tname = r() < 0.8 ? names[to]! : target();
      const input = pick(
        INPUTS[kinds[to]!]!.filter(
          (x) => (x !== "Kill" && x !== "KillHierarchy") || r() < 0.1,
        ),
      );
      if (!input) continue;
      const parameter =
        input === "AddOutput" ? "targetname renamed" : r() < 0.5 ? "" : value();
      p.push([
        pick(outs),
        [
          tname,
          input,
          parameter,
          pick(["0", "0", "0.015", "0.1", "1.3"]),
          pick(["-1", "-1", "1", "3", ""]),
        ].join(r() < 0.1 ? "\x1b" : ","),
      ]);
    }
    props.push(p);
  }
  const loopForever = seed % 2 === 0;
  const world = new GameWorld({
    collision: new BoxWorld([
      boxBrush({ x: -512, y: -512, z: -64 }, { x: 512, y: 512, z: 0 }),
    ]),
    entities: props.map((p) => new BspEntity(p)),
    options: { seed: seed * 101, rules: { loopForever } },
  });

  const pokes: unknown[][] = [];
  const hashes: number[] = [];
  const tr = emptyTrace();
  for (let t = 0; t < 700; t++) {
    while (r() < 0.25) {
      const i = int(0, n - 1);
      const kind = int(0, 9);
      let poke: unknown[];
      const live = world.entities.filter(
        (e): e is NonNullable<typeof e> => !!e && !e.removed && e.id > 32,
      );
      if (kind < 7) {
        const input = pick(
          INPUTS[kinds[i]!]!.filter(
            (x) => (x !== "Kill" && x !== "KillHierarchy") || r() < 0.05,
          ),
        );
        if (!input) continue;
        const v =
          input === "AddOutput"
            ? pick(["OnUser2 e1:Trigger::0.5:2", "health 55", "teamnum 3"])
            : input === "SetParent"
              ? pick(names)
              : value();
        poke = [t, 0, names[i]!, input, v, pick([0, 0, 0.05, 0.3])];
        world.io.addEvent(names[i]!, input, v, poke[5] as number, null, null);
      } else if (kind === 7 && live.length) {
        const e = pick(live);
        poke = [
          t,
          1,
          e.id,
          int(-100, 100),
          int(-100, 100),
          int(0, 60),
          int(-180, 180),
          int(-90, 90),
        ];
        e.origin.x = poke[3] as number;
        e.origin.y = poke[4] as number;
        e.origin.z = poke[5] as number;
        e.angles.y = poke[6] as number;
        e.angles.x = poke[7] as number;
      } else if (kind === 8 && live.length) {
        const e = pick(live);
        poke = [t, 2, e.id, int(4, 40)];
        const s = poke[3] as number;
        e.solid = 2;
        e.setSize({ x: -s, y: -s, z: 0 }, { x: s, y: s, z: 2 * s });
      } else {
        poke = [
          t,
          3,
          int(-200, 200),
          int(-200, 200),
          int(0, 80),
          int(-200, 200),
          int(-200, 200),
          int(0, 80),
          int(0, 24),
        ];
      }
      pokes.push(poke);
      if (poke[1] === 3) {
        const [, , a, b, c, d, e, f, h] = poke as number[];
        world.traceHull(
          { x: a!, y: b!, z: c! },
          { x: d!, y: e!, z: f! },
          { x: -h!, y: -h!, z: 0 },
          { x: h!, y: h!, z: h! },
          MASK_SOLID,
          null,
          tr,
        );
        hashes.push(
          hashNumbers([
            tr.fraction,
            tr.endPos.x,
            tr.endPos.y,
            tr.endPos.z,
            tr.plane.normal.x,
            tr.plane.normal.y,
            tr.plane.normal.z,
            +tr.startSolid,
            +tr.allSolid,
            tr.entity,
          ]),
        );
      }
    }
    world.step();
    const out: number[] = [];
    for (const e of world.drainEvents()) out.push(valueHash(e));
    for (const e of world.entities) {
      if (!e || e.removed) continue;
      const s = e as unknown as Record<string, unknown>;
      out.push(
        e.id,
        e.serial,
        hashString(e.classname),
        hashString(e.targetname),
        e.origin.x,
        e.origin.y,
        e.origin.z,
        e.angles.x,
        e.angles.y,
        e.angles.z,
        e.effects,
        e.team,
        e.renderAlpha,
        e.renderColor,
        e.skin,
        e.health,
        e.nextThink,
        e.parent,
      );
      for (const k of [
        "value",
        "min",
        "max",
        "disabled",
        "waitForRefire",
        "inValue",
        "compareValue",
        "refireTime",
        "enabled",
        "upDownState",
        "message",
      ]) {
        const x = s[k];
        if (typeof x === "number" || typeof x === "boolean") out.push(+x);
        else if (typeof x === "string") out.push(hashString(x));
      }
    }
    out.push(world.io.pending.length, world.rules.state, +world.rules.gameOver);
    hashes.push(hashNumbers(out));
  }
  return { seed: seed * 101, loopForever, entities: props, pokes, hashes };
}

const floats = [
  0,
  1,
  -1,
  0.5,
  100,
  123456.5,
  1000000,
  999999.5,
  0.0001,
  0.00001,
  1.0000005,
  2.5e-7,
  -1234567.89,
  100000.5,
  0.1 + 0.2,
  1 / 3,
  9999995,
  1e21,
];
const r = rng(5);
for (let i = 0; i < 2000; i++)
  floats.push(
    (r() - 0.5) * 10 ** Math.floor(r() * 18 - 7),
    Math.floor(r() * 4e6) / 2,
  );
writeFixture(process.argv[2]!, {
  runs: Array.from({ length: 16 }, (_, i) => run(i + 1)),
  floats: floats.map((v) => [v, formatFloat(v)]),
});
