/** The main menu on any day, the loading screen, and the two pages on joining. */
import {
  buildMapInfo,
  buildMotd,
  MAP_INFO_FILE,
  MOTD_FILE,
  type FlowScene,
} from "@/lib/tf2-game/client/flow/flow-scene";
import { menuLook } from "@/lib/tf2-game/client/flow/holiday";
import { LOADING_FILES } from "@/lib/tf2-game/client/flow/loading-files";
import {
  buildLoading,
  type LoadingInput,
} from "@/lib/tf2-game/client/flow/loading-screen";
import {
  adAt,
  buildMainMenu,
  MAIN_MENU_FILES,
  menuAds,
  plainCommand,
  popupItems,
  type MainMenuInput,
  type MenuPopup,
} from "@/lib/tf2-game/client/flow/main-menu";
import {
  GAME_MENU_FILES,
  MAIN_MENU_FILE,
} from "@/lib/tf2-game/client/menus/game-menu";
import { parseChapterBackgrounds } from "@/lib/tf2-game/client/menus/game-menu";
import { TF2_MAPS } from "@/lib/tf2-game/data/maps";
import type { Case } from "../../../../scripts/web-rs/compare";
import { askFor, common, dice, hoverOf, said, type Dice } from "./base";

export const KEPT = 75;

const YEAR = Date.UTC(2026, 0, 1);
const DAY = 86_400_000;
const MODES = ["cp_ad", "ctf", "cp", "koth", "pl", "arena"] as const;
const FILES = [
  ...new Set([
    MAIN_MENU_FILE,
    MAIN_MENU_FILE,
    ...MAIN_MENU_FILES,
    ...GAME_MENU_FILES,
  ]),
];
const ITEMS = {
  tf_halloween2026key: "Halloween-Schlüssel",
  tf_halloween2026key_desc: "Öffnet\\neine Kiste",
  tf_maptoken_holyhell: "Kartenmarke",
  tf_maptoken_holyhell_adtext: "Für die Karte",
  tf_kiste: "Halloween 2026 Case",
  tf_kiste_adtext: "Eine Kiste",
  tf_kiste_desc: "nicht das",
  mmenu_newgame: "Neues Spiel",
};
const TIPS = Object.fromEntries([
  ...[1, 3, 4, 7, 9].flatMap((cls) =>
    [1, 2, 5].map((n) => [`tip_${cls}_${n}`, `Rat ${cls} ${n}`]),
  ),
  ["tip_0_1", "nein"],
  ["tip_2_1", "Drücke %attack%"],
  ["tip_3_x", "nein nein"],
  ["ctf_turbine_authors", "A, B und C"],
  ["koth_viaduct_description", "Eine Brücke\\nim Nebel"],
  ["default_ctf_description", "Holt den Koffer"],
  ["default_payload_description", "Schiebt"],
  ["default_mvm_description", "Roboter"],
]);

function characters(d: Dice): string {
  const one = (i: number) => {
    const keys = [
      `"image" "${d.next() < 0.9 ? `main_menu/figur_${i}` : "a b"}"`,
    ];
    if (d.next() < 0.4)
      keys.push(
        `"weight" "${d.pick(["0", "2", "10", "250", "x", "1.5", "-1"])}"`,
      );
    if (d.next() < 0.3)
      keys.push(
        `"holiday_restriction" "${d.pick(["halloween", "halloween_or_fullmoon", "christmas", "birthday", "summer"])}"`,
      );
    if (d.next() < 0.1) keys.push('"war_restriction" "1"');
    return `"${i}" { ${keys.join(" ")} }`;
  };
  return `"characters" { ${Array.from({ length: d.upTo(7) }, (_, i) => one(i)).join(" ")} }`;
}

function menu(d: Dice): Case {
  const ask = askFor(d, FILES, ITEMS);
  const day = {
    characters: d.next() < 0.1 ? null : characters(d),
    ms: YEAR + d.upTo(730) * DAY + d.upTo(DAY),
    rolls: [d.next(), d.next()],
  };
  const rolls = [...day.rolls];
  const look = menuLook(day.characters ?? undefined, new Date(day.ms), (n) =>
    Math.floor(rolls.shift()! * n),
  );
  const over = {
    inGame: d.next() < 0.3,
    background: d.pick(["background_upward", "background_2fort"]),
    ad: d.upTo(40) - 20,
    news:
      d.next() < 0.3
        ? {
            header: "Neu",
            title: "Ein Titel",
            date: "1. Mai",
            body: "Erste Zeile\nZweite",
          }
        : null,
    images: d.pick([null, true, false]),
    medal: d.next() < 0.2 ? { name: "medal_clicked", at: d.upTo(5) } : null,
    rank: d.next() < 0.3 ? "comp" : "casual",
  } as const;
  let popup: MenuPopup | null = null;
  const build = () =>
    buildMainMenu({
      ...common(ask),
      ...over,
      medal: over.medal ?? undefined,
      look,
      hasImage: () => over.images ?? undefined,
      popup,
    } as MainMenuInput);
  const first = build();
  if (first?.targets.length && d.next() < 0.3) {
    const friends = first.targets.filter((t) => t.minor);
    if (friends.length && d.next() < 0.5) {
      const friend = d.upTo(friends.length);
      popup = { kind: "friend", at: friends[friend]!.id, friend };
    } else {
      const gear = first.targets.find(
        (t) =>
          t.action.kind === "command" &&
          t.action.command === "open_rank_type_menu",
      );
      popup = { kind: "rank", at: (gear ?? d.pick(first.targets)).id };
    }
  }
  const drawn = build();
  if (drawn) ask.hover = hoverOf(d, drawn);
  const { source } = common(ask);
  const made = build();
  return {
    ask: { ...ask, screenOf: "menu", day, ...over, popup },
    got: {
      look,
      ads: menuAds(source).map((ad) => ad.item),
      ad: adAt(source, over.ad)?.item ?? null,
      popup: popup && popupItems(source, popup),
      made: made && said(ask, made),
    },
  };
}

function join(d: Dice): Case {
  const kind = d.pick(["loading", "loading", "motd", "map"] as const);
  const files =
    kind === "loading"
      ? LOADING_FILES
      : kind === "motd"
        ? [MOTD_FILE]
        : [MAP_INFO_FILE];
  const ask = askFor(d, files, TIPS);
  const map = d.pick([
    ...TF2_MAPS.map((m) => m.name),
    "CTF_Turbine",
    "zz_none",
  ]);
  const over = {
    map: kind === "loading" && d.next() < 0.1 ? null : map,
    title: d.pick(["Turbine", 'Ein "Titel"', ""]),
    mode: d.next() < 0.2 ? null : d.pick(MODES),
    mvm: d.next() < 0.2,
    fraction: d.pick([0, 0.31, 0.5, 1, 1.5, -1]),
    stage: d.pick(["Initializing world...", "Lädt …"]),
    pick: d.next(),
    body: d.pick(["Zeile eins\nZeile zwei", "eins\\nzwei", ""]),
    images: d.pick([null, true, false]),
  };
  const build = (): FlowScene | null => {
    const hud = common(ask);
    if (kind === "loading")
      return buildLoading({ ...hud, ...over } as LoadingInput);
    if (kind === "motd")
      return buildMotd({
        ...hud,
        title: over.title || undefined,
        body: over.body,
      });
    return buildMapInfo({
      ...hud,
      map: over.map!,
      title: over.title,
      mode: over.mvm ? "mvm" : over.mode,
      hasImage: () => over.images ?? undefined,
      fallback: over.body,
    });
  };
  const first = build();
  if (first) ask.hover = hoverOf(d, first);
  const made = build();
  return {
    ask: { ...ask, screenOf: kind, ...over },
    got: { made: made && said(ask, made) },
  };
}

const COMMANDS = [
  "engine quit",
  " Engine  QuitNoConfirm ",
  "OpenOptionsDialog",
  "engine\tcl_coach_toggle  1",
  "engine",
  "gamemenucommand openoptionsdialog",
  "",
];
const CHAPTERS = [
  '"chapters" { 1 "background_2fort" 2 "background_upward" }',
  '"chapters" { 1 "background_2fort" 2 "background_2fort" 3 "a b" 4 "" }',
  '"x" { } "chapters" { 1 "background_a" }',
  "",
];

export function* cases(count: number): Generator<Case> {
  const d = dice(72);
  yield {
    ask: { commands: COMMANDS, chapters: CHAPTERS },
    got: {
      commands: COMMANDS.map(plainCommand),
      chapters: CHAPTERS.map(parseChapterBackgrounds),
    },
  };
  for (let i = 1; i < count; i++) yield d.next() < 0.6 ? menu(d) : join(d);
}
