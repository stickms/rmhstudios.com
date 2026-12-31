/** The screens behind the main menu: presses upon presses, and what is on the screen after them. */
import {
  PLAYER_DIALOG_FILES,
  type DialogPlayer,
} from "@/lib/tf2-game/client/flow/player-dialogs";
import {
  buildMenuScreen,
  loadoutClass,
  MENU_SCREEN_FILES,
  menuStep,
  openMenu,
  type MenuScreenInput,
  type MenuView,
} from "@/lib/tf2-game/client/flow/menu-screens";
import { OTHER_SCREEN_FILES } from "@/lib/tf2-game/client/flow/other-screens";
import {
  ITEM_SLOTS,
  QUALITIES,
  RARITIES,
  type CatalogItem,
} from "@/lib/tf2-loadout/catalog-types";
import type { Case } from "../../../../scripts/web-rs/compare";
import {
  askFor,
  common,
  dice,
  hoverOf,
  said,
  type Ask,
  type Dice,
} from "./base";

export const KEPT = 62;

const NAMES = [
  "Zapper",
  "beret",
  "Xäxte",
  "Taunt: The 'Test'",
  "Ein sehr langer Name für einen Gegenstand",
  "Axe",
  "axe",
  "Hut-2",
  '"q"',
];
const KINDS = ["Shotgun", "Hat", "Wrench", "Taunt", "Krüge"];
/** A catalog by two numbers, as `items` in `tests/screens.rs` makes it. */
function items(count: number, seed: number): CatalogItem[] {
  return Array.from({ length: count }, (_, i) => {
    const k = (i * 31 + seed * 17) % 1009;
    const q = QUALITIES[[1, 1, 1, 1, 1, 0, 1, 4, 8, 11, 1, 1, 3][k % 13]!]!;
    return {
      id: i * 3 + 1,
      n: `${NAMES[k % 9]} ${k % 50}`,
      t: KINDS[k % 5]!,
      q,
      s: ITEM_SLOTS[(k >> 1) % 10]!,
      c: k % 4 ? (k * 13) % 512 : 511,
      ...(k % 6 === 1 ? { rt: RARITIES[k % RARITIES.length] } : {}),
    };
  });
}

const OPEN = [
  "open_charinfo",
  "open_charinfo_direct",
  "open_charinfo_backpack",
  "open_charinfo_backpack",
  "open_charinfo_crafting",
  "open_charinfo_armory",
  "open_charinfo_armory",
  "open_store",
  "open_store",
  "open_store",
  "quit",
  "quitnoconfirm",
  "questlog",
  "replay_reloadbrowser",
  "opensteamworkshopdialog",
  "cl_coach_toggle",
  "openachievementsdialog",
  "openloadsingleplayercommentarydialog",
  "bug",
  "openmuteplayerdialog",
  "openreportplayerdialog",
  "callvote",
  "callvote",
  "loadout",
  "loadout",
  "loadout",
  "stats",
  "trading",
  "none",
];
const COMMANDS = [
  "back",
  "close",
  "cancel",
  "_tab 0",
  "_tab 1",
  "_tab 1",
  "_tab 2",
  "_tab 4",
  "_tab 5",
  "_tab 9",
  "backpack",
  "crafting",
  "armory",
  "trading",
  "show_explanations",
  "nexttip",
  "characterloadout",
  "tauntloadout",
  "_preset 2",
  "nextpage",
  "nextpage",
  "prevpage",
  "goto_page_3",
  "goto_page_40",
  "goto_page_x",
  "nextpageskip",
  "prevpageskip",
  "skiptostart",
  "skiptoend",
  "_cell 3",
  "_filter 2",
  "_filter 3",
  "_filter 9",
  "_recipe 1",
  "_recipe 7",
  "endintro",
  "view_map",
  "rewards_store",
  "_stage 2",
  "anim_close",
  "close_quest_map",
  "confirm",
  "_nav 1",
  "_nav 4",
  "_buy 1",
  "_buy 7",
  "_buy 31",
  "_buy 9999",
  "_remove 0",
  "_remove 20",
  "viewcart",
  "checkout",
  "_stock",
  "_search a",
  "_search  Hut 1",
  "_search",
  "_drop sortbycombobox",
  "_drop showraritycombobox",
  "_drop filtercombobox",
  "_drop sortfiltercombobox",
  "_drop subcategoryfiltercombobox",
  "_drop nichts",
  "next_explanation",
  "_player 0",
  "_player 1",
  "mute",
  "report",
  "callvote",
  "_reason_open",
  "_reason 1",
  "_issue 2",
  "_issue 1",
  "nothing",
  "",
];
const COMBOS: Record<string, [string, number][]> = {
  backpack: [
    ["sortbycombobox", 6],
    ["showraritycombobox", 3],
  ],
  armory: [["filtercombobox", 14]],
  store: [
    ["sortfiltercombobox", 5],
    ["subcategoryfiltercombobox", 4],
  ],
};

/** Every field said, so that what is left out and what is empty are one. */
function plain(view: MenuView) {
  const out: Record<string, unknown> = { ...view };
  if (view.kind === "items") out.help = view.help ?? null;
  if (view.kind in COMBOS) {
    const { drop, picks, search, stock } = view as {
      drop?: string;
      picks?: object;
      search?: string;
      stock?: boolean;
    };
    Object.assign(out, {
      drop: drop ?? null,
      picks: picks ?? {},
      search: search ?? "",
      stock: !!stock,
    });
  }
  if (view.kind === "report" || view.kind === "vote") out.drop = !!view.drop;
  return out;
}

const PEOPLE = [
  "Me",
  "Friend",
  "Foe",
  "Жук",
  "A name that is far too long for its column",
];
const people = (d: Dice): DialogPlayer[] =>
  Array.from({ length: d.upTo(9) }, (_, i) => ({
    id: i,
    name: `${d.pick(PEOPLE)}${i}`,
    team: d.pick([2, 2, 3, 1]),
    score: d.upTo(90),
    bot: d.next() < 0.5,
    isLocal: i === 1,
  }));

/** Panels as these files of the game have them. Only the site's own copy has the files, so these stand for them. */
const panel = (
  name: string,
  control: string,
  keys: Record<string, string | number>,
) =>
  `"${name}" { "ControlName" "${control}" "visible" "1" ${Object.entries(keys)
    .map(([k, v]) => `"${k}" "${v}"`)
    .join(" ")} }`;
const box = (
  x: string | number,
  y: number,
  wide: string | number,
  tall: number,
) => ({ xpos: x, ypos: y, wide, tall });
const OWN: Record<string, string> = {
  "resource/ui/econ/confirmdialog.res": `"x" { "ConfirmDialog" { "ControlName" "x" "visible" "1" "xpos" "c-150" "ypos" "9" "wide" "300" "tall" "170" "bgcolor_override" "46 43 42 255"
    ${panel("TitleLabel", "CExLabel", { ...box(0, 10, 300, 20), font: "HudFontSmallBold", labelText: "#Title" })}
    ${panel("ExplanationLabel", "CExLabel", { ...box(20, 40, 260, 80), labelText: "%text%", wrap: 1 })}
    ${panel("CancelButton", "CExButton", { ...box(20, 135, 125, 25), command: "cancel", labelText: "#Cancel" })}
    ${panel("ConfirmButton", "CExButton", { ...box(155, 135, 125, 25), command: "confirm", labelText: "#Confirm" })} } }`,
  "resource/ui/replaybrowser/mainpanel.res": `"x" { ${panel("ReplayBrowser", "Frame", { ...box(0, 0, "f0", 480), settitlebarvisible: 0 })}
    "Sheet" { "ControlName" "EditablePanel" "tabxindent" "80" "tabxdelta" "10" "tabwidth" "120" "tabheight" "34" "yoffset" "17" "tabxfittotext" "0"
      "tabskv" { "font" "HudFontSmallestBold" "textinsetx" "20" "selectedcolor" "TanLight" "activeborder_override" "EconItemBorder" "Sub" { "ControlName" "ImagePanel" "wide" "9" "tall" "9" } } }
    ${panel("BackButton", "CExButton", { ...box("c-300", 437, 100, 25), command: "back", labelText: "x" })} }`,
  "resource/ui/replaybrowser/basepage.res": `"x" { "BasePage" { "ControlName" "x" "xpos" "c-1" "wide" "20" "tall" "20" "visible" "0" ${panel("SearchTextEntry", "TextEntry", box(5, 5, 90, 12))} ${panel("Line", "ImagePanel", box(0, 20, 300, 2))} } }`,
  "resource/buguipanel_public.res": `"x" { ${panel("BugUIPanel", "Frame", box(9, 9, 520, 400))} ${panel("BugTitle", "TextEntry", box(100, 50, 300, 20))}
    ${panel("BugReportType", "ComboBox", box(100, 80, 200, 20))} ${panel("BugSubmitButton", "Button", { ...box(20, 360, 100, 24), command: "submit", labelText: "Submit" })}
    ${panel("BugCancel", "Button", { ...box(140, 360, 100, 24), command: "close", labelText: "#GameUI_Close" })} }`,
};
const FILES = [
  ...new Set([
    ...MENU_SCREEN_FILES,
    ...OTHER_SCREEN_FILES,
    ...PLAYER_DIALOG_FILES,
  ]),
];
const WORN = [
  "primary",
  "secondary",
  "melee",
  "pda",
  "pda2",
  "building",
  "cosmetic1",
  "cosmetic2",
  "cosmetic3",
  "action",
  "taunt1",
  "taunt2",
  "taunt5",
  "taunt8",
  "nichts",
];

function start(d: Dice, command: string): MenuView | null {
  if (command === "loadout")
    return { kind: "loadout", cls: d.upTo(9), taunts: d.next() < 0.3 };
  if (command === "stats") return { kind: "stats", tip: 0 };
  if (command === "trading") return { kind: "trading" };
  return openMenu(command);
}

export function* cases(count: number): Generator<Case> {
  const d = dice(73);
  const classes = [
    "loadout scout",
    "loadout heavyweapons",
    "loadout heavy",
    "loadout x",
    "loadout",
    "loadout spy ",
  ];
  yield { ask: { classes }, got: classes.map(loadoutClass) };
  for (let i = 1; i < count; i++) {
    const opened = d.pick(OPEN);
    let view = start(d, opened);
    if (!view) {
      yield { ask: { opened: null, command: opened }, got: null };
      continue;
    }
    const kinds: Record<string, string[]> = {
      quit: ["econ/confirm"],
      coach: ["econ/confirm"],
      replays: ["replaybrowser"],
      bug: ["buguipanel"],
    };
    const mine = kinds[view.kind];
    const files = mine
      ? Object.keys(OWN).filter((f) => mine.some((m) => f.includes(m)))
      : FILES;
    const ask: Ask = askFor(d, files, {
      tip_1_1: "Rat eins",
      tip_4_2: "Rat zwei",
      tip_9_1: "Rat drei",
    });
    if (mine)
      ask.own = {
        ...ask.own,
        ...Object.fromEntries(files.map((f) => [f, OWN[f]!])),
      };
    const size = d.pick([0, 5, 60, 200, 400, 700]);
    const seed = d.upTo(1000);
    const all = items(size, seed);
    const worn = WORN.filter(() => d.next() < 0.7).map((key) => ({
      key,
      label: `L ${key}`,
      item: size && d.next() < 0.6 ? d.upTo(size) : null,
      quality: d.next() < 0.3 ? d.pick(QUALITIES) : null,
    }));
    const over = {
      preset: d.upTo(4),
      players: d.next() < 0.3 ? null : people(d),
      inGame: d.next() < 0.4,
    };
    const isLoadout = opened === "loadout";
    const build = () =>
      buildMenuScreen({
        ...common(ask),
        ...over,
        players: over.players ?? undefined,
        view: view!,
        items: all,
        worn: isLoadout
          ? worn.map((w) => ({
              ...w,
              item: w.item === null ? undefined : all[w.item],
              quality: w.quality ?? undefined,
            }))
          : undefined,
      } as MenuScreenInput);
    const from = plain(view);
    const steps: string[] = [];
    const did: unknown[] = [];
    for (let n = d.upTo(6); n > 0; n--) {
      const targets = d.next() < 0.7 ? (build()?.targets ?? []) : [];
      const combo = COMBOS[view.kind];
      const command = targets.length
        ? (d.pick(targets).action as { command: string }).command
        : combo && d.next() < 0.5
          ? (([name, of]) => `_pick ${name} ${d.upTo(of)}`)(d.pick(combo))
          : d.pick(COMMANDS);
      const next: MenuView | null | undefined = menuStep(view, command, all);
      steps.push(command);
      did.push(
        next === undefined ? "nothing" : next === null ? "closes" : plain(next),
      );
      if (next) view = next;
    }
    const first = build();
    if (first) ask.hover = hoverOf(d, first);
    const made = build();
    yield {
      ask: {
        ...ask,
        opened,
        from,
        size,
        seed,
        worn: isLoadout ? worn : [],
        ...over,
        steps,
      },
      got: {
        did,
        made: made && said(ask, made),
        icons: made?.icons.map(({ item, rect }) => [item.id, rect]) ?? null,
        field: made?.field ?? null,
      },
    };
  }
}
