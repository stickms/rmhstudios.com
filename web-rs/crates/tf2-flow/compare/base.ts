/** What the comparisons share: a HUD on a screen with some of the game's words, and a screen as both sides say it. */
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import type { FlowScene } from "@/lib/tf2-game/client/flow/flow-scene";
import type { Common } from "@/lib/tf2-game/client/flow/fill";
import { COND_ENVS, type CondEnvName } from "@/lib/tf2-hud/scheme/cond";
import { parseScheme, type Scheme } from "@/lib/tf2-hud/scheme/scheme";
import { base, dice } from "../../tf2-hud/compare/base";

export { dice };
export type Dice = ReturnType<typeof dice>;

export interface Ask {
  screen: [number, number];
  env: CondEnvName;
  minmode: boolean;
  hover: string | null;
  /** The language's words, by tokens in small letters. No two say the same. */
  words: Record<string, string>;
  /** Files this HUD is without. */
  gone: string[];
  /** Text in its files that says something else. */
  swap: [file: string, from: string, to: string][];
  /** Files it has besides the game's. */
  own?: Record<string, string>;
}

const FLOW = join(import.meta.dirname, "../../../../lib/tf2-game/client/flow");
const code = readdirSync(FLOW)
  .filter((name) => name.endsWith(".ts") && !name.endsWith(".test.ts"))
  .map((name) => readFileSync(join(FLOW, name), "utf8"))
  .join("\n");
/** Every token that the screens' code asks for with its English. */
const TOKENS = [
  ...new Set(
    [...code.matchAll(/'([A-Z][A-Za-z0-9]*_?\w*)',\s*['"`]/g)].map((m) =>
      m[1]!.toLowerCase(),
    ),
  ),
];
const CLASSES = [
  "Scout",
  "Soldier",
  "Pyro",
  "Demoman",
  "HWGuy",
  "Engineer",
  "Medic",
  "Sniper",
  "Spy",
];
TOKENS.push(
  ...CLASSES.map((c) => `tf_class_name_${c.toLowerCase()}`),
  "classbeingequipped",
  "backpacktitle",
);
const SAID = [
  "Wort",
  "Un mot très long pour un bouton de menu",
  "&Los",
  "%s1 von %s2",
  "#Backpack_Title",
  "слово",
  "x",
  '"q"',
  "50%",
  "zwei\\nZeilen",
  "日本語の言葉",
];

const SCREENS: [number, number][] = [
  [640, 480],
  [1280, 720],
  [1280, 720],
  [1920, 1080],
  [390, 844],
  [2560, 1080],
  [1024, 768],
  [801, 603],
];
const KEYS = [
  "wide",
  "tall",
  "xpos",
  "ypos",
  "font",
  "image",
  "visible",
  "fgcolor_override",
  "command",
  "item_ypos",
  "textinsetx",
];

/** What only the site's own copy has: the scheme under that of the engine's dialogs. */
const UNDER = `"Scheme" {
  "Colors" { "TanLight" "200 190 180 255" "Odd" "1 2 3 200" }
  "BaseSettings" { "ListPanel.TextColor" "Odd" "ProgressBar.FgColor" "9 8 7 255" "Frame.BgColor" "40 40 40 250" "FrameTitleBar.Font" "UiBold" "Frame.TitleTextInsetX" "17" "Label.TextColor" "Odd" }
  "Fonts" { "UiBold" { "1" { "name" "Verdana" "tall" "15" "weight" "1000" } } "Default" { "1" { "name" "Tahoma" "tall" "13" "yres" "1 599" } "2" { "name" "Tahoma" "tall" "17" } } }
  "Borders" { "FrameBorder" { "inset" "0 0 1 1" "Left" { "1" { "color" "Odd" "offset" "0 1" } } } }
}`;

export function askFor(
  d: Dice,
  files: readonly string[],
  more: Record<string, string> = {},
): Ask {
  const words: [string, string][] = [];
  const own = d.next() < 0.4;
  if (own)
    for (let i = d.upTo(40); i > 0; i--)
      words.push([d.pick(TOKENS), `${d.pick(SAID)} ${i}`]);
  for (const [token, says] of Object.entries(more))
    if (d.next() < 0.5) words.push([token, says]);
  const swap: Ask["swap"] = [];
  const odd = d.next() < 0.3;
  if (odd)
    for (let i = 1 + d.upTo(3); i > 0; i--) {
      const key = d.pick(KEYS);
      swap.push([
        d.pick(files),
        `"${key}"`,
        d.next() < 0.7 ? `"${key}x"` : `"${d.pick(KEYS)}"`,
      ]);
    }
  const under = d.next() < 0.2;
  return {
    ...(under ? { own: { "resource/sourceschemebase.res": UNDER } } : {}),
    screen: d.pick(SCREENS),
    env:
      d.next() < 0.8
        ? "windows"
        : d.pick(Object.keys(COND_ENVS) as CondEnvName[]),
    minmode: d.next() < 0.1,
    hover: null,
    words: Object.fromEntries(
      words.sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)),
    ),
    gone: d.next() < 0.05 ? [d.pick(files)] : [],
    swap,
  };
}

const texts = new Map<string, string | undefined>();
const file = (path: string) => {
  if (!texts.has(path)) texts.set(path, base(path));
  return texts.get(path);
};
const schemes = new Map<string, Scheme>();

const readers = new WeakMap<Ask, (path: string) => string | undefined>();
/** The same text each time, for the code keeps what it read by its text. */
function reader(ask: Ask) {
  let read = readers.get(ask);
  if (read) return read;
  const swapped = new Map<string, string | undefined>();
  read = (path) => {
    if (!swapped.has(path)) {
      let text = ask.gone.includes(path)
        ? undefined
        : (ask.own?.[path] ?? file(path));
      for (const [of, from, to] of ask.swap)
        if (of === path) text = text?.replaceAll(from, to);
      swapped.set(path, text);
    }
    return swapped.get(path);
  };
  readers.set(ask, read);
  return read;
}

export function common(ask: Ask): Common {
  let scheme = schemes.get(ask.env);
  if (!scheme)
    schemes.set(
      ask.env,
      (scheme = parseScheme(
        file("resource/clientscheme.res")!,
        COND_ENVS[ask.env],
      )),
    );
  return {
    source: {
      readText: reader(ask),
      scheme,
      env: COND_ENVS[ask.env],
      minmode: ask.minmode,
      strings: new Map(Object.entries(ask.words)),
    },
    screen: { w: ask.screen[0], h: ask.screen[1] },
    hover: ask.hover,
  };
}

/** As Rust says it: places in bytes, and none in a file that code made. */
export function said(ask: Ask, made: FlowScene) {
  const read = reader(ask);
  const bytes = (path: string, at: number) => {
    const text = read(path) ?? "";
    return Buffer.byteLength(text.slice(0, at)) + Math.max(0, at - text.length);
  };
  const { scene, targets } = made;
  return {
    scene: {
      ...scene,
      nodes: scene.nodes.map(({ source, ...n }) => ({
        ...n,
        ...(n.file.includes("/_rmh_")
          ? {}
          : {
              source: {
                start: bytes(n.file, source.start),
                end: bytes(n.file, source.end),
              },
            }),
        ops: n.ops.map((op) =>
          op.t === "image" ? { ...op, native: op.native || undefined } : op,
        ),
      })),
    },
    targets: targets.map(
      ({ id, file, name, rect, label, action, checked, expanded, minor }) => ({
        id,
        file,
        name,
        rect,
        label,
        action,
        checked: checked ?? null,
        expanded: expanded ?? null,
        minor: !!minor,
      }),
    ),
    shows: made.shows ?? {},
    scroll: made.scroll ?? null,
  };
}

/** Whom the pointer is on: nobody, a button, or any panel. */
export function hoverOf(d: Dice, made: FlowScene): string | null {
  const roll = d.next();
  if (roll < 0.3) return null;
  if (roll < 0.75 && made.targets.length) return d.pick(made.targets).id;
  return made.scene.nodes.length ? d.pick(made.scene.nodes).id : null;
}
