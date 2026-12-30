/**
 * What Versecraft in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. What is private there, and the lines the writers have inside their functions, are read out of the
 * source itself and worked out with a mark such as `@name@` where the game puts a name, so that nothing is typed again
 * and no TypeScript changes.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { transformSync } from "esbuild";
import { parseSync } from "vite";
import { CHARACTERS, AFFINITY_LEVELS } from "@/lib/versecraft/characters";
import { CHAPTER_REGISTRY } from "@/lib/versecraft/chapters/registry";
import {
  ALL_CHAPTERS,
  ALL_ROUTES,
  ALL_ENDINGS,
} from "@/lib/versecraft/progress";
import { WORD_DATABASE } from "@/lib/versecraft/words";
import { SPRITE_PACKS } from "@/lib/versecraft/sprites/registry";
import { SPRITE_PACKS as LEGACY_PACKS } from "@/lib/versecraft/sprites";
import * as banks from "@/lib/versecraft/gen/banks";
import * as craft from "@/lib/versecraft/gen/craft";

const ROOT = join(import.meta.dirname, "../../..");

interface Node {
  type: string;
  start: number;
  end: number;
  id?: { name?: string };
  init?: Node | null;
  [key: string]: unknown;
}

/** Every initializer of a variable, and every array literal, inside a file's functions. */
function source(path: string) {
  const text = readFileSync(join(ROOT, path), "utf8");
  const parsed = parseSync(path, text);
  if (parsed.errors.length) throw new Error(`${path} does not parse`);
  const variables: { name: string; inside: string; at: string }[] = [];
  const lists: { inside: string; at: string }[] = [];
  const walk = (value: unknown, within: string) => {
    if (Array.isArray(value)) return value.forEach((one) => walk(one, within));
    if (!value || typeof value !== "object") return;
    const node = value as Node;
    const inside =
      node.type === "FunctionDeclaration" && node.id?.name
        ? node.id.name
        : within;
    if (node.type === "VariableDeclarator" && node.id?.name && node.init)
      variables.push({
        name: node.id.name,
        inside,
        at: text.slice(node.init.start, node.init.end),
      });
    if (node.type === "ArrayExpression")
      lists.push({ inside, at: text.slice(node.start, node.end) });
    Object.values(node).forEach((child) => walk(child, inside));
  };
  walk(parsed.program, "");
  return {
    find(name: string, inside?: string): string {
      const found = variables.find(
        (v) => v.name === name && (!inside || v.inside === inside),
      );
      if (!found)
        throw new Error(`${path}: no ${name} in ${inside ?? "the file"}`);
      return found.at;
    },
    /** The array literals of one function, in the order they are written. */
    arrays: (inside: string) =>
      lists.filter((list) => list.inside === inside).map((list) => list.at),
  };
}

function worth<T = unknown>(
  expression: string,
  names: Record<string, unknown> = {},
): T {
  const { code } = transformSync(`export default (${expression})`, {
    loader: "ts",
    format: "cjs",
  });
  const module = { exports: {} as { default?: T } };
  new Function("module", "exports", ...Object.keys(names), code)(
    module,
    module.exports,
    ...Object.values(names),
  );
  return module.exports.default as T;
}

const fallback = source("lib/versecraft/gen/fallback.ts");
const scope = {
  mc: "@mc@",
  motif: "@motif@",
  M: "@Motif@",
  place: "@place@",
  fear: "@fear@",
  dream: "@dream@",
  world: { title: "@title@" },
  c: { name: "@name@" },
  speaker: { name: "@name@", id: "@id@" },
  lead: { name: "@name@" },
  other: { name: "@other@", id: "@oid@" },
};
const arrayOf = (inside: string, from: string): unknown[] => {
  // The innermost.
  const node = fallback
    .arrays(inside)
    .filter((array) => array.includes(from))
    .sort((a, b) => a.length - b.length)[0];
  if (!node) throw new Error(`no list with ${from} in ${inside}`);
  return worth(node, scope);
};

interface Choice {
  text: string;
  tone: string;
  direction: string;
  affinity: Record<string, number>;
  flags: Record<string, string>;
}
const choice = ({ affinity, flags, ...rest }: Choice) => ({
  ...rest,
  affinity: Object.entries(affinity),
  flags: Object.entries(flags),
});

const store = source("lib/versecraft/store.ts");
const sprites = source("lib/versecraft/sprites.ts");
const dialogue = source("components/versecraft/DialogueScreen.tsx");
const generated = source("components/versecraft/GeneratedDialogueScreen.tsx");
const maps = (name: string) =>
  Object.entries(
    worth<Record<string, string>>(sprites.find(name), { FULL_BODY_MAP }),
  );
const FULL_BODY_MAP = worth<Record<string, string>>(
  sprites.find("FULL_BODY_MAP"),
);
const EXPRESSION_MAP = worth<Record<string, Record<string, string>>>(
  sprites.find("EXPRESSION_MAP"),
  { FULL_BODY_MAP },
);
const bg = { BG_BASE: "/sprites/versecraft/backgrounds" };

export default {
  words: WORD_DATABASE.map(({ tags, ...word }) => ({
    ...word,
    tags: [
      tags.darkness,
      tags.brightness,
      tags.complexity,
      tags.nature,
      tags.urban,
      tags.abstract,
      tags.concrete,
      tags.emotionIntensity,
      tags.humor,
      tags.sincerity,
    ],
  })),
  cast: {
    characters: Object.values(CHARACTERS).map(
      ({ preferences, ...character }) => ({
        ...character,
        preferences: Object.entries(preferences),
      }),
    ),
    affinityLevels: AFFINITY_LEVELS,
  },
  progress: {
    chapters: ALL_CHAPTERS,
    routes: ALL_ROUTES,
    endings: ALL_ENDINGS,
  },
  chapters: Object.entries(CHAPTER_REGISTRY).map(
    ([id, { data, puzzle, postPuzzleScenes, puzzleCategories }]) => {
      const scene = (s: (typeof postPuzzleScenes)[number]) => ({
        ...s,
        dialogueNodes: s.dialogueNodes.map((node) => ({
          ...node,
          choices: node.choices?.map(({ text, type, effects }) => ({
            text,
            type,
            affinity: Object.entries(effects.affinity ?? {}),
            flags: Object.entries(effects.flags ?? {}).map(([k, v]) => [
              k,
              JSON.stringify(v),
            ]),
          })),
        })),
      });
      return {
        id,
        title: data.title,
        subtitle: data.subtitle,
        scenes: data.scenes.map(scene),
        post: postPuzzleScenes.map(scene),
        puzzle: puzzle && JSON.stringify(puzzle),
        puzzleCategories: puzzleCategories ?? [],
      };
    },
  ),
  sprites: {
    packs: SPRITE_PACKS.map(({ dir, ext, emotions, ...pack }) => ({
      ...pack,
      url: `${dir}/`,
      ext: ext ?? "webp",
      emotions: Object.entries(emotions),
    })),
    legacy: LEGACY_PACKS,
    files: Object.entries(
      worth<Record<string, string[]>>(sprites.find("SPRITE_FILES")),
    ),
    expressions: Object.entries(EXPRESSION_MAP).map(([id, map]) => [
      id,
      Object.entries(map),
    ]),
    hoshikoFiles: worth(sprites.find("HOSHIKO_FILES")),
    hoshiko: maps("HOSHIKO_EXPRESSION_MAP"),
  },
  banks: {
    settings: banks.SETTINGS,
    names: banks.NAMES,
    surnames: banks.SURNAMES,
    archetypes: banks.ARCHETYPES,
    secrets: banks.SECRETS,
    fears: banks.FEARS,
    dreams: banks.DREAMS,
    speechStyles: banks.SPEECH_STYLES,
    codeWords: worth(source("lib/versecraft/gen/rng.ts").find("CODE_WORDS")),
    pronouns: Object.entries(
      worth<object>(
        source("lib/versecraft/gen/personalize.ts").find("PRESETS"),
      ),
    ),
    emotions: worth(
      source("lib/versecraft/gen/world-types.ts").find("EMOTIONS"),
    ),
    aliases: Object.entries(
      worth<object>(
        source("lib/versecraft/gen/world-types.ts").find("aliases"),
      ),
    ),
  },
  lines: {
    arcs: worth(fallback.find("arcs")),
    spoken: Object.entries(worth<object>(fallback.find("lines"), scope)),
    actions: arrayOf("actionBeat", "won't quite meet your eyes"),
    weather: Object.entries(worth<object>(fallback.find("weather"), scope)),
    prompts: arrayOf("makeChoice", "Whatever you choose now"),
    heavy: worth<Choice[]>(fallback.find("heavyOptions"), scope).map(choice),
    light: worth<Choice[]>(fallback.find("lightOptions"), scope).map(choice),
    chase: (
      arrayOf("makeChoice", "You catch yourself thinking about") as Choice[]
    ).map(choice),
    mc: worth(fallback.find("MC_LINES")),
    arrivals: arrayOf("openingEstablishment", "fill exactly your shape"),
    turns: arrayOf("fallbackChapter", "The conversation tips somewhere"),
    closes: arrayOf("fallbackChapter", "You let the moment land"),
    relations: arrayOf("fallbackWorld", "wary of you at first"),
    taglines: arrayOf("fallbackWorld", "Some doors only open once"),
  },
  craft: {
    system: craft.CRAFT_SYSTEM,
    format: craft.VN_FORMAT,
    prose: craft.PROSE_CRAFT,
    setting: craft.SETTING_CRAFT,
    choice: craft.CHOICE_CRAFT,
    repetition: craft.ANTI_REPETITION,
    directives: craft.craftDirectives(),
  },
  scenery: {
    backgrounds: Object.entries(
      worth<object>(dialogue.find("BACKGROUNDS"), bg),
    ),
    variants: Object.entries(
      worth<Record<string, object>>(dialogue.find("TIME_BG_VARIANTS"), bg),
    ).map(([id, map]) => [id, Object.entries(map)]),
    filters: Object.entries(worth<object>(dialogue.find("TIME_FILTERS"))),
    generatedFilters: Object.entries(
      worth<object>(generated.find("TIME_FILTERS")),
    ),
    playerColor: worth(generated.find("PLAYER_COLOR")),
    screenStackMax: worth(store.find("SCREEN_STACK_MAX")),
  },
};
