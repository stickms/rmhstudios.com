/** Scenes: every page of the HUD and single files, on screens and in matches of all kinds, and files made up to be hard. */
import {
  DEFAULT_TEST_STATE,
  TF2_CLASSES,
  varsFromState,
  type TestState,
} from "@/lib/tf2-hud/fixtures";
import {
  EVENTS,
  WEAPONS,
  currentWeapon,
  gateFor,
  progressFor,
  weaponsFor,
} from "@/lib/tf2-hud/game-state";
import { mergeProps, propsFromMap } from "@/lib/tf2-hud/kv/props";
import { PAGES, resolvePage } from "@/lib/tf2-hud/pages";
import { placeholderFor } from "@/lib/tf2-hud/placeholders";
import { lowAmmo } from "@/lib/tf2-hud/play/ammo";
import {
  ANGLE_KEY,
  baseClosure,
  buildScene,
  embeddedFilesOf,
  FILL_KEY,
  hitTest,
  RING_KEY,
  TEXT_KEY,
  type SceneContext,
  type SceneEmbed,
} from "@/lib/tf2-hud/scene/build";
import { ALPHA_KEY } from "@/lib/tf2-hud/anim/style";
import { backpackGrid } from "@/lib/tf2-hud/scene/inventory";
import { classHint, isModelPanel } from "@/lib/tf2-hud/scene/model-panels";
import type { Scene } from "@/lib/tf2-hud/scene/types";
import { COND_ENVS, type CondEnvName } from "@/lib/tf2-hud/scheme/cond";
import {
  EMPTY_SCHEME,
  parseScheme,
  type Scheme,
} from "@/lib/tf2-hud/scheme/scheme";
import type { Case } from "../../../../scripts/web-rs/compare";
import { PANELS, base, dice } from "./base";

export const KEPT = 100;
type Dice = ReturnType<typeof dice>;
type Keys = Record<string, string>;
const ENVS = Object.keys(COND_ENVS) as CondEnvName[];
const CONDITIONS = [
  "if_mvm",
  "if_hybrid",
  "if_multiple_trains",
  "if_no_flags",
  "if_team_red",
  "if_specialdelivery",
  "if_mini",
];
const SMALL = PANELS.filter((path) => base(path)!.length < 1000);

const texts = new Map<string, string | undefined>();
const file = (path: string) => {
  if (!texts.has(path)) texts.set(path, base(path));
  return texts.get(path);
};
const schemes = new Map<string, Scheme>();
const schemeOf = (env: CondEnvName) => {
  const had =
    schemes.get(env) ??
    parseScheme(file("resource/clientscheme.res")!, COND_ENVS[env]);
  schemes.set(env, had);
  return had;
};

interface Ask {
  files: string[];
  screen: [number, number];
  env: CondEnvName;
  minmode: boolean;
  hidden: boolean;
  state: TestState;
  /** Without the match: nobody plays, and no panel is held back. */
  bare: boolean;
  scheme: boolean;
  shown: string[];
  off: string[];
  on: string[];
  set: [file: string, path: string, keys: Keys][];
  style: [name: string, keys: Keys][];
  embeds: [file: string, name: string, embeds: SceneEmbed[]][];
  armed: string | null;
  words: Keys;
  texts: Keys;
  points: [number, number][];
}

const reader = (ask: Ask) => (path: string) => ask.texts[path] ?? file(path);

function context(ask: Ask): SceneContext {
  const { state } = ask;
  return {
    readText: reader(ask),
    scheme: ask.scheme ? schemeOf(ask.env) : EMPTY_SCHEME,
    env: COND_ENVS[ask.env],
    screen: { w: ask.screen[0], h: ask.screen[1] },
    minmode: ask.minmode,
    showHidden: ask.hidden,
    forceShown: new Set(ask.shown),
    forceHidden: new Set(ask.off),
    vars: varsFromState(state),
    strings: new Map(Object.entries(ask.words)),
    progress: state.progress / 100,
    ...(ask.bare
      ? {}
      : {
          gate: gateFor(state),
          progressFor: progressFor(state),
          player: { playerClass: state.playerClass, team: state.team },
        }),
    conditions: new Set(ask.on),
    overridesFor: (f, path) =>
      ask.set.find(([of, at]) => of === f && at === path.join("/"))?.[2],
    styleFor: (_file, name, props) => {
      const over = ask.style.find(([of]) => of === name.toLowerCase());
      return over ? mergeProps(props, propsFromMap(over[1])) : props;
    },
    embeds: (f, name) =>
      ask.embeds.find(([of, at]) => of === f && at === name)?.[2],
    armedId: ask.armed,
  };
}

/** As Rust says it: places in bytes, and nothing where a picture is not at its own size. */
function plain(
  scene: Scene,
  read: (path: string) => string | undefined,
): unknown {
  const bytes = (path: string, at: number) => {
    const text = read(path) ?? "";
    return Buffer.byteLength(text.slice(0, at)) + Math.max(0, at - text.length);
  };
  return {
    ...scene,
    nodes: scene.nodes.map((n) => ({
      ...n,
      source: {
        start: bytes(n.file, n.source.start),
        end: bytes(n.file, n.source.end),
      },
      ops: n.ops.map((op) =>
        op.t === "image" ? { ...op, native: op.native || undefined } : op,
      ),
    })),
  };
}

// Files that try all there is.

const NAMES = [
  "A",
  "B",
  "c",
  "SubImage",
  "FreezePanelHealth",
  "ObjectiveStatusTimePanel",
  "avatarX",
  "Fonts",
  "é",
];
const CONTROLS = [
  "CExLabel",
  "ImagePanel",
  "CTFImagePanel",
  "CExButton",
  "CExImageButton",
  "EditablePanel",
  "CheckButton",
  "RadioButton",
  "TextEntry",
  "ComboBox",
  "ContinuousProgressBar",
  "CTFProgressBar",
  "CTFClassImage",
  "CTFArrowPanel",
  "ScalableImagePanel",
  "CModelPanel",
  "CTFPlayerModelPanel",
  "CAutoFittingLabel",
  "CStorePreviewItemIcon",
  "CQuest é",
  "CTFSpectatorGUIHealth",
  "CWaveStatusPanel",
  "Panel",
];
const COLORS = [
  "TanDark",
  "1 2 3",
  "255 0 0 0",
  "10 20 30 128",
  "NoSuch",
  "",
  "HudBlack",
  "1 2",
];
const PICTURES = [
  "../hud/health_bg",
  "a\\b.VMT",
  "1 2 3",
  "../../../x.png",
  "",
  "dir/./p.tga",
  "replay/thumbnails/a.b",
];
const PLACES = [
  "0",
  "c-50",
  "r60",
  "cs-0.5",
  "rs1-8",
  "c-34+273",
  "p0.25",
  "-7",
  "12.5",
  "junk",
  "",
];
const SIZES = [
  "10",
  "100",
  "f0",
  "f20",
  "p0.5",
  "o1",
  "o0.5",
  "64",
  "0",
  "-4",
  "7.7",
];
const WORDS = [
  "#TF_Known",
  "#TF_NoSuch_TokenHere",
  "%health% / %MaxHealth%",
  "&3. x && y & z",
  "%nothing_time%",
  "100%",
  "%%a%%",
  "",
  "plain é ß",
  "%player%name%",
];
const VALUES: [key: string, values: string[]][] = [
  ["xpos", PLACES],
  ["ypos", PLACES],
  ["wide", SIZES],
  ["tall", SIZES],
  ["wide_minmode", SIZES],
  ["xpos_minmode", PLACES],
  ["zpos", ["-1", "0", "1", "1", "5"]],
  ["visible", ["0", "1", "1", "false", ""]],
  ["alpha", ["0", "128", "300", "x"]],
  ["fieldName", ["Other"]],
  ["labelText", WORDS],
  ["text", WORDS],
  [
    "textAlignment",
    ["west", "North-East", "center", "south", "north", "left", "southwest"],
  ],
  ["font", ["Default", "HudFontBig", "NoFont", ""]],
  ["textinsetx", ["5", "2.6"]],
  ["textinsety", ["-3.5", "4"]],
  ["use_proportional_insets", ["1"]],
  ["wrap", ["1"]],
  ["centerwrap", ["1", "0"]],
  ["allcaps", ["1"]],
  ["command", ["close %health%", ""]],
  ["image", PICTURES],
  ["icon", PICTURES],
  ["image_default", PICTURES],
  ["image_armed", PICTURES],
  ["image_drawcolor", COLORS],
  ["image_armedcolor", COLORS],
  ["drawcolor", COLORS],
  ["fillcolor", COLORS],
  ["bgcolor_override", COLORS],
  ["fgcolor", COLORS],
  ["fgcolor_override", COLORS],
  ["defaultBgColor_override", COLORS],
  ["armedFgColor_override", COLORS],
  ["armedBgColor_override", COLORS],
  ["border_armed", ["ButtonBorder", ""]],
  ["border", ["ButtonBorder", "NoBorder", "MainMenuButtonDefault", ""]],
  ["border_default", ["TFFatLineBorder", "MainMenuBGBorder"]],
  ["paintbackground", ["0", "1"]],
  ["paintbackgroundtype", ["0", "2"]],
  ["paintborder", ["0", "1"]],
  ["scaleImage", ["0", "1"]],
  ["tileImage", ["1"]],
  ["tileHorizontally", ["0", "1"]],
  ["tileVertically", ["1"]],
  ["rotation", ["1", "2", "3", "4"]],
  ["src_corner_height", ["0", "8"]],
  ["src_corner_width", ["8"]],
  ["draw_corner_height", ["0", "5"]],
  ["draw_corner_width", ["5.5"]],
  ["teambg_2", PICTURES],
  ["teambg_3", PICTURES],
  ["fg_image", PICTURES],
  ["bg_image", PICTURES],
  ["percent_warning", ["0.3"]],
  ["color_active", COLORS],
  ["color_inactive", COLORS],
  ["color_warning", COLORS],
  ["skin", ["2", "-1"]],
  ["fov", ["20"]],
  ["modelname", ["Models\\X.mdl"]],
];
const SET: [string, string[]][] = [
  [ALPHA_KEY, ["0", "100", "x"]],
  [FILL_KEY, ["0.3", "2", "-1"]],
  [ANGLE_KEY, ["45", "0"]],
  [RING_KEY, ["0.2", "0.9", "x"]],
  [TEXT_KEY, ["typed é", ""]],
  ["labelText", WORDS],
  ["image", PICTURES],
  ["visible", ["0", "1"]],
  ["wide", SIZES],
  ["xpos", PLACES],
];
const keys = (d: Dice, from: [string, string[]][], count: number): Keys =>
  Object.fromEntries(
    Array.from({ length: count }, () => d.pick(from)).map(([key, values]) => [
      key,
      d.pick(values),
    ]),
  );

const line = (key: string, value: string, d: Dice) =>
  `"${key}" "${value}"${d.next() < 0.06 ? ` ${d.pick(["[$X360]", "[$WIN32]", "[!$OSX]", "[$LINUX]"])}` : ""}`;
const block = (key: string, inside: string[], cond = "") =>
  `"${key}"${cond} { ${inside.join(" ")} }`;

function model(d: Dice): string[] {
  const place = () =>
    d.pick([
      [],
      [line("origin_x", "7", d)],
      [
        line("angles_y", "190", d),
        line("skin", "3", d),
        line("spotlight", "1", d),
      ],
    ]);
  const animation = () =>
    block("animation", [
      line("name", d.pick(["idle", "Hover", ""]), d),
      line("sequence", d.pick(["Idle", "OPEN", ""]), d),
      line("default", d.pick(["0", "1"]), d),
    ]);
  return [
    block("model", [
      line("modelname", "models\\\\A.mdl", d),
      ...place(),
      block("if_mvm", place()),
      animation(),
      animation(),
    ]),
    ...(d.next() < 0.5
      ? [
          block("lights", [
            block("x", [
              line("name", d.pick(["Directional", "point"]), d),
              line("direction", d.pick(["0 0 -1", " 1  .5", "x"]), d),
            ]),
          ]),
        ]
      : []),
  ];
}

function panel(d: Dice, deep: number): string {
  const inside = [line("ControlName", d.pick(CONTROLS), d)];
  if (d.next() < 0.12) inside.pop();
  if (d.next() < 0.6)
    inside.push(line("wide", d.pick(SIZES), d), line("tall", d.pick(SIZES), d));
  for (let i = d.upTo(9); i > 0; i--) {
    const [key, values] = d.pick(VALUES);
    inside.push(line(key, d.pick(values), d));
  }
  if (d.next() < 0.35)
    inside.push(
      line("pin_to_sibling", d.pick(NAMES), d),
      line("pin_corner_to_sibling", String(d.upTo(9)), d),
      line("pin_to_sibling_corner", String(d.upTo(9)), d),
    );
  if (d.next() < 0.15) inside.push(...model(d));
  if (d.next() < 0.15)
    inside.push(
      block("fonts", [
        line("0", "HudFontBig", d),
        block("1", [line("font", "Default", d)]),
        line("2", "Nope", d),
      ]),
    );
  if (d.next() < 0.2)
    inside.push(
      block(d.pick(CONDITIONS), [
        line("xpos", d.pick(PLACES), d),
        line("visible", d.pick(["0", "1"]), d),
      ]),
    );
  if (deep < 3)
    for (let i = d.upTo(4) - 1; i > 0; i--) inside.push(panel(d, deep + 1));
  return block(d.pick(NAMES), inside, d.next() < 0.05 ? " [$X360]" : "");
}

const HARD = "resource/ui/hudplayerhealth.res";
const BASES = [
  "resource/ui/one.res",
  "resource/two.res",
  "resource/ui/freezepanelkillerhealth.res",
];
function hard(d: Dice): Keys {
  const out: Keys = {};
  for (const path of [HARD, ...BASES]) {
    if (path !== HARD && d.next() < 0.4) continue;
    const lines = [];
    for (const of of d.next() < 0.5
      ? [
          '"one.res"',
          '"..\\Two.res"',
          '"./sub/../ONE.res"',
          '"nope.res"',
          '"hudplayerhealth.res"',
        ]
      : [])
      if (d.next() < 0.4)
        lines.push(`${d.pick(["#base", '"#BASE"', "#include"])} ${of}`);
    const panels = Array.from({ length: 1 + d.upTo(5) }, () => panel(d, 0));
    if (d.next() < 0.9)
      lines.push(block(d.pick(["Resource/X.res", "y"]), panels));
    let text = lines.join("\n");
    if (d.next() < 0.1) text = text.slice(0, d.upTo(text.length));
    out[path] = text;
  }
  // A panel that a #base file adds to a frame says it is of the frame's file, so its place cannot be told in bytes.
  if (/#(base|include)/i.test(Object.values(out).join()))
    for (const path in out) out[path] = out[path]!.replace(/[éß]/g, "e");
  if (d.next() < 0.2)
    out["scripts/hudlayout.res"] = block("L", [
      panel(d, 3),
      panel(d, 3),
      block("HudPlayerHealth", [
        line("wide", "f9", d),
        line("tall", "50", d),
        line("xpos", "9", d),
      ]),
    ]);
  return out;
}

/** A small file of the game's with holes in it. */
function broken(d: Dice): Keys {
  let text = file(d.pick(SMALL))!;
  for (let i = d.upTo(4); i >= 0; i--) {
    const at = d.upTo(text.length + 1);
    text =
      text.slice(0, at) +
      d.pick(["{", "}", '"', "[$X360]", "//", " é ", '#base "one.res"', ""]) +
      text.slice(at + d.upTo(9));
  }
  return { [HARD]: /#base/i.test(text) ? text.replaceAll("é", "e") : text };
}

function state(d: Dice, files: string[]): TestState {
  const s: TestState = { ...DEFAULT_TEST_STATE, events: [] };
  const page = PAGES.find((p) => p.files === files);
  if (page?.state) Object.assign(s, page.state);
  if (d.next() < 0.6) {
    s.playerClass = d.pick(TF2_CLASSES);
    s.team = d.pick(["red", "blue"]);
    s.health = d.pick([0, 24, 61, 62, 125, 300]);
    s.ammoClip = d.upTo(7);
    s.ammoReserve = d.upTo(40);
    if (d.next() < 0.3)
      Object.assign(s, {
        maxClip: d.pick([0, 10]),
        maxReserve: d.pick([0, 33]),
      });
    s.weapon = d.pick([
      "auto",
      "",
      "none",
      ...weaponsFor(s.playerClass).map((w) => w.id),
      "vaccinator",
    ]);
    s.charge = d.pick([0, 30, 50.5, 85, 100, 120]);
    s.meter = d.upTo(101);
    s.pipes = d.upTo(3);
    s.sentryLevel = d.upTo(4);
    s.progress = d.pick([0, 35, 33.3, 100, 140]);
    s.roundSeconds = d.pick([0, 7, 59.9, 272, 4000, -3]);
    s.playerName = d.pick(["RMH Player", 'é %health% "x"']);
    s.events = EVENTS.map((e) => e.id).filter(() => d.next() < 0.4);
  }
  return s;
}

const NOUNS = [
  "time",
  "timer",
  "duration",
  "price",
  "bonus",
  "health",
  "percent",
  "ratio",
  "rank",
  "level",
  "page",
  "index",
  "num",
  "total",
  "player",
  "name",
  "item",
  "team",
  "blue",
  "map",
  "type",
  "game",
  "stat",
  "ellipses",
  "classrecord3",
  "classrecord12value",
  "classrecord4label",
  "classbarlabel11x",
  "scout",
  "é x",
  "Wave",
  "numspy",
  "collectionname",
  "x",
];

function facts(d: Dice, s: TestState) {
  const names = Array.from({ length: 16 }, () =>
    Array.from({ length: 1 + d.upTo(3) }, () => d.pick(NOUNS)).join(
      d.pick(["", "_", "_", "__"]),
    ),
  );
  const files = [
    ...EVENTS.flatMap((e) => e.files),
    ...WEAPONS.flatMap((w) => w.meter ?? []),
    "hudmediccharge",
    "hud_obj_sentrygun",
    "hud_obj_sapper",
    "hud_obj_x",
    "hudplayerhealth",
    "hudammoweapons",
    "hudplayerclass",
    "spectatorguihealth",
    "hudaccountpanel",
    "disguisestatuspanel",
    "other",
  ];
  const panels = [
    "ChargeLabel",
    "chargemeter",
    "chargemeter2",
    "chargemeter5",
    "chargemeter22",
    "ResistIcon",
    "PipesPresentPanel",
    "NoPipesPresentPanel",
    "NotBuiltPanel",
    "BuiltPanel",
    "icon_sentry_1",
    "icon_sentry_3",
    "icon_upgrade_2",
    "icon_upgrade_x",
    "PlayerStatusHealthBonusImage",
    "HudWeaponLowAmmoImage",
    "PlayerStatusSpyImage",
    "CarryingWeapon",
    "BuildingStatusHealthImageBG",
    "x",
  ];
  const [gate, bar] = [gateFor(s), progressFor(s)];
  const asked = Array.from(
    { length: 20 },
    () =>
      [
        `resource/ui/${d.pick(files)}${d.pick([".res", ".RES"])}`,
        d.pick(panels),
      ] as const,
  );
  return {
    ask: { names, state: s, asked },
    got: {
      names: names.map((name) => [
        placeholderFor(name),
        classHint(name, "heavy"),
        isModelPanel(name),
      ]),
      gates: asked.map(([f, n]) => [gate(f, n) ?? null, bar(f, n) ?? null]),
      vars: Object.fromEntries(varsFromState(s)),
      weapon: currentWeapon(s)?.id ?? null,
      low: lowAmmo(s),
    },
  };
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) {
    const d = dice(i * 104_729 + 7);
    if (i % 12 === 11) {
      yield facts(d, state(d, []));
      continue;
    }
    const own = i % 3 === 1;
    const page = PAGES[(i / 3) % PAGES.length];
    const holes = i % 12 === 8;
    const files = holes
      ? [HARD]
      : own
        ? [HARD, ...BASES.filter(() => d.next() < 0.3)]
        : i % 3 === 0 && page
          ? (page.files as string[])
          : [d.pick(PANELS), ...(d.next() < 0.3 ? [d.pick(PANELS)] : [])];
    const ask: Ask = {
      files: files.map((path) => path),
      screen: d.pick([
        [640, 480],
        [1280, 720],
        [1366, 768],
        [1920, 1080],
        [3440, 1440],
        [1024, 1366],
        [300, 200],
      ]),
      env: d.next() < 0.6 ? "windows" : d.pick(ENVS),
      minmode: d.next() < 0.3,
      hidden: d.next() < 0.3,
      state: state(d, files),
      bare: d.next() < 0.2,
      scheme: d.next() < 0.95,
      shown: [],
      off: [],
      on: CONDITIONS.filter(() => d.next() < 0.3),
      set: [],
      style: [],
      embeds: [],
      armed: null,
      words: {
        tf_known: "Known &1 %ammo%",
        ...(d.next() < 0.3 ? { cancel: "É %x_time%" } : {}),
      },
      texts: own ? hard(d) : holes ? broken(d) : {},
      points: [],
    };
    if (i % 3 === 0 && !page) throw new Error("no page");
    if (i % 3 === 0 && resolvePage(page!.id)?.files !== page!.files)
      throw new Error("a page is its files");
    const { nodes } = buildScene(context(ask), files);
    const some = (share: number) =>
      nodes.filter(() => d.next() < share / Math.max(nodes.length, 1));
    ask.shown = some(3).map((n) => n.id);
    ask.off = some(2).map((n) => n.id);
    ask.set = some(6).map((n) => [
      n.id.slice(0, n.id.lastIndexOf("#")),
      n.keyPath.join("/"),
      keys(d, SET, 1 + d.upTo(3)),
    ]);
    ask.style = some(3).map((n) => [
      n.id
        .slice(n.id.lastIndexOf("#") + 1)
        .replace(/~\d+$/, "")
        .toLowerCase(),
      keys(d, [...SET, ...VALUES], 1 + d.upTo(3)),
    ]);
    ask.armed = d.pick([
      null,
      ...nodes.filter((n) => /button/i.test(n.control)).map((n) => n.id),
    ]);
    // The TypeScript keeps where a panel came from by the panel as it was read. A text that is on the page twice, by a
    // #base line and put into a panel, has one place for both there, and the wrong one for the first.
    const read = reader(ask);
    const had = new Set(
      files.flatMap((path) => baseClosure([path], read)).map(read),
    );
    const others = (own ? [HARD, ...BASES] : SMALL).filter(
      (path) =>
        ![path, ...baseClosure([path], read)].some((of) => had.has(read(of))),
    );
    // What the tests keep is small.
    if (count === KEPT && JSON.stringify(ask).length > 1800) continue;
    if (d.next() < 0.5 && others.length)
      ask.embeds = some(3).map((n) => [
        n.id.slice(0, n.id.lastIndexOf("#")),
        n.id.slice(n.id.lastIndexOf("#") + 1).replace(/~\d+$/, ""),
        Array.from({ length: 1 + d.upTo(3) }, () => ({
          file: d.pick(others),
          ...(d.next() < 0.5
            ? {
                at: {
                  x: d.upTo(50),
                  y: d.upTo(50) - 10.5,
                  w: d.upTo(200),
                  h: 40,
                },
              }
            : {}),
          ...(d.next() < 0.5
            ? { vars: { health: "7", nothing_time: "now" } }
            : {}),
          ...(d.next() < 0.5
            ? { panels: { a: keys(d, SET, 2), b: keys(d, SET, 1) } }
            : {}),
        })),
      ]);
    ask.points = Array.from({ length: 6 }, () => [
      d.upTo(ask.screen[0]),
      d.upTo(ask.screen[1]),
    ]);

    const scene = buildScene(context(ask), files);
    yield {
      ask,
      got: {
        scene: plain(scene, read),
        hits: ask.points.map(([x, y]) => hitTest(scene, x, y)?.id ?? null),
        cells: backpackGrid(scene, read, COND_ENVS[ask.env]).map(
          (cell) => cell.rect,
        ),
        bases: baseClosure(files, read),
        inside: files.map((path) =>
          embeddedFilesOf(read(path) ?? "", COND_ENVS[ask.env]),
        ),
      },
    };
  }
}
