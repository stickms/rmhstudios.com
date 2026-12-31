/**
 * Whole worlds, tick by tick: a room with entities of random classes, keys, names and connections, a player who
 * walks, jumps, uses, throws and shoots portals at random, and inputs fired at random. Each run is of one part
 * of the game (`PARTS`), and the last part takes entities of every other.
 */
import { SpWorld } from "../../../../lib/sp-game/world/sp-world";
import type { TransitionData } from "../../../../lib/sp-game/level/transition";
import { rng, writeFixture } from "../../source-sim/traces/record";
import { box, buildBsp, ramp, room, type BrushSpec, type MapSpec } from "./map";
import { FakeAssets, GAME } from "./game";
import { hashText, stateText } from "./state";

type Kv = [string, string];
interface Cls {
  /** Extra keys. */
  kv?: () => Kv[];
  brush?: () => BrushSpec[];
  inputs?: string[];
  outputs?: string[];
  flags?: number[];
  /** Units over the floor. */
  up?: number;
  /** How many of it at most. */
  max?: number;
}

const RUNS = Number(process.env.RUNS ?? 9);
const TICKS = Number(process.env.TICKS ?? 260);
const FIRST = Number(process.env.FIRST ?? 0);
/** Keeps the text of one run, or of `all`. */
const DETAIL = process.env.DETAIL ?? "";
/** Counts what happened, to see that the runs reach it. */
const seen: Record<string, number> = ((
  globalThis as { seen?: Record<string, number> }
).seen ??= {});
const detailed = (run: number) => DETAIL === "all" || DETAIL === String(run);
const ONLY = process.env.PART;

let rnd = rng(1);
const range = (lo: number, hi: number) => lo + rnd() * (hi - lo);
const int = (lo: number, hi: number) => Math.floor(range(lo, hi + 1));
const pick = <T>(l: readonly T[]): T => l[Math.floor(rnd() * l.length)];
const some = (p: number) => rnd() < p;
const r1 = (v: number) => String(Math.round(v * 10) / 10);
const kv = (o: Record<string, string | number | null>): Kv[] =>
  Object.entries(o)
    .filter(([, v]) => v !== null)
    .map(([k, v]) => [k, String(v)]);
const maybe = (p: number, v: string | number): string | number | null =>
  some(p) ? v : null;

let names: string[] = [];
const name = () => pick(names);
const any = () =>
  some(0.1)
    ? pick(["!player", "!self", "nobody", "", "n1*", "!activator"])
    : name();
const block =
  (x: number, y: number, z: number, contents = 1) =>
  () => [box([-x, -y, -z], [x, y, z], int(0, 2), contents)];
const volume = () => {
  const s = int(24, 120);
  return [box([-s, -int(24, 120), -40], [s, int(24, 120), 60], 0, 1)];
};
const cases = () =>
  kv(
    Object.fromEntries(
      Array.from({ length: int(0, 6) }, (_, i) => [
        `Case0${i + 1}`,
        pick(["1", "2", "3", "a", " 4", "1.0"]),
      ]),
    ),
  );
const num = () =>
  pick(["0", "1", "2", "3", "-1", "0.5", "10", "100", "", "x", "1e2"]);

const LOGIC: Record<string, Cls> = {
  logic_auto: {
    flags: [0, 1],
    outputs: ["OnMapSpawn", "OnNewGame", "OnMapTransition", "OnLoadGame"],
    kv: () => kv({ globalstate: maybe(0.3, "gordon") }),
  },
  logic_relay: {
    flags: [0, 1, 2, 3],
    inputs: ["Trigger", "Enable", "Disable", "Toggle", "CancelPending"],
    outputs: ["OnTrigger", "OnSpawn"],
    kv: () => kv({ StartDisabled: maybe(0.3, int(0, 1)) }),
  },
  logic_timer: {
    flags: [0, 1],
    inputs: [
      "Enable",
      "Disable",
      "Toggle",
      "RefireTime",
      "ResetTimer",
      "FireTimer",
      "AddToTimer",
      "SubtractFromTimer",
      "LowerRandomBound",
      "UpperRandomBound",
    ],
    outputs: ["OnTimer", "OnTimerHigh", "OnTimerLow"],
    kv: () =>
      kv({
        RefireTime: r1(range(0, 1.5)),
        UseRandomTime: int(0, 1),
        LowerRandomBound: r1(range(0, 0.5)),
        UpperRandomBound: r1(range(0.4, 1.5)),
        StartDisabled: maybe(0.3, 1),
      }),
  },
  logic_case: {
    inputs: ["InValue", "PickRandom", "PickRandomShuffle"],
    outputs: ["OnCase01", "OnCase02", "OnCase03", "OnCase04", "OnDefault"],
    kv: cases,
  },
  logic_branch: {
    inputs: ["SetValue", "SetValueTest", "Toggle", "ToggleTest", "Test"],
    outputs: ["OnTrue", "OnFalse"],
    kv: () => kv({ InitialValue: maybe(0.5, int(0, 1)) }),
  },
  math_counter: {
    inputs: [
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
    outputs: ["OutValue", "OnHitMin", "OnHitMax", "OnGetValue"],
    kv: () =>
      kv({
        min: maybe(0.5, int(-5, 0)),
        max: maybe(0.5, int(1, 9)),
        startvalue: r1(range(-3, 3)),
        StartDisabled: maybe(0.1, 1),
      }),
  },
  math_remap: {
    inputs: ["InValue", "Enable", "Disable"],
    outputs: ["OutValue"],
    kv: () =>
      kv({
        in1: maybe(0.7, int(-2, 2)),
        in2: maybe(0.7, int(1, 5)),
        out1: int(-10, 10),
        out2: r1(range(-9, 99)),
        StartDisabled: maybe(0.1, 1),
      }),
  },
  env_global: {
    inputs: [
      "TurnOn",
      "TurnOff",
      "Toggle",
      "Remove",
      "SetCounter",
      "AddToCounter",
      "GetCounter",
    ],
    outputs: ["OutCounter"],
    flags: [0, 1],
    kv: () =>
      kv({
        globalstate: pick(["gordon", "Suit_no", ""]),
        initialstate: int(0, 2),
      }),
  },
  logic_autosave: {
    inputs: ["Save", "SaveDangerous", "SetMinHitpointsThreshold"],
    kv: () => kv({ MinimumHitPoints: maybe(0.5, 50) }),
  },
  point_template: {
    inputs: ["ForceSpawn"],
    outputs: ["OnEntitySpawned"],
    flags: [0, 1, 2, 3],
    kv: () => kv({ Template01: name(), Template02: maybe(0.5, name()) }),
  },
  env_entity_maker: {
    inputs: ["ForceSpawn", "ForceSpawnAtEntityOrigin"],
    outputs: ["OnEntitySpawned", "OnEntityFailedSpawn"],
    flags: [0, 1, 4],
    up: 60,
    kv: () =>
      kv({
        EntityTemplate: name(),
        PostSpawnDirection: "-20 40 0",
        PostSpawnSpeed: int(0, 300),
        angles: `0 ${int(0, 359)} 0`,
      }),
  },
  point_teleport: {
    inputs: ["Teleport"],
    up: 20,
    kv: () => kv({ target: any(), angles: `0 ${int(0, 359)} 0` }),
    flags: [0, 1],
  },
  point_clientcommand: { inputs: ["Command"] },
  ai_speechfilter: { inputs: ["Enable"] },
  info_target: { inputs: ["Skin", "Color", "Alpha", "AddOutput"] },
  info_nothing: {},
  filter_activator_name: {
    inputs: ["TestActivator"],
    outputs: ["OnPass", "OnFail"],
    kv: () =>
      kv({
        filtername: pick(["!player", "n3", "n1*"]),
        Negated: maybe(0.5, 1),
      }),
  },
  filter_activator_class: {
    inputs: ["TestActivator"],
    outputs: ["OnPass", "OnFail"],
    kv: () =>
      kv({
        filterclass: pick(["player", "prop_physics", "npc_*"]),
        Negated: maybe(0.3, 1),
      }),
  },
  filter_multi: {
    inputs: ["TestActivator"],
    outputs: ["OnPass", "OnFail"],
    kv: () =>
      kv({
        FilterType: int(0, 1),
        Filter01: name(),
        Filter02: name(),
        Negated: maybe(0.3, 1),
      }),
  },
};
const TOUCH = [
  "OnStartTouch",
  "OnEndTouch",
  "OnTrigger",
  "OnStartTouchAll",
  "OnEndTouchAll",
];
const trig =
  (extra: () => Record<string, string | number | null> = () => ({})) =>
  () =>
    kv({
      StartDisabled: maybe(0.2, 1),
      filtername: maybe(0.25, name()),
      wait: maybe(0.5, r1(range(-1, 1))),
      ...extra(),
    });
const TF = [1, 1, 1, 3, 8, 9, 64, 0x400, 11];
const TRIGGERS: Record<string, Cls> = {
  trigger_multiple: {
    brush: volume,
    up: 40,
    flags: TF,
    inputs: [
      "Enable",
      "Disable",
      "Toggle",
      "TouchTest",
      "EndTouch",
      "StartTouch",
    ],
    outputs: TOUCH,
    kv: trig(),
  },
  trigger_once: {
    brush: volume,
    up: 40,
    flags: TF,
    inputs: ["Enable", "Disable", "Toggle"],
    outputs: TOUCH,
    kv: trig(),
  },
  trigger_hurt: {
    brush: volume,
    up: 40,
    flags: TF,
    inputs: ["Enable", "Disable", "SetDamage"],
    outputs: [...TOUCH, "OnHurt", "OnHurtPlayer"],
    kv: trig(() => ({
      damage: int(-5, 40),
      damagetype: pick([0, 32, 16384]),
      damagemodel: int(0, 1),
      damagecap: 20,
    })),
  },
  trigger_push: {
    brush: volume,
    up: 40,
    flags: [...TF, 129],
    inputs: ["Enable", "Disable", "Toggle"],
    outputs: TOUCH,
    kv: trig(() => ({
      speed: int(0, 500),
      pushdir: `${pick([0, -90, -45])} ${int(0, 359)} 0`,
    })),
  },
  trigger_teleport: {
    brush: volume,
    up: 40,
    flags: TF,
    max: 2,
    inputs: ["Enable", "Disable"],
    outputs: TOUCH,
    kv: trig(() => ({ target: name(), landmark: maybe(0.4, name()) })),
  },
  trigger_look: {
    brush: volume,
    up: 40,
    flags: [1, 129],
    inputs: ["Enable", "Disable"],
    outputs: [...TOUCH, "OnTimeout"],
    kv: trig(() => ({
      target: name(),
      FieldOfView: maybe(0.5, "0.5"),
      LookTime: maybe(0.7, "0.2"),
      timeout: maybe(0.4, "1"),
    })),
  },
  trigger_wind: {
    brush: volume,
    up: 40,
    flags: [64, 8],
    inputs: ["Enable", "Disable"],
    outputs: TOUCH,
    kv: trig(() => ({ Speed: int(50, 400), angles: `0 ${int(0, 359)} 0` })),
  },
  trigger_transition: { brush: volume, up: 40, max: 2 },
  trigger_changelevel: {
    brush: volume,
    up: 40,
    flags: [0, 2],
    max: 1,
    inputs: ["ChangeLevel"],
    outputs: ["OnChangeLevel"],
    kv: () => kv({ map: "next_map", landmark: name() }),
  },
  info_landmark: { max: 2 },
  info_teleport_destination: {
    up: 20,
    kv: () => kv({ angles: `0 ${int(0, 359)} 0` }),
  },
};
const DOOR = [
  "OnOpen",
  "OnClose",
  "OnFullyOpen",
  "OnFullyClosed",
  "OnBlockedOpening",
  "OnBlockedClosing",
  "OnLockedUse",
];
const dir = () =>
  pick(["0 0 0", "-90 0 0", "0 90 0", "90 0 0", "0 45 0", "-30 200 0"]);
const breakable = () =>
  kv({ health: maybe(0.8, int(1, 60)), material: int(0, 9), spawnflags: null });
const BRUSH: Record<string, Cls> = {
  func_brush: {
    brush: block(30, 20, 40),
    up: 41,
    inputs: [
      "Enable",
      "Disable",
      "Toggle",
      "SetExcluded",
      "SetInvert",
      "Alpha",
    ],
    kv: () =>
      kv({
        Solidity: maybe(0.5, int(0, 2)),
        StartDisabled: maybe(0.3, 1),
        excludednpc: maybe(0.2, "player"),
        invert_exclusion: maybe(0.2, 1),
      }),
  },
  func_illusionary: { brush: block(20, 20, 20), up: 41, inputs: ["Enable"] },
  func_clip_vphysics: {
    brush: block(50, 10, 40),
    up: 41,
    inputs: ["Enable", "Disable"],
    kv: () => kv({ StartDisabled: maybe(0.3, 1) }),
  },
  func_door: {
    brush: block(40, 8, 50),
    up: 51,
    flags: [0, 1, 32, 256, 1024, 2048, 4096, 32 + 256],
    inputs: ["Open", "Close", "Toggle", "Lock", "Unlock", "SetSpeed"],
    outputs: DOOR,
    kv: () =>
      kv({
        movedir: dir(),
        speed: int(20, 400),
        wait: pick([-1, 0, 0.5, 2]),
        lip: int(0, 10),
        dmg: maybe(0.4, int(1, 20)),
        forceclosed: maybe(0.2, 1),
        spawnpos: maybe(0.3, 1),
        noise1: maybe(0.5, "Door.Move"),
        noise2: maybe(0.5, "Door.Stop"),
        locked_sound: "Door.Locked",
      }),
  },
  func_movelinear: {
    brush: block(30, 30, 6),
    up: 7,
    inputs: ["Open", "Close", "SetPosition", "SetSpeed"],
    outputs: DOOR,
    flags: [0, 8],
    kv: () =>
      kv({
        movedir: "-90 0 0",
        speed: int(20, 200),
        movedistance: int(40, 160),
        startposition: maybe(0.3, "0.5"),
      }),
  },
  func_door_rotating: {
    brush: () => [box([-4, 0, -50], [4, 48, 50], 2)],
    up: 51,
    flags: [0, 2, 1, 32, 64, 128, 256, 256 + 32, 16],
    inputs: ["Open", "Close", "Toggle", "Lock", "Unlock", "SetSpeed"],
    outputs: DOOR,
    kv: () =>
      kv({
        distance: int(30, 180),
        speed: int(30, 300),
        wait: pick([-1, 0.5, 2]),
        dmg: maybe(0.4, 5),
      }),
  },
  func_button: {
    brush: block(6, 12, 12),
    up: 44,
    flags: [0, 1, 1024, 1025, 256, 1024 + 32, 2048 + 1024, 512],
    inputs: ["Press", "PressIn", "PressOut", "Lock", "Unlock"],
    outputs: ["OnPressed", "OnIn", "OnOut", "OnUseLocked", "OnDamaged"],
    kv: () =>
      kv({
        movedir: dir(),
        speed: int(10, 80),
        wait: pick([-1, 0.4, 1]),
        lip: int(0, 4),
        health: maybe(0.3, 5),
        sounds: int(0, 3),
        locked_sound: int(0, 2),
      }),
  },
  func_rotating: {
    brush: () => [box([-60, -8, -8], [60, 8, 8], 1)],
    up: 20,
    flags: [0, 1, 2, 3, 4, 5, 8, 9, 64, 65],
    inputs: [
      "Start",
      "Stop",
      "Toggle",
      "Reverse",
      "SetSpeed",
      "StartForward",
      "StartBackward",
    ],
    kv: () => kv({ maxspeed: int(20, 300), dmg: maybe(0.3, 2) }),
  },
  func_tracktrain: {
    brush: block(48, 48, 8),
    up: 20,
    flags: [0, 2, 512, 8, 16],
    inputs: [
      "StartForward",
      "StartBackward",
      "Stop",
      "Resume",
      "Toggle",
      "Reverse",
      "SetSpeed",
      "SetSpeedReal",
      "SetSpeedDir",
      "SetMaxSpeed",
      "TeleportToPathTrack",
    ],
    outputs: ["OnStart"],
    kv: () =>
      kv({
        target: pick(["t1", "t2", "t3"]),
        startspeed: int(50, 300),
        speed: maybe(0.6, int(50, 200)),
        height: maybe(0.5, 4),
        orientationtype: int(0, 3),
        dmg: maybe(0.3, 3),
        MoveSound: maybe(0.3, "Train.Move"),
        StopSound: maybe(0.3, "Train.Stop"),
      }),
  },
  func_train: {
    brush: block(32, 32, 6),
    up: 20,
    inputs: ["Start", "Stop", "Toggle", "SetSpeed"],
    flags: [0],
    kv: () => kv({ target: pick(["c1", "c2"]), speed: int(40, 200), dmg: 1 }),
  },
  func_breakable: {
    brush: block(24, 4, 30),
    up: 31,
    inputs: ["Break", "SetHealth", "AddHealth", "RemoveHealth"],
    outputs: ["OnBreak", "OnHealthChanged"],
    flags: [0, 1, 2],
    kv: breakable,
  },
  func_physbox: {
    brush: block(14, 14, 14),
    up: 60,
    inputs: ["Wake", "Sleep", "EnableMotion", "DisableMotion", "Break"],
    flags: [0, 8, 0x200, 256],
    outputs: ["OnBreak", "OnHealthChanged"],
    kv: () =>
      kv({
        massScale: maybe(0.5, r1(range(0.1, 3))),
        material: int(0, 6),
        health: maybe(0.4, 30),
        motiondisabled: maybe(0.1, 1),
      }),
  },
  func_useableladder: {
    up: 0,
    max: 1,
    inputs: ["Enable", "Disable", "ForcePlayerToGetOn"],
    kv: () => kv({ point0: "-200 -300 0", point1: "-200 -300 200" }),
  },
};
const PROP_OUT = [
  "OnPlayerPickup",
  "OnPhysGunPickup",
  "OnPhysGunDrop",
  "OnPhysGunPunt",
  "OnPlayerUse",
  "OnAwakened",
  "OnBreak",
  "OnHealthChanged",
];
const PMODELS = [
  "models/crate.mdl",
  "models/metal_box.mdl",
  "models/can.mdl",
  "models/table.mdl",
  "models/heavy.mdl",
  "Models\\Can.mdl",
];
const propKv = () =>
  kv({
    model: some(0.05) ? "models/missing.mdl" : pick(PMODELS),
    massScale: maybe(0.2, r1(range(0.1, 4))),
    inertiaScale: maybe(0.2, 2),
    health: maybe(0.2, 15),
    angles: `${int(-40, 40)} ${int(0, 359)} ${int(-40, 40)}`,
    skin: maybe(0.2, 2),
  });
const phys = {
  up: 70,
  flags: [0, 0, 1, 4, 8, 256, 512, 8 + 256, 64],
  inputs: [
    "EnableMotion",
    "DisableMotion",
    "Wake",
    "Sleep",
    "Break",
    "Skin",
    "EnablePickup",
    "DisablePickup",
    "SetHealth",
    "PhysDamageScale",
  ],
  outputs: PROP_OUT,
  kv: propKv,
};
const PROPS: Record<string, Cls> = {
  prop_physics: phys,
  prop_physics_override: phys,
  prop_dynamic: {
    inputs: [
      "SetAnimation",
      "SetDefaultAnimation",
      "SetPlaybackRate",
      "Enable",
      "Disable",
      "EnableCollision",
      "DisableCollision",
      "SetBodyGroup",
      "TurnOn",
      "TurnOff",
    ],
    outputs: ["OnAnimationDone"],
    kv: () =>
      kv({
        model: pick([
          "models/lamp.mdl",
          "models/machine.mdl",
          "models/machine.mdl",
          "models/missing.mdl",
        ]),
        solid: maybe(0.7, pick([0, 2, 6])),
        DefaultAnim: maybe(0.5, pick(["idle", "swing", "nothing"])),
        StartDisabled: maybe(0.2, 1),
        angles: `0 ${int(0, 359)} 0`,
      }),
    flags: [0, 256],
  },
  prop_door_rotating: {
    inputs: [
      "Open",
      "OpenAwayFrom",
      "Close",
      "Toggle",
      "Lock",
      "Unlock",
      "SetRotationDistance",
      "SetSpeed",
    ],
    outputs: DOOR,
    flags: [0, 2048, 8192, 32768],
    kv: () =>
      kv({
        model: "models/door.mdl",
        distance: int(45, 120),
        speed: int(50, 300),
        opendir: int(0, 2),
        returndelay: pick([-1, 0, 0.5, 2]),
        forceclosed: maybe(0.3, 1),
        spawnpos: int(0, 3),
        ajarangles: "0 20 0",
        soundopen: "D.Open",
        soundclose: maybe(0.5, "D.Close"),
        soundmove: maybe(0.5, "D.Move"),
        soundlocked: "D.Lock",
        angles: `0 ${int(0, 359)} 0`,
      }),
  },
  item_suitcharger: {
    up: 40,
    kv: () => kv({ model: "models/machine.mdl" }),
    outputs: ["OutRemainingCharge", "OnEmpty", "OnPlayerUse"],
  },
  item_healthcharger: { up: 40, outputs: ["OutRemainingCharge", "OnEmpty"] },
  phys_ballsocket: {
    up: 90,
    max: 2,
    kv: () => kv({ attach1: name(), attach2: maybe(0.6, name()) }),
  },
  phys_hinge: {
    up: 90,
    max: 2,
    kv: () =>
      kv({
        attach1: name(),
        attach2: maybe(0.5, name()),
        hingeaxis: `${int(-200, 200)} ${int(-200, 200)} 200`,
      }),
  },
  phys_lengthconstraint: {
    up: 150,
    max: 2,
    kv: () =>
      kv({
        attach1: name(),
        attach2: maybe(0.4, name()),
        attachpoint: `${int(-200, 200)} ${int(-200, 200)} 200`,
        addlength: int(0, 40),
      }),
  },
  phys_thruster: {
    inputs: ["Activate", "Deactivate", "Scale"],
    up: 60,
    flags: [0, 1, 2, 3],
    kv: () =>
      kv({
        attach1: name(),
        force: int(100, 5000),
        angles: `${pick([-90, 0, -45])} ${int(0, 359)} 0`,
      }),
  },
};
const ENV: Record<string, Cls> = {
  ambient_generic: {
    inputs: [
      "PlaySound",
      "StopSound",
      "ToggleSound",
      "Volume",
      "FadeIn",
      "FadeOut",
      "Pitch",
    ],
    flags: [0, 1, 16, 32, 48],
    kv: () =>
      kv({
        message: maybe(0.95, pick(["Amb.Wind", "amb/hum.wav", "*loop.wav"])),
        health: int(0, 10),
        pitch: int(50, 200),
        radius: maybe(0.7, 900),
        SourceEntityName: maybe(0.3, name()),
      }),
  },
  env_soundscape: {
    up: 40,
    inputs: ["Enable", "Disable", "ToggleSoundscape"],
    kv: () =>
      kv({
        soundscape: pick(["hall", "yard", "room"]),
        radius: pick([-1, 200, 500]),
        StartDisabled: maybe(0.2, 1),
      }),
  },
  env_fade: {
    inputs: ["Fade"],
    outputs: ["OnBeginFade"],
    flags: [0, 1, 2, 4, 8, 9],
    kv: () =>
      kv({
        duration: 2,
        holdtime: maybe(0.5, 1),
        rendercolor: "10 20 30",
        renderamt: maybe(0.5, 200),
      }),
  },
  env_shake: {
    inputs: ["StartShake", "StopShake", "Amplitude", "Frequency"],
    flags: [0, 1, 4, 8],
    kv: () =>
      kv({ amplitude: 8, duration: 2, frequency: 40, radius: maybe(0.5, 700) }),
  },
  env_message: {
    inputs: ["ShowMessage"],
    outputs: ["OnShowMessage"],
    flags: [0, 1, 2],
    kv: () =>
      kv({ message: "CHAPTER1", messagesound: maybe(0.5, "Msg.Sound") }),
  },
  game_text: {
    inputs: ["Display", "SetText"],
    flags: [0, 1],
    kv: () =>
      kv({
        message: "Text here",
        color: "1 2 3",
        color2: maybe(0.5, "9 8 7"),
        effect: int(0, 2),
        channel: int(0, 4),
        x: "0.5",
        y: maybe(0.5, "0.2"),
      }),
  },
  env_hudhint: {
    inputs: ["ShowHudHint", "HideHudHint"],
    kv: () => kv({ message: "#hint" }),
  },
  env_zoom: { inputs: ["Zoom", "UnZoom"], kv: () => kv({ FOV: 30, Rate: 2 }) },
  env_credits: { inputs: ["RollCredits", "ShowLogo", "RollOutroCredits"] },
  point_viewcontrol: {
    inputs: ["Enable", "Disable"],
    up: 90,
    flags: [0, 1, 2, 4, 8, 12, 64],
    max: 1,
    kv: () =>
      kv({
        target: maybe(0.6, name()),
        wait: r1(range(0.2, 2)),
        moveto: maybe(0.4, "c1"),
        speed: 100,
        acceleration: 500,
        deceleration: 500,
        angles: "20 45 0",
      }),
  },
  script_intro: {
    inputs: [
      "Activate",
      "Deactivate",
      "SetCameraViewEntity",
      "SetBlendMode",
      "SetFOV",
      "FadeTo",
    ],
    max: 1,
  },
  env_physexplosion: {
    inputs: ["Explode"],
    outputs: ["OnPushedPlayer"],
    up: 10,
    flags: [0, 1, 2, 3, 8, 16],
    kv: () => kv({ magnitude: int(10, 300), radius: int(0, 300) }),
  },
  env_physimpact: {
    inputs: ["Impact"],
    up: 30,
    flags: [0, 1, 2, 4],
    kv: () =>
      kv({
        magnitude: int(10, 200),
        distance: 400,
        angles: `${int(-10, 40)} ${int(0, 359)} 0`,
      }),
  },
  env_spark: {
    inputs: ["SparkOnce", "StartSpark", "StopSpark", "ToggleSpark"],
    kv: () =>
      kv({ MaxDelay: maybe(0.7, r1(range(0, 1))), Magnitude: int(1, 5) }),
    flags: [0, 64, 128],
  },
  light: {
    inputs: ["TurnOn", "TurnOff", "Toggle", "SetPattern", "FadeToPattern"],
    flags: [0, 1],
  },
  env_sprite: {
    inputs: ["ShowSprite", "HideSprite", "ToggleSprite", "Color"],
    flags: [0, 1],
    kv: () => kv({ model: "sprites/glow.vmt", rendermode: 5, renderamt: 100 }),
  },
  env_beam: { inputs: ["TurnOn", "TurnOff", "Toggle"], flags: [0, 1] },
  env_texturetoggle: {
    inputs: ["IncrementTextureIndex", "SetTextureIndex"],
    kv: () => kv({ target: name() }),
  },
  env_fog_controller: {
    inputs: ["TurnOn", "TurnOff", "SetColor"],
    kv: () => kv({ fogenable: 1 }),
  },
  info_particle_system: {
    inputs: ["Start", "Stop"],
    kv: () => kv({ start_active: maybe(0.5, 1), effect_name: "smoke" }),
  },
  keyframe_rope: { kv: () => kv({ NextKey: name() }) },
};
const PORTAL_KV = () => ({
  PortalTwo: int(0, 1),
  Activated: maybe(0.8, 1),
  LinkageGroupID: pick([0, 0, 1]),
});
const WALLS: Array<[string, string]> = [
  ["-255.9 40 100", "0 0 0"],
  ["255.9 -60 80", "0 180 0"],
  ["20 255.9 70", "0 270 0"],
  ["60 30 0.1", "-90 0 0"],
  ["-90 -40 0.1", "-90 30 0"],
  ["0 0 379.9", "90 0 0"],
  ["-255.9 -80 120", "0 0 20"],
];
const PORTAL: Record<string, Cls> = {
  prop_portal: {
    max: 5,
    inputs: ["SetActivatedState", "Fizzle", "NewLocation", "SetLinkageGroupId"],
    outputs: [
      "OnPlayerTeleportFromMe",
      "OnPlayerTeleportToMe",
      "OnEntityTeleportFromMe",
      "OnEntityTeleportToMe",
      "OnPlacedSuccessfully",
    ],
    kv: () => {
      const [o, a] = pick(WALLS);
      return kv({ origin: o, angles: a, ...PORTAL_KV() });
    },
  },
  weapon_portalgun: {
    max: 2,
    up: 10,
    outputs: ["OnPlayerPickup"],
    inputs: ["FirePortal1", "FirePortal2", "ChargePortal1"],
    kv: () =>
      kv({
        CanFirePortal1: maybe(0.5, 1),
        CanFirePortal2: maybe(0.8, 1),
        parentname: maybe(0.1, name()),
        angles: `0 ${int(0, 359)} 0`,
      }),
  },
  trigger_portal_cleanser: {
    brush: volume,
    up: 40,
    flags: [64, 9],
    max: 1,
    inputs: ["Enable", "Disable", "Toggle"],
    outputs: ["OnFizzle", "OnDissolve", "OnDissolveBox", "OnStartTouch"],
    kv: () => kv({ StartDisabled: maybe(0.7, 1) }),
  },
  func_portal_detector: {
    brush: volume,
    up: 40,
    inputs: ["Enable", "Disable", "Toggle"],
    outputs: [
      "OnStartTouchPortal",
      "OnStartTouchPortal1",
      "OnStartTouchPortal2",
      "OnStartTouchLinkedPortal",
      "OnStartTouchBothLinkedPortals",
      "OnEndTouchPortal",
      "OnEndTouchPortal1",
      "OnEndTouchPortal2",
    ],
    kv: () =>
      kv({ StartDisabled: maybe(0.3, 1), LinkageGroupID: maybe(0.5, 0) }),
  },
  func_noportal_volume: {
    brush: volume,
    up: 40,
    max: 1,
    inputs: ["Activate", "Deactivate", "Toggle"],
  },
  func_portal_bumper: {
    brush: volume,
    up: 40,
    max: 1,
    inputs: ["Activate", "Deactivate"],
  },
  point_energy_ball_launcher: {
    up: 90,
    max: 2,
    inputs: ["LaunchBall"],
    outputs: ["OnPostSpawnBall"],
    flags: [0, 1, 2],
    kv: () =>
      kv({
        minspeed: int(100, 400),
        maxspeed: int(400, 600),
        ballcount: int(1, 3),
        ballradius: maybe(0.5, 12),
        ballrespawntime: maybe(0.7, r1(range(0, 2))),
        BallLifetime: maybe(0.5, int(1, 6)),
        MinLifeAfterPortal: 2,
        launchconenoise: int(0, 30),
        angles: `${int(-20, 20)} ${int(0, 359)} 0`,
      }),
  },
  filter_combineball_type: { kv: () => kv({ balltype: 0 }) },
  prop_physics: { ...phys, kv: () => kv({ model: "models/metal_box.mdl" }) },
  trigger_multiple: TRIGGERS.trigger_multiple,
  func_brush: BRUSH.func_brush,
  logic_relay: LOGIC.logic_relay,
};
const ACTOR_IN = [
  "StartScripting",
  "StopScripting",
  "SetHealth",
  "Wake",
  "Sleep",
  "StartPatrolling",
  "SetFollowTarget",
  "SetTargetEntity",
  "SetAngry",
  "Ragdoll",
  "SetReadinessLow",
  "InspectTargetPhoto",
  "FlyAway",
];
const npc: Cls = {
  inputs: ACTOR_IN,
  outputs: [
    "OnDamaged",
    "OnDeath",
    "OnPlayerUse",
    "OnPushedPlayer",
    "OnCupCopped",
  ],
  flags: [0, 4, 512, 16384, 4096, 128],
  up: 2,
  kv: () =>
    kv({
      angles: `0 ${int(0, 359)} 0`,
      health: maybe(0.3, 20),
      model: maybe(0.3, "models/actor.mdl"),
    }),
};
const AI: Record<string, Cls> = {
  npc_citizen: npc,
  npc_metropolice: { ...npc, max: 2 },
  generic_actor: npc,
  npc_combine_camera: {
    ...npc,
    up: 150,
    max: 1,
    inputs: ["Toggle", "Enable", "Disable", "SetAngry", "Ragdoll"],
  },
  npc_barney: {
    ...npc,
    kv: () => kv({ spawnflags: null, angles: "0 90 0" }),
    flags: [2048, 2048 + 4],
    max: 2,
  },
  logic_choreographed_scene: {
    inputs: ["Start", "Pause", "Resume", "Cancel", "Reload"],
    outputs: [
      "OnStart",
      "OnCompletion",
      "OnCanceled",
      "OnTrigger1",
      "OnTrigger2",
      "OnTrigger4",
    ],
    kv: () =>
      kv({
        SceneFile: pick([
          "scenes/talk.vcd",
          "scenes\\Walk.vcd",
          "scenes/stop.vcd",
          "scenes/none.vcd",
        ]),
        target1: name(),
        target2: name(),
        target3: name(),
      }),
  },
  scripted_sequence: {
    inputs: [
      "BeginSequence",
      "BeginSequence",
      "MoveToPosition",
      "CancelSequence",
    ],
    outputs: [
      "OnBeginSequence",
      "OnEndSequence",
      "OnCancelSequence",
      "OnCancelFailedSequence",
      "OnScriptEvent01",
      "OnScriptEvent02",
      "OnScriptEvent03",
    ],
    flags: [0, 4, 16, 20, 256],
    up: 2,
    kv: () =>
      kv({
        m_iszEntity: pick([name(), name(), "npc_citizen"]),
        m_fMoveTo: maybe(0.9, int(0, 5)),
        m_iszIdle: maybe(0.4, "sit"),
        m_iszEntry: maybe(0.3, "open_door"),
        m_iszPlay: maybe(0.8, "wave"),
        m_iszPostIdle: maybe(0.3, "sit"),
        m_iszNextScript: maybe(0.3, name()),
        m_bLoopActionSequence: maybe(0.1, 1),
        angles: `0 ${int(0, 359)} 0`,
      }),
  },
  aiscripted_schedule: {
    inputs: ["StartSchedule", "StopSchedule"],
    outputs: ["OnSucceed", "OnFail"],
    kv: () => kv({ m_iszEntity: name(), goalent: name(), schedule: int(1, 6) }),
  },
  ai_goal_actbusy: {
    inputs: [
      "Activate",
      "ForceNPCToActBusy",
      "ForceThisNPCToActBusy",
      "ForceThisNPCToLeave",
    ],
    outputs: ["OnNPCStartedBusy", "OnNPCLeft", "OnNPCFinishedBusy"],
    kv: () => kv({ actor: name(), busysearchrange: maybe(0.3, 100) }),
  },
  ai_goal_actbusy_queue: {
    inputs: [
      "Activate",
      "MoveQueueUp",
      "ForceNPCToActBusy",
      "ForceThisNPCToLeave",
    ],
    outputs: ["OnNPCStartedLeavingQueue", "OnNPCLeftQueue"],
    kv: () =>
      kv({
        actor: name(),
        node01: name(),
        node02: name(),
        leaving_goal: maybe(0.7, name()),
      }),
  },
  ai_goal_police: {
    inputs: ["Activate", "EnableKnockOut", "DisableKnockOut"],
    outputs: [
      "OnFirstWarning",
      "OnSecondWarning",
      "OnLastWarning",
      "OnKnockOut",
    ],
    flags: [0, 2],
    kv: () =>
      kv({ policeradius: int(100, 400), policetarget: maybe(0.5, name()) }),
  },
  ai_script_conditions: {
    inputs: ["Enable", "Disable"],
    outputs: ["OnConditionsSatisfied"],
    kv: () =>
      kv({
        StartDisabled: maybe(0.7, int(0, 1)),
        Actor: maybe(0.7, name()),
        PlayerActorProximity: maybe(0.7, 300),
        Target: maybe(0.5, name()),
        PlayerTargetProximity: maybe(0.5, 200),
        RequiredTime: maybe(0.5, "0.5"),
      }),
  },
  npc_maker: {
    inputs: [
      "Spawn",
      "Enable",
      "Disable",
      "Toggle",
      "SetMaxChildren",
      "AddMaxChildren",
      "SetMaxLiveChildren",
    ],
    outputs: ["OnSpawnNPC", "OnAllSpawned"],
    up: 2,
    kv: () =>
      kv({
        StartDisabled: maybe(0.7, int(0, 1)),
        MaxNPCCount: pick([-1, 1, 3]),
        MaxLiveChildren: int(1, 3),
        SpawnFrequency: maybe(0.6, r1(range(0.3, 2))),
        NPCType: maybe(0.7, "npc_citizen"),
        NPCTargetname: maybe(0.6, name()),
        DestinationGroup: maybe(0.4, name()),
      }),
  },
  npc_template_maker: {
    inputs: ["Spawn", "Enable", "Disable"],
    outputs: ["OnSpawnNPC", "OnAllSpawned"],
    up: 2,
    kv: () =>
      kv({
        StartDisabled: 0,
        MaxNPCCount: 3,
        MaxLiveChildren: 2,
        SpawnFrequency: maybe(0.6, "0.8"),
        TemplateName: name(),
        NPCTargetname: maybe(0.5, name()),
      }),
  },
  info_node_hint: {
    outputs: ["OnNPCStartedUsing"],
    kv: () => kv({ angles: `0 ${int(0, 359)} 0` }),
  },
};
const PARTS: Record<string, Record<string, Cls>> = {
  logic: LOGIC,
  brush: BRUSH,
  triggers: {
    ...TRIGGERS,
    prop_physics: phys,
    logic_relay: LOGIC.logic_relay,
    filter_activator_name: LOGIC.filter_activator_name,
    filter_activator_class: LOGIC.filter_activator_class,
    filter_multi: LOGIC.filter_multi,
  },
  props: PROPS,
  env: { ...ENV, prop_physics: phys },
  portal: PORTAL,
  ai: AI,
};
PARTS.all = Object.assign({}, ...Object.values(PARTS));

const COMMON = [
  "Kill",
  "FireUser1",
  "FireUser2",
  "SetParent",
  "ClearParent",
  "KillHierarchy",
  "AddOutput",
  "DisableDraw",
  "EnableDraw",
  "Alpha",
  "Nonsense",
];

function level(part: string): {
  map: MapSpec;
  inputs: unknown[][];
  cmds: number[][];
} {
  const classes = PARTS[part];
  const ents: Kv[][] = [];
  const models: BrushSpec[][] = [
    [
      ...room(256, 380, 0),
      box([60, 120, 0], [160, 200, 16], 2),
      box([-200, 60, 0], [-160, 100, 40], 3),
      ramp([-60, -220, 0], [100, -140, 60], int(0, 2)),
    ],
  ];
  const count = part === "all" ? 45 : 26;
  names = Array.from({ length: Math.round(count * 0.8) }, (_, i) => `n${i}`);
  const made: Array<{ cls: string; name: string; c: Cls; kv: Kv[] }> = [];
  const much = new Map<string, number>();
  while (made.length < count) {
    const cls = pick(Object.keys(classes));
    const c = classes[cls];
    if ((much.get(cls) ?? 0) >= (c.max ?? 99)) continue;
    much.set(cls, (much.get(cls) ?? 0) + 1);
    made.push({
      cls,
      name: some(0.9)
        ? some(0.85) && names[made.length]
          ? names[made.length]
          : name()
        : "",
      c,
      kv: [],
    });
  }
  const classOf = (n: string) => made.find((m) => m.name === n)?.c;
  const valueOf = (input: string): string =>
    input === "AddOutput"
      ? pick([
          "OnUser1 !self:FireUser2::0.1:1",
          "origin 0 0 50",
          "skin 3",
          "OnUser2 n1:Kill::0.5:-1",
          "targetname n2",
        ])
      : /Parent|Target|AwayFrom|Entity|ThisNPC|TeleportToPath|View/.test(input)
        ? any()
        : input === "ForceNPCToActBusy"
          ? `${name()} ${pick(["", name()])} ${pick(["", "teleport"])}`
          : input === "NewLocation"
            ? pick(WALLS).join(" ")
            : /Animation/.test(input)
              ? pick(["open", "close", "idle", "swing", "none"])
              : input === "Command"
                ? "echo hello"
                : input === "SetText"
                  ? "New text"
                  : input === "Color" || input === "SetColor"
                    ? "10 200 30"
                    : num();
  const input = (target: string): [string, string] => {
    const c = classOf(target);
    const i = c?.inputs?.length && !some(0.12) ? pick(c.inputs) : pick(COMMON);
    return [
      i,
      some(0.35) &&
      !/Parent|AddOutput|NewLocation|Animation|TeleportTo|Speed|SetPosition|SetMax|NPCTo/.test(
        i,
      )
        ? ""
        : valueOf(i),
    ];
  };
  for (const m of made) {
    const at = m.c.up ?? 1;
    const out: Kv[] = [
      ["classname", m.cls],
      ["origin", `${int(-210, 210)} ${int(-210, 210)} ${at}`],
    ];
    if (m.name) out.push(["targetname", m.name]);
    if (m.c.flags && some(0.85))
      out.push(["spawnflags", String(pick(m.c.flags))]);
    if (m.c.brush) {
      out.push(["model", `*${models.length}`]);
      models.push(m.c.brush());
    }
    for (const [k, v] of m.c.kv?.() ?? []) {
      const i = out.findIndex(([q]) => q === k);
      if (i >= 0) out[i] = [k, v];
      else out.push([k, v]);
    }
    if (some(0.12) && !/portal|npc|trigger/.test(m.cls))
      out.push(["parentname", name()]);
    for (const o of [...(m.c.outputs ?? []), "OnUser1", "OnUser2"])
      for (let k = some(0.6) ? int(0, 2) : 0; k > 0; k--) {
        const t = any();
        const [i, v] = input(t);
        out.push([
          o,
          [
            t,
            i,
            v.replace(/,/g, " "),
            pick(["0", "0", "0.1", "0.5", "1.5"]),
            pick(["-1", "-1", "1", "2"]),
          ].join("\x1b"),
        ]);
      }
    ents.push(out);
  }
  ents.unshift([
    ["classname", "worldspawn"],
    ["world_mins", "-400 -400 -64"],
  ]);
  ents.push([
    ["classname", "info_player_start"],
    ["origin", `${int(-100, 100)} ${int(-100, 40)} 1`],
    ["angles", `0 ${int(0, 359)} 0`],
  ]);
  if (part === "brush" || part === "all" || part === "env") {
    const path = (
      n: string,
      next: string,
      o: string,
      more: Kv[] = [],
    ): Kv[] => [
      ["classname", n[0] === "t" ? "path_track" : "path_corner"],
      ["targetname", n],
      ["target", next],
      ["origin", o],
      ...more,
    ];
    ents.push(
      path("t1", "t2", "-180 -180 30", [
        ["OnPass", `${name()}\x1bFireUser1\x1b\x1b0\x1b-1`],
      ]),
      path("t2", "t3", "0 -200 30", [
        ["speed", "120"],
        ["altpath", "t4"],
        ["spawnflags", some(0.3) ? "1" : "0"],
      ]),
      path("t3", "t4", "180 -100 60", [["spawnflags", some(0.3) ? "8" : "0"]]),
      path("t4", some(0.5) ? "t1" : "", "0 0 40"),
      path("c1", "c2", "100 100 30", [
        ["wait", "0.3"],
        ["speed", "90"],
      ]),
      path("c2", "c1", "-100 150 60"),
    );
    for (const t of ["t2", "t3"]) names.push(t);
  }
  const inputs: unknown[][] = [];
  for (let i = 0; i < TICKS / 5; i++) {
    const t = some(0.93) ? name() : any();
    inputs.push([
      int(1, TICKS),
      t,
      ...input(t),
      some(0.2) ? 0.3 : 0,
      some(0.6) ? 1 : 0,
    ]);
  }
  inputs.sort((p, q) => (p[0] as number) - (q[0] as number));
  // ticks, forward, side, up, buttons (pressed on the first tick only: `tap`), yaw speed, pitch, impulse
  const cmds: number[][] = [];
  for (let t = 0; t < TICKS;) {
    const n = int(3, 40);
    t += n;
    const hold =
      (some(0.12) ? 2 : 0) |
      (some(0.1) ? 4 : 0) |
      (some(0.2) ? 1 << 17 : 0) |
      (some(0.05) ? 1 << 18 : 0);
    const tap =
      (some(0.35) ? 32 : 0) |
      (some(0.12) ? 1 : 0) |
      (some(0.12) ? 2048 : 0) |
      (some(0.15) ? 2 : 0);
    cmds.push([
      n,
      pick([450, 450, 450, 0, -450]),
      pick([0, 0, 0, 450, -450]),
      0,
      hold,
      tap,
      some(0.6) ? Math.fround(range(-4, 4)) : 0,
      Math.fround(range(-60, 70)),
      some(0.08) ? 100 : 0,
      some(0.07) ? 1 : 0,
    ]);
  }
  return {
    map: {
      materials: [
        ["a/wall", 0],
        ["a/ice", 0],
        ["a/metal", 0],
        ["a/noportal", 0],
      ],
      models,
      entities: ents,
    },
    inputs,
    cmds,
  };
}

const transitionFor = (): TransitionData => ({
  fromMap: "before",
  toMap: "here",
  landmark: "n1",
  player: {
    offset: { x: int(-40, 40), y: int(-40, 40), z: 2 },
    velocity: { x: 100, y: 0, z: 0 },
    eyeAngles: { x: 5, y: int(0, 359), z: 0 },
    ducked: some(0.3),
    health: int(20, 100),
    armor: int(0, 90),
    hasSuit: true,
    suitPower: 60,
    flashlight: some(0.5),
    portalgun: some(0.5) ? { canFire1: true, canFire2: false } : null,
  },
  entities: [
    {
      classname: "prop_physics",
      targetname: "carried",
      globalname: "",
      model: "models/can.mdl",
      offset: { x: 20, y: 30, z: 60 },
      angles: { x: 0, y: 40, z: 0 },
      velocity: { x: 10, y: 20, z: 30 },
      angularVelocity: { x: 0, y: 90, z: 0 },
      skin: 1,
      keyvalues: [
        ["classname", "prop_physics"],
        ["model", "models/can.mdl"],
        ["targetname", "carried"],
      ],
    },
  ] as never,
  globals: { gordon: 1 },
});

const parts = Object.keys(PARTS);

/** One run. A module's own counters (the numbers of templates' names) begin again with every run: see below. */
export async function record(run: number): Promise<unknown> {
  const part = ONLY ?? parts[run % parts.length];
  rnd = rng(7000 + run);
  const spec = level(part);
  const game =
    part === "portal" || (part === "all" && run % 2) ? "portal" : "hl2";
  const transition = some(0.15) ? transitionFor() : null;
  const seed = int(1, 1000);
  const armed = some(0.6);
  let w: SpWorld;
  const hashes: number[] = [];
  const texts: string[] = [];
  try {
    w = await SpWorld.create({
      game,
      mapName: "made",
      bsp: buildBsp(spec.map),
      assets: new FakeAssets(game),
      seed,
      transition: transition as never,
    });
    if (armed) {
      w.player.hasSuit = true;
      if (game === "portal")
        w.player.portalgun = { canFire1: true, canFire2: true, nextFire: 0 };
    }
    const note = () => {
      const events = w.drainEvents();
      for (const e of events) {
        const what = e.type === "effect" ? e.kind : e.type;
        seen[what] = (seen[what] ?? 0) + 1;
      }
      const p = w.player;
      const t = w.portals.lastTeleport;
      for (const [what, is] of Object.entries({
        held: p.held,
        onLadder: p.ladder,
        dead: p.dead,
        ducked: p.ducked,
        view: w.viewControl,
        rides: p.move.groundEntity > 0,
        passed: t && t.tick === w.tickCount && (t.entity === 1 ? 1 : 0),
        bodyPassed: t && t.tick === w.tickCount && t.entity !== 1,
      }))
        if (is) seen[`~${what}`] = (seen[`~${what}`] ?? 0) + 1;
      const s = stateText(w, events);
      hashes.push(hashText(s));
      if (detailed(run)) texts.push(s);
    };
    note();
    const until = Date.now() + 1500; // templates and makers that make each other
    let at = 0;
    let yaw = w.player.eyeAngles.y;
    let n = 0;
    cmds: for (const [
      ticks,
      forwardMove,
      sideMove,
      upMove,
      hold,
      tap,
      turn,
      pitch,
      impulse,
      repeat,
    ] of spec.cmds)
      for (let i = 0; i < ticks; i++) {
        n++;
        for (
          ;
          at < spec.inputs.length && (spec.inputs[at][0] as number) <= n;
          at++
        ) {
          const [, t, input, value, delay, by] = spec.inputs[at] as [
            number,
            string,
            string,
            string,
            number,
            number,
          ];
          w.fireInput(
            t,
            input,
            value,
            delay,
            by ? w.player : null,
            by ? w.player : null,
          );
        }
        yaw += turn;
        w.step(
          repeat && i
            ? null
            : {
                commandNumber: n,
                tickCount: n,
                viewAngles: { x: pitch, y: yaw, z: 0 },
                forwardMove,
                sideMove,
                upMove,
                buttons: hold | (i === 0 ? tap : 0),
                weaponSelect: 0,
                randomSeed: 0,
                ...(i === 0 && impulse ? { impulse } : {}),
              },
        );
        note();
        if (Date.now() > until) break cmds;
      }
    w.dispose();
  } catch (e) {
    console.error(
      `run ${run} (${part}): ${(e as Error).stack?.split("\n").slice(0, 4).join(" | ")}`,
    );
    if (!hashes.length) return null;
  }
  return {
    run,
    part,
    game,
    seed,
    armed,
    transition,
    ...spec,
    hashes,
    ...(detailed(run) ? { detail: texts } : {}),
  };
}

// Each run is of a module of its own, so that it does not depend on those before it.
if (!import.meta.url.includes("?")) {
  const runs: unknown[] = [];
  for (let run = FIRST; run < FIRST + RUNS; run++) {
    const own = (await import(`${import.meta.url}?${run}`)) as {
      record: typeof record;
    };
    const r = await own.record(run);
    if (r) runs.push(r);
  }
  writeFixture(process.argv[2], { game: GAME, runs });
  if (process.env.STATS) console.error(JSON.stringify(seen));
}
