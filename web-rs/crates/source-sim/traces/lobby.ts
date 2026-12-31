/**
 * Records what lib/tf2-game/net/lobby-schema.ts makes of many payloads, for `tests/lobby_traces.rs`. Run
 * with `web-rs/crates/source-sim/traces/run.sh lobby`.
 */
import * as S from "../../../../lib/tf2-game/net/lobby-schema";
import { rng, writeFixture } from "./record";

const r = rng(3);
const int = (lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1));
const pick = <T>(a: readonly T[]): T => a[int(0, a.length - 1)]!;

const text = () =>
  pick([
    "",
    "a",
    "hello there",
    "ABC234",
    "ABCI23",
    "abc234",
    "A".repeat(int(1, 40)),
    "x".repeat(int(60, 66)),
    "é".repeat(int(30, 34)),
    "😀".repeat(int(15, 130)),
    "q\u0001",
    "q\u007f",
    "q\u0085",
    "y".repeat(int(250, 258)),
  ]);
const scalar = (): unknown =>
  pick([
    null,
    true,
    false,
    0,
    1,
    2,
    3,
    7,
    8,
    -1,
    1.5,
    100000,
    100001,
    5.0,
    1e300,
    text(),
    text(),
    "red",
    "auto",
    "scout",
    "random",
    "tf2",
    "csgo",
    "lock",
    "password",
    "build",
    "a_1",
    "A",
    "1a",
    "x".repeat(33),
    [],
    {},
  ]);
const keys = [
  "offset",
  "game",
  "code",
  "action",
  "locked",
  "password",
  "text",
  "teamOnly",
  "team",
  "cls",
  "menu",
  "item",
  "t",
  "command",
  "args",
  "extra",
];
function payload(): unknown {
  if (r() < 0.04) return scalar();
  const o: Record<string, unknown> = {};
  for (let n = int(0, 4); n > 0; n--) {
    const k = pick(keys);
    o[k] =
      k === "args" && r() < 0.8
        ? Array.from({ length: int(0, 10) }, () =>
            r() < 0.9 ? pick([1, "a", true, "z".repeat(64)]) : scalar(),
          )
        : scalar();
  }
  return o;
}

const schemas = {
  listRooms: S.zListRooms,
  roomDetails: S.zRoomDetails,
  roomAdmin: S.zRoomAdmin,
  chat: S.zChat,
  team: S.zTeam,
  class: S.zClass,
  voice: S.zVoice,
  ping: S.zPing,
  extraCommand: S.zExtraCommand,
};
const cases: unknown[] = [];
// Payloads shaped for each schema, then random ones.
const shaped: Record<keyof typeof schemas, () => unknown> = {
  listRooms: () => ({ offset: scalar(), game: pick(["tf2", "csgo", "x", 1]) }),
  roomDetails: () => ({ code: text() }),
  roomAdmin: () => ({
    action: pick(["lock", "password", "kick"]),
    locked: pick([true, false, 1]),
    password: text(),
  }),
  chat: () =>
    r() < 0.5 ? { text: text() } : { text: text(), teamOnly: scalar() },
  team: () => ({ team: pick(["red", "blue", "spectator", "auto", "Red"]) }),
  class: () => ({ cls: pick(["scout", "heavy", "random", "civilian"]) }),
  voice: () => ({ menu: int(-1, 3), item: pick([0, 7, 8, 1.5, -1]) }),
  ping: () => ({ t: scalar() }),
  extraCommand: () => ({
    command: pick([
      "build",
      "a_1",
      "A",
      "1a",
      "x".repeat(32),
      "x".repeat(33),
      "",
    ]),
    args: Array.from({ length: int(0, 9) }, () =>
      r() < 0.9
        ? pick([1, "a", true, "z".repeat(64), "z".repeat(65)])
        : scalar(),
    ),
  }),
};
for (const [name, schema] of Object.entries(schemas)) {
  for (let i = 0; i < 300; i++) {
    const input = i < 200 ? shaped[name as keyof typeof schemas]() : payload();
    // The wire is JSON: compare what arrives.
    const wire = JSON.parse(JSON.stringify(input)) as unknown;
    const got = schema.safeParse(wire);
    cases.push([name, wire, got.success ? got.data : null]);
  }
}
writeFixture(process.argv[2]!, cases);
