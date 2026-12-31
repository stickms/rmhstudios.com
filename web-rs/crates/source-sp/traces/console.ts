/** The console's server half on a small world: random commands with good and bad arguments, and what it says. */
import { SpServerConsole } from "../../../../lib/sp-game/console/sp-server";
import { SpWorld } from "../../../../lib/sp-game/world/sp-world";
import { rng, writeFixture } from "../../source-sim/traces/record";
import { box, buildBsp, room, type MapSpec } from "./map";
import { FakeAssets, GAME } from "./game";
import { canonical, hashText, stateText } from "./state";

const RUNS = Number(process.env.RUNS ?? 4);
const LINES = Number(process.env.LINES ?? 150);
const DETAIL = !!process.env.DETAIL;
const NAMES = [
  "kill",
  "explode",
  "status",
  "getpos",
  "save",
  "load",
  "changelevel",
  "map",
  "noclip",
  "god",
  "buddha",
  "NoTarget",
  "impulse",
  "give",
  "setpos",
  "setang",
  "hurtme",
  "ent_fire",
  "portal_place",
  "sv_cheats",
  "host_timescale",
  "sv_portal_placement_never_fail",
  "nope",
  "tf_bot_add",
];

const runs = [];
for (let run = 0; run < RUNS; run++) {
  const rnd = rng(400 + run);
  const int = (lo: number, hi: number) =>
    lo + Math.floor(rnd() * (hi - lo + 1));
  const pick = <T>(l: readonly T[]): T => l[Math.floor(rnd() * l.length)];
  const game = run % 2 ? "hl2" : "portal";
  const map: MapSpec = {
    materials: [
      ["a/wall", 0],
      ["a/noportal", 0],
    ],
    models: [
      [...room(256, 256), box([80, -40, 0], [120, 40, 60], 1)],
      [box([-30, -4, -30], [30, 4, 30])],
    ],
    entities: [
      [["classname", "worldspawn"]],
      [
        ["classname", "info_player_start"],
        ["origin", "0 0 1"],
      ],
      [
        ["classname", "func_door"],
        ["targetname", "door"],
        ["model", "*1"],
        ["origin", "0 120 31"],
        ["movedir", "-90 0 0"],
        ["OnOpen", "counter\x1bAdd\x1b1\x1b0\x1b-1"],
      ],
      [
        ["classname", "math_counter"],
        ["targetname", "counter"],
        ["OutValue", "door\x1bAddOutput\x1b\x1b0\x1b-1"],
      ],
      [
        ["classname", "prop_physics"],
        ["targetname", "crate"],
        ["model", "models/crate.mdl"],
        ["origin", "-90 0 20"],
      ],
      [
        ["classname", "npc_citizen"],
        ["origin", "0 -120 1"],
      ],
    ],
  };
  const arg = (name: string): Array<string | number | boolean> => {
    const n = (lo: number, hi: number) =>
      rnd() < 0.5 ? int(lo, hi) : String(int(lo * 10, hi * 10) / 10);
    if (rnd() < 0.12)
      return pick([
        ["x"],
        [""],
        ["1", "2", "3", "4", "5", "6", "7", "8"],
        [true],
        ["\u0001"],
        ["9".repeat(70)],
        [NaN],
        ["1e3"],
        [".5", "-.5e1"],
        ["99999", "0"],
        ["", "2"],
        [1, 2, 3, 4, 5, 6, 7, 8, 9],
      ] as never[]);
    if (name === "changelevel" || name === "map")
      return [pick(["one", "two", "three", "Bad Name"])];
    if (name === "impulse") return [pick([101, "101", 100, 300])];
    if (name === "give")
      return [
        pick([
          "item_suit",
          "item_battery",
          "item_healthkit",
          "ITEM_HEALTHVIAL",
          "weapon_portalgun",
          "sword",
        ]),
      ];
    if (name === "setpos")
      return [n(-200, 200), n(-200, 200), n(0, 180)].slice(0, int(2, 3));
    if (name === "setang")
      return [n(-120, 120), n(-180, 180), 0].slice(0, int(2, 3));
    if (name === "hurtme") return rnd() < 0.3 ? [] : [n(-30, 60)];
    if (name === "ent_fire")
      return [
        pick([
          "door",
          "Door",
          "!picker",
          "!self",
          "crate",
          "npc_citizen",
          "nobody",
          "bad name",
        ]),
        pick(["Open", "Toggle", "Close", "Skin", "Break", "FireUser1"]),
        pick(["", "3", "a b"]),
        pick([0, 0.2, "1"]),
      ].slice(0, int(1, 4));
    if (name === "portal_place")
      return rnd() < 0.5
        ? [int(0, 1)]
        : [
            int(0, 1),
            ...pick([
              ["-255.9", "0", "100", "0", "0", "0"],
              ["60", "60", "0.1", "-90", "0", "0"],
              ["1", "2"],
            ]),
          ];
    if (/^sv_|^host/.test(name))
      return rnd() < 0.2
        ? []
        : [pick(["1", "1", 1, "0", "0.25", "true", "50", "0.123456"])];
    return rnd() < 0.1 ? ["extra"] : [];
  };
  const make = () =>
    SpWorld.create({
      game,
      mapName: "made",
      bsp: buildBsp(map),
      assets: new FakeAssets(game),
      seed: 5,
    });
  let said: string[] = [];
  const console_ = new SpServerConsole(game, {
    print: (t, l) => said.push(`${l}: ${t}`),
    cvar: (k, v) => said.push(`${k}=${v}`),
    changeLevel: (m) => (said.push(`load ${m}`), m !== "two"),
    maps: () => ["one", "two"],
    setViewAngles: (a) => said.push(`angles ${canonical(a)}`),
  });
  let w = await make();
  console_.bind(w);
  const lines: unknown[] = [];
  const hashes: number[] = [];
  const texts: string[] = [];
  for (let i = 0; i < LINES; i++) {
    let name = pick(NAMES);
    let args = arg(name.toLowerCase());
    if (i === 3 || rnd() < 0.06) [name, args] = ["sv_cheats", ["1"]];
    // A new level now and then: the toggles go on.
    const fresh = rnd() < 0.03;
    if (fresh) {
      w = await make();
      console_.bind(w);
    }
    said = [];
    const known = console_.execute(name, args);
    const again = rnd() < 0.05;
    if (again) console_.replicateAll();
    for (let t = 0; t < 4; t++) w.step(null);
    const text = [
      `${known} ${console_.timescale} ${console_.cheats} ${console_.value("sv_portal_placement_never_fail")}`,
      ...said,
      stateText(w, w.drainEvents()),
    ].join("\n");
    // NaN has no JSON: null stands for it.
    lines.push([name, args, fresh, again]);
    hashes.push(hashText(text));
    if (DETAIL) texts.push(text);
  }
  runs.push({ game, map, lines, hashes, texts });
}
writeFixture(process.argv[2], { game: GAME, runs });
