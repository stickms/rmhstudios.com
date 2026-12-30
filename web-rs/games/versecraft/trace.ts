/**
 * Games of Versecraft played by the TypeScript store, for the Rust one to repeat (`scripts/web-rs/traces.ts`). The
 * storage, the server, the timers, the clock and `Math.random` are stand-ins, and everything the store does with them is
 * part of the state compared (`out`). The click and the effects of the two dialogue screens are done here as the
 * components do them. Some games read a story by the server's prose, some by the local writer's, some begin near the
 * end of the route, every fifth is of the written story, and one act in ten is picked blind.
 */
import { createInitialState, useGameStore } from "@/lib/versecraft/store";
import {
  dbLoad as _dbLoad,
  formatPlaytime,
} from "@/lib/versecraft/persistence";
import { getChapterEntry } from "@/lib/versecraft/chapters/registry";
import { getWordPool, WORD_DATABASE } from "@/lib/versecraft/words";
import { getProgressPercentage } from "@/lib/versecraft/progress";
import { fallbackChapter, fallbackWorld } from "@/lib/versecraft/gen/fallback";
import { buildDetailedOutline } from "@/lib/versecraft/gen/outline";
import { fallbackLedgerEntry, renderLedger } from "@/lib/versecraft/gen/ledger";
import { renderBible } from "@/lib/versecraft/gen/bible";
import { dropDuplicateNodes } from "@/lib/versecraft/gen/dedupe";
import { makePersonalizer } from "@/lib/versecraft/gen/personalize";
import { makeSeedCode, normalizeSeed } from "@/lib/versecraft/gen/rng";
import {
  normalizeEmotion,
  type GeneratedWorld,
  type GenChapter,
} from "@/lib/versecraft/gen/world-types";
import {
  scoreLineArrangePoem,
  scoreWordSelectPoem,
} from "@/lib/versecraft/scoring";
import { mulberry32 } from "@/lib/core/rng";

void _dbLoad;

// ── Stand-ins ───────────────────────────────────────────────────────────────────────────────────────────────────────

type Json = any; // eslint-disable-line @typescript-eslint/no-explicit-any
interface Pending {
  url: string;
  body: string;
  /** The world it was asked in: React writes a lost answer's chapter from this one. */
  world: string;
  answer: (text: string | null) => void;
}

const storage = new Map<string, string>();
let out: Json[] = [];
let pending: Pending[] = [];
let saveTimer: (() => void) | null = null;
let soon: (() => void)[] = [];

Object.defineProperty(globalThis, "localStorage", {
  configurable: true,
  value: {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => {
      storage.set(key, value);
      out.push({ store: { key, value: JSON.parse(value) } });
    },
    removeItem: (key: string) => void storage.delete(key),
  },
});

globalThis.setTimeout = ((run: () => void, ms = 0) => {
  if (ms === 2000) {
    saveTimer = run;
    out.push({ saveSoon: true });
  } else if (ms === 100) soon.push(run);
  return 0;
}) as typeof setTimeout;
globalThis.clearTimeout = (() => {}) as typeof clearTimeout;

const respond = (text: string | null) =>
  new Response(text ?? "{}", { status: text === null ? 404 : 200 });

globalThis.fetch = ((url: string, init: RequestInit = {}) => {
  const method = (init.method ?? "GET").toUpperCase();
  const body = typeof init.body === "string" ? init.body : null;
  out.push({
    ask: { method, url, body: body === null ? null : JSON.parse(body) },
  });
  if (url === "/api/versecraft/save" && method === "POST")
    return Promise.resolve(respond('{"success":true}'));
  return new Promise<Response>((resolve) => {
    pending.push({
      url,
      body: body ?? "",
      world: JSON.stringify((useGameStore.getState() as Json).world),
      answer: (text) => resolve(respond(text)),
    });
  });
}) as typeof fetch;

const flush = async () => {
  for (let i = 0; i < 4; i++) await new Promise((done) => setImmediate(done));
};

// ── The components' rules ───────────────────────────────────────────────────────────────────────────────────────────

const store = () => useGameStore.getState() as Json;
const set = (part: Json) => useGameStore.setState(part);
const actions = Object.fromEntries(
  Object.entries(store()).filter(([, v]) => typeof v === "function"),
);
let waiting = false;

const chapterNow = (): GenChapter | undefined =>
  store().generatedChapters[store().currentChapterIndex];

function committed(
  chapter: GenChapter,
  sceneIndex: number,
  dialogueIndex: number,
): boolean {
  if (chapter.partial) return false;
  for (let si = sceneIndex; si < chapter.scenes.length; si++) {
    const from = si === sceneIndex ? dialogueIndex : 0;
    for (let ni = from; ni < chapter.scenes[si]!.nodes.length; ni++) {
      if (chapter.scenes[si]!.nodes[ni]!.choices?.length) return false;
    }
  }
  return true;
}

/** Never twice at once: React would arrive twice and save twice. */
const advance = () => {
  if (!store().genLoading) void store().advanceGeneratedChapter();
};
const poemOrAdvance = () =>
  store().shouldRunPoem() ? store().openGenPoem() : advance();

/** `GeneratedDialogueScreen`'s `handleClick`. */
function next(): boolean {
  const s = store();
  const chapter = chapterNow();
  const scene = chapter?.scenes[s.currentSceneIndex];
  const node = scene?.nodes[s.currentDialogueIndex];
  if (s.genLoading || !chapter || !scene || !node || node.choices) return false;
  if (s.currentDialogueIndex + 1 < scene.nodes.length) s.advanceDialogue();
  else if (s.currentSceneIndex + 1 < chapter.scenes.length)
    s.setSceneIndex(s.currentSceneIndex + 1);
  else if (chapter.partial) waiting = true;
  else poemOrAdvance();
  return true;
}

/** Its effects: the early asking for the next chapter, the way past a place that is not there, and the waiting. */
function settle() {
  for (let i = 0; i < 64; i++) {
    const s = store();
    if (s.screen !== "dialogue" || s.mode !== "generated" || !s.world) {
      waiting = false;
      return;
    }
    const before = [
      s.screen,
      s.currentChapterIndex,
      s.currentSceneIndex,
      waiting,
    ].join();
    const {
      currentSceneIndex: scene,
      currentDialogueIndex: line,
      currentChapterIndex: index,
    } = s;
    const chapter = chapterNow();
    if (!chapter) return;
    const scenes = chapter.scenes.length;
    const partial = Boolean(chapter.partial);
    const lines = chapter.scenes[scene]?.nodes.length;
    if (committed(chapter, scene, line)) s.prefetchChapter(index + 1);
    if (!store().genLoading) {
      if (lines === undefined) {
        if (scene >= scenes) advance();
      } else if (line < 0 || line >= lines) {
        if (scene + 1 < scenes) store().setSceneIndex(scene + 1);
        else advance();
      }
    }
    if (waiting && store().currentChapterIndex === index) {
      if (scene + 1 < scenes) {
        waiting = false;
        store().setSceneIndex(scene + 1);
      } else if (!partial) {
        waiting = false;
        poemOrAdvance();
      }
    }
    if (
      [
        store().screen,
        store().currentChapterIndex,
        store().currentSceneIndex,
        waiting,
      ].join() === before
    )
      return;
  }
}

/** The written story: `DialogueScreen`. */
function storyScene() {
  const entry = getChapterEntry(store().currentChapter);
  const scenes = entry ? [...entry.data.scenes, ...entry.postPuzzleScenes] : [];
  const scene = scenes[store().currentSceneIndex];
  return {
    entry,
    scenes,
    scene,
    node: scene?.dialogueNodes[store().currentDialogueIndex],
  };
}

function storyNext(): boolean {
  const { entry, scenes, scene, node } = storyScene();
  const s = store();
  if (!scene || !node || node.choices) return false;
  if (s.currentDialogueIndex + 1 < scene.dialogueNodes.length)
    s.advanceDialogue();
  else if (
    entry?.puzzle &&
    s.currentSceneIndex === entry.data.scenes.length - 1
  ) {
    const puzzle = entry.puzzle;
    if ("requiredWordCount" in puzzle) {
      s.startPuzzle({
        ...puzzle,
        wordPool: getWordPool(50, entry.puzzleCategories ?? []),
      });
    } else s.startPuzzle(puzzle);
  } else if (s.currentSceneIndex + 1 < scenes.length)
    s.setSceneIndex(s.currentSceneIndex + 1);
  else s.setScreen("summary");
  return true;
}

/** React writes a new story over whatever is on screen when its world comes; Rust drops one that was given up. */
function forgetWorlds(keep = 0) {
  const asked = pending.filter((p) => p.url === "/api/versecraft/world");
  pending = pending.filter(
    (p) => !asked.slice(0, asked.length - keep).includes(p),
  );
}

function loadMends(before: Json, loaded: boolean) {
  if (!loaded) return;
  forgetWorlds();
  // Rust keeps who is signed in and what is under way, and takes a save from before the generated story for one of
  // the written one. React takes these from the save, and then stops saving to the account or waits for ever.
  set({ isLoggedIn: before.isLoggedIn, genLoading: false, isSyncing: false });
  waiting = false;
}

const legacyMend = (text: string) => {
  const state = JSON.parse(text).state ?? {};
  if (!("mode" in state) && !("world" in state)) set({ mode: "legacy" });
};

// ── Acts ────────────────────────────────────────────────────────────────────────────────────────────────────────────

interface Turn {
  now: number;
  dice: number;
  act: Json;
}

async function does(act: Json): Promise<void> {
  const s = store();
  const [name, value] =
    typeof act === "string"
      ? [act, undefined]
      : (Object.entries(act)[0] as [string, Json]);
  switch (name) {
    case "setScreen":
      return s.setScreen(value);
    case "goBack":
      return s.goBack();
    case "setLoggedIn":
      return s.setLoggedIn(value);
    case "newGame":
      return s.startNewGame();
    case "continue": {
      const loads = !s.isLoggedIn && value.local !== null;
      void s.continueGame();
      await flush();
      if (loads) {
        loadMends(s, true);
        legacyMend(value.local);
      }
      return;
    }
    case "restore": {
      const restorable = [
        "dialogue",
        "journal",
        "save",
        "load",
        "settings",
        "progress",
      ];
      if (!restorable.includes(value.screen) || value.local === null) return;
      set({
        ...JSON.parse(value.local).state,
        screen: value.screen,
        screenStack: [],
        currentPoemScore: null,
      });
      loadMends(s, true);
      return legacyMend(value.local);
    }
    case "load": {
      if (value.local === null) return;
      storage.set("versecraft-save-9", value.local);
      if (s.loadFromSlot(9)) {
        loadMends(s, true);
        legacyMend(value.local);
      }
      return;
    }
    case "saveSlot":
      return void s.saveToSlot(value.slot);
    case "settings":
      return s.updateSettings(JSON.parse(value));
    case "start":
      void s.startGeneratedGame({
        seed: value.seed ?? undefined,
        prompt: value.prompt ?? undefined,
        playerName: value.name ?? undefined,
      });
      await flush();
      return forgetWorlds(1);
    case "answer": {
      const at = pending.findIndex(
        (p) => p.url === value.url && p.body === value.body,
      );
      const [asked] = pending.splice(at, 1);
      const cloud = value.url === "/api/versecraft/save";
      asked!.answer(value.text);
      await flush();
      if (cloud) {
        const saved =
          value.text === null ? null : JSON.parse(value.text).saveData;
        const text = saved ? JSON.stringify({ state: saved }) : value.local;
        if (text !== null && text !== undefined) {
          loadMends(s, true);
          if (saved) set({ isLoggedIn: true });
          legacyMend(text);
        }
      }
      return;
    }
    case "next":
      return void next();
    case "choose": {
      const node =
        chapterNow()?.scenes[s.currentSceneIndex]?.nodes[
          s.currentDialogueIndex
        ];
      const choice = node?.choices?.[value];
      if (!s.genLoading && choice) s.genApplyChoice(choice);
      return;
    }
    case "advanceChapter":
      return advance();
    case "finishPoem":
      return void s.finishGenPoem(value);
    case "storyNext":
      return void storyNext();
    case "storyChoose": {
      const choice = storyScene().node?.choices?.[value];
      if (choice) s.applyChoiceEffects(choice);
      return;
    }
    case "startPuzzle":
      return s.startPuzzle(JSON.parse(value));
    case "toggleWord":
      return s.toggleWord(value);
    case "clearWords":
      return s.clearSelectedWords();
    case "submitWords": {
      const puzzle = s.currentPuzzle;
      if (!puzzle || s.selectedWords.length !== puzzle.requiredWordCount)
        return;
      const words = s.selectedWords.flatMap((id: string) =>
        WORD_DATABASE.filter((w) => w.id === id),
      );
      const score = scoreWordSelectPoem(
        words,
        s.settings.characterPresentations,
      );
      return s.submitPoem(
        score,
        s.selectedWords,
        words.map((w: Json) => w.text).join(" "),
        "word_select",
      );
    }
    case "arrangeLines":
      return s.setArrangedLineIds(value);
    case "moveLine": {
      const ids = [...s.arrangedLineIds];
      if (
        value.to < 0 ||
        value.to >= ids.length ||
        value.from < 0 ||
        value.from >= ids.length
      )
        return;
      const [moved] = ids.splice(value.from, 1);
      ids.splice(value.to, 0, moved);
      return s.setArrangedLineIds(ids);
    }
    case "submitLines": {
      const puzzle = s.currentPuzzle;
      if (!puzzle) return;
      const lines = s.arrangedLineIds.flatMap((id: string) =>
        (puzzle.lines ?? []).filter((l: Json) => l.id === id).slice(0, 1),
      );
      const score = scoreLineArrangePoem(lines, {
        optimalOrders: puzzle.optimalOrders ?? [],
        scoringMode: puzzle.scoringMode,
      });
      return s.submitPoem(
        score,
        lines.map((l: Json) => l.id),
        lines.map((l: Json) => l.text).join("\n"),
        "line_arrange",
      );
    }
    case "closePresentation":
      return s.closePoemPresentation();
    case "nextChapter":
      s.completeChapter();
      return void s.advanceToNextChapter();
    case "summaryToMenu":
      s.completeChapter();
      return s.setScreen("menu");
    case "advanceDialogue":
      return s.advanceDialogue();
    case "setDialogueIndex":
      return s.setDialogueIndex(value);
    case "setSceneIndex":
      return s.setSceneIndex(value);
    case "setStoryFlag":
      return s.setStoryFlag(value.key, JSON.parse(value.value));
    case "updateAffinity":
      return s.updateAffinity(value.id, value.change);
    case "tick":
      return s.incrementPlaytime();
    case "flush":
      return s.triggerAutoSave();
    case "saveTimer": {
      // The timer checks who is signed in when it fires.
      const run = saveTimer;
      if (s.isLoggedIn && s.gameStarted) {
        if (run) run();
        else {
          s.triggerAutoSave();
          out = [];
          saveTimer!();
        }
      }
      return;
    }
  }
  throw new Error(`no act ${name}`);
}

/** The functions that draw nothing from the store, compared through `out`. */
function probe(p: Json): unknown {
  const s = store();
  const world: GeneratedWorld = s.world ?? fallbackWorld(p.text, p.text);
  switch (p.probe) {
    case "outline":
      return buildDetailedOutline(world);
    case "ledger":
      return renderLedger([
        ...s.ledger,
        ...Object.values(s.generatedChapters as GenChapter[]).map((c) =>
          fallbackLedgerEntry(world, c),
        ),
      ]);
    case "bible":
      return renderBible(world);
    case "dedupe": {
      const scenes = Object.values(s.generatedChapters as GenChapter[]).flatMap(
        (c) => c.scenes,
      );
      return dropDuplicateNodes([...scenes, ...scenes.slice(0, 2)]);
    }
    case "personalize":
      return makePersonalizer(
        s.settings.playerName,
        s.settings.playerPronouns,
        p.custom,
      )(p.text);
    case "words":
      return [
        normalizeSeed(p.text),
        makeSeedCode(p.text),
        normalizeEmotion(p.text),
        formatPlaytime(p.number),
      ];
    case "progress":
      return getProgressPercentage({
        completedChapters: s.completedChapters,
        unlockedEndings: [],
        completedRoutes: Object.keys(s.affinity).filter(
          (id) => s.affinity[id].routeCompleted,
        ),
        totalPoemsWritten: 0,
        totalPlaytime: 0,
      });
  }
  return null;
}

// ── The server's answers ────────────────────────────────────────────────────────────────────────────────────────────

type Dice = () => number;
const pick = <T>(dice: Dice, list: readonly T[]): T =>
  list[Math.floor(dice() * list.length)]!;

/** A chapter as the server might write it: the local writer's, changed here and there. */
function prose(dice: Dice, world: GeneratedWorld, index: number): GenChapter {
  const chapter = fallbackChapter(world, index);
  chapter.source = "ai";
  chapter.title = pick(dice, ["A {them} of One", "Ça ira — 2", chapter.title]);
  chapter.scenes = chapter.scenes.slice(
    0,
    1 + Math.floor(dice() * chapter.scenes.length),
  );
  if (dice() < 0.1)
    chapter.scenes[0]!.nodes = chapter.scenes[0]!.nodes.filter(
      (n) => !n.choices,
    );
  if (dice() < 0.05)
    chapter.scenes.push({ ...chapter.scenes[0]!, id: "empty", nodes: [] });
  for (const node of chapter.scenes.flatMap((sc) => sc.nodes)) {
    for (const choice of node.choices ?? []) {
      if (dice() < 0.2) delete choice.direction;
      if (dice() < 0.2)
        choice.affinity = {
          ...choice.affinity,
          stranger: 2.5,
          [world.characters[0]!.id]: 40,
        };
      if (dice() < 0.1) delete choice.flags;
    }
  }
  return chapter;
}

function reply(dice: Dice, asked: Pending): string | null {
  if (dice() < 0.25) return null;
  const body = asked.body ? JSON.parse(asked.body) : {};
  const world: GeneratedWorld | null = store().world;
  if (asked.url === "/api/versecraft/world") {
    if (dice() < 0.1) return '{"world":null}';
    const made = fallbackWorld(
      body.seed,
      `${body.prompt} `,
      "Robin",
      body.pronouns,
    );
    made.source = "ai";
    made.title = `The ${made.title}`;
    const first = prose(dice, made, 0);
    const partial = dice() < 0.5;
    if (partial) first.partial = true;
    return JSON.stringify({
      world: made,
      opening: dice() < 0.8 ? { chapter: first, partial } : null,
    });
  }
  if (asked.url === "/api/versecraft/outline") {
    if (!world) return null;
    return JSON.stringify({
      outline: { ...buildDetailedOutline(world), source: "ai" },
    });
  }
  if (asked.url === "/api/versecraft/chapter") {
    if (!world || dice() < 0.1) return '{"chapter":null}';
    const chapter = prose(dice, world, body.index);
    return JSON.stringify({
      chapter,
      ledgerEntry: dice() < 0.8 ? fallbackLedgerEntry(world, chapter) : null,
    });
  }
  const local = storage.get("versecraft-save-3");
  return JSON.stringify({
    saveData: local && dice() < 0.7 ? JSON.parse(local).state : null,
    progress: null,
  });
}

/** Whether an answer to this would mean the same to both: React lets an old story's answer into a new one. */
function current(asked: Pending): boolean {
  if (asked.url === "/api/versecraft/save") return true;
  if (asked.url === "/api/versecraft/world") return true;
  if (asked.url === "/api/versecraft/save" && store().genLoading) return false;
  if (
    asked.url === "/api/versecraft/chapter" &&
    asked.world !== JSON.stringify(store().world)
  )
    return false;
  return JSON.parse(asked.body).seed === store().seed;
}

// ── Saves to load ───────────────────────────────────────────────────────────────────────────────────────────────────

/** A stored save, as an older or another build might have left it, or one that begins near the end. */
function aged(dice: Dice, text: string): string {
  const file = JSON.parse(text);
  const state = file.state;
  const kind = Math.floor(dice() * 5);
  if (kind === 0) {
    delete state.ledger;
    delete state.outline;
    delete state.genLoading;
    delete state.settings.attraction;
    delete state.settings.customPronouns;
    delete state.settings.reducedMotion;
  } else if (kind === 1) {
    state.kept = { from: ["a", 1, null] };
    state.settings.font = "serif";
    const first: Json = Object.values(state.affinity)[0];
    first.gifts = 2;
  } else if (kind === 2 && state.world) {
    const last =
      state.world.routePlan.totalChapters - 1 - Math.floor(dice() * 3);
    state.currentChapterIndex = last;
    state.generatedChapters = { [last]: fallbackChapter(state.world, last) };
    state.currentSceneIndex = 0;
    state.currentDialogueIndex = 0;
  } else if (kind === 3) {
    state.currentSceneIndex = Math.floor(dice() * 6);
    state.currentDialogueIndex = Math.floor(dice() * 9);
  }
  return JSON.stringify(file);
}

function written(dice: Dice): string {
  const state: Json = {
    ...createInitialState(),
    mode: "legacy",
    gameStarted: true,
    screen: "dialogue",
  };
  delete state.screenStack;
  delete state.currentPoemScore;
  // A save from before the generated story.
  if (dice() < 0.3)
    for (const key of [
      "mode",
      "world",
      "seed",
      "ledger",
      "outline",
      "genChoiceLog",
    ])
      delete state[key];
  state.currentSceneIndex = pick(dice, [0, 0, 1, 2, 3]);
  return JSON.stringify({
    version: "0.1.0",
    slotId: 2,
    timestamp: 1,
    playtime: 9,
    state,
    chapterTitle: "ch01",
    playerName: "Ash",
  });
}

const LINES = JSON.stringify({
  id: "lines",
  theme: "Order",
  promptText: "Arrange",
  lines: ["one", "two", "three", "four"].map((id, i) => ({
    id,
    text: `line ${id}`,
    flowsWellAfter: i ? [["one", "two", "three"][i - 1]] : [],
    flowsWellBefore: [],
    clashesWith: i === 3 ? ["one"] : [],
    strongOpener: i === 0,
    strongCloser: i === 3,
    emotionalIntensity: [0.2, 0.5, 0.9, 0.7][i],
    toneShift: 0,
  })),
  optimalOrders: [["one", "two", "three", "four"]],
  scoringMode: "flow",
});

// ── A player ────────────────────────────────────────────────────────────────────────────────────────────────────────

const SCREENS = [
  "menu",
  "settings",
  "world_setup",
  "dialogue",
  "cast",
  "journal",
  "save",
  "load",
  "progress",
];
const TEXTS = [
  "",
  "poet",
  "a theatre kid who feels most real on stage",
  "  Ember Tide  HUSH-417 ",
  "{they} said {mc}'s name. {Their} own? — {they're}, {theyve} and {themself}: {nothing} {",
  "Melancholy",
  "gloomy radio night",
];

function blind(dice: Dice): Json {
  const s = store();
  const id = () => pick(dice, WORD_DATABASE).id;
  return pick<() => Json>(dice, [
    () => ({ setScreen: pick(dice, [...SCREENS, "summary", "presentation"]) }),
    () => "goBack",
    () => ({ setLoggedIn: dice() < 0.5 }),
    () => (s.genLoading ? "tick" : "newGame"),
    () => ({ saveSlot: { slot: pick(dice, [0, 1, 3, 9]) } }),
    () => "next",
    () => ({ choose: Math.floor(dice() * 4) }),
    () => "storyNext",
    () => ({ storyChoose: Math.floor(dice() * 4) }),
    () => ({ toggleWord: id() }),
    () => "clearWords",
    () => "submitWords",
    () => "submitLines",
    () => ({
      moveLine: {
        from: Math.floor(dice() * 5),
        to: Math.floor(dice() * 5) - 1,
      },
    }),
    () => "closePresentation",
    () => ({ finishPoem: [id(), id()] }),
    () => ({
      updateAffinity: {
        id: pick(dice, ["luna", "kai", "nobody"]),
        change: pick(dice, [-50, 3, 400, 2000]),
      },
    }),
    () => ({
      setStoryFlag: {
        key: pick(dice, ["poem_1", "last_tone", "x"]),
        value: pick(dice, ["true", "0", '"a"', "2.5"]),
      },
    }),
    () => "saveTimer",
    () => "flush",
    // No screen lets a save be taken up while a chapter is waited for.
    () =>
      s.genLoading
        ? "tick"
        : {
            restore: {
              screen: pick(dice, ["journal", "cast", "progress"]),
              local: storage.get("versecraft-save-0") ?? null,
            },
          },
  ])();
}

/** What somebody who plays would do. */
function wise(dice: Dice, seed: number): Json {
  const s = store();
  const askable = pending.filter(current);
  if (
    askable.length &&
    (s.genLoading || s.isSyncing || waiting || dice() < 0.12)
  ) {
    const asked = pick(dice, askable);
    const local =
      asked.url === "/api/versecraft/save"
        ? (storage.get("versecraft-save-0") ?? null)
        : null;
    return {
      answer: {
        url: asked.url,
        body: asked.body,
        text: reply(dice, asked),
        local,
      },
    };
  }
  if (dice() < 0.02) return "tick";
  if (dice() < 0.02) return { saveSlot: { slot: pick(dice, [1, 3]) } };
  if (dice() < 0.008 && !s.genLoading) {
    const stored = storage.get(`versecraft-save-${pick(dice, [0, 1, 3])}`);
    if (stored) return { load: { local: aged(dice, stored) } };
  }
  if (dice() < 0.002 && !s.genLoading)
    return { continue: { local: storage.get("versecraft-save-0") ?? null } };
  if (seed % 5 === 0) {
    if (s.screen === "dialogue" && s.mode === "legacy") {
      const node = storyScene().node;
      if (!node) return { load: { local: written(dice) } };
      return node.choices
        ? { storyChoose: Math.floor(dice() * node.choices.length) }
        : "storyNext";
    }
    if (s.screen === "puzzle_word_select" && s.currentPuzzle?.wordPool) {
      if (s.selectedWords.length === s.currentPuzzle.requiredWordCount)
        return "submitWords";
      return { toggleWord: pick<Json>(dice, s.currentPuzzle.wordPool).id };
    }
    if (s.screen === "puzzle_word_select" && s.currentPuzzle?.lines) {
      return dice() < 0.6
        ? {
            moveLine: {
              from: Math.floor(dice() * 4),
              to: Math.floor(dice() * 4),
            },
          }
        : "submitLines";
    }
    if (s.screen === "presentation") return "closePresentation";
    if (s.screen === "summary")
      return dice() < 0.7 ? "nextChapter" : "summaryToMenu";
    if (dice() < 0.2) return { startPuzzle: LINES };
    return { load: { local: written(dice) } };
  }
  if (!s.world && !s.genLoading) {
    if (dice() < 0.3) {
      return {
        settings: JSON.stringify({
          playerName: pick(dice, ["Noor", "", "Sam"]),
          playerPronouns: pick(dice, ["she/her", "he/him", "they/them"]),
          attraction: pick(dice, ["men", "women", "everyone", "none"]),
        }),
      };
    }
    return {
      start: {
        seed: pick(dice, [null, null, `Seed ${seed}`, `trace-${seed}-x`]),
        prompt: pick(dice, [null, ...TEXTS]),
        name: pick(dice, [null, "", "Robin"]),
      },
    };
  }
  switch (s.screen) {
    case "dialogue": {
      const node =
        chapterNow()?.scenes[s.currentSceneIndex]?.nodes[
          s.currentDialogueIndex
        ];
      if (dice() < 0.03)
        return { setScreen: pick(dice, ["cast", "settings", "menu"]) };
      return node?.choices?.length
        ? { choose: Math.floor(dice() * node.choices.length) }
        : "next";
    }
    case "gen_poem": {
      if (s.storyFlags[`poem_${s.currentChapterIndex}`])
        return "advanceChapter";
      const words = s.currentGenPoem.words
        .filter(() => dice() < 0.2)
        .slice(0, 6);
      return { finishPoem: words.map((w: Json) => w.id) };
    }
    case "complete":
      return dice() < 0.5
        ? { start: { seed: s.seed, prompt: null, name: null } }
        : { setScreen: "menu" };
    case "menu":
      return dice() < 0.8
        ? { setScreen: "dialogue" }
        : { setScreen: pick(dice, SCREENS) };
    default:
      return dice() < 0.6 ? "goBack" : { setScreen: "dialogue" };
  }
}

/** The data of the store, as `JSON.stringify` has it. */
function snapshot(): Json {
  return JSON.parse(JSON.stringify(store()));
}

export async function* trace(
  seed: number,
): AsyncGenerator<[act: unknown, state: unknown] | [start: unknown]> {
  const dice = mulberry32(seed * 7919 + 13);
  const realRandom = Math.random;
  const realNow = Date.now;
  storage.clear();
  pending = [];
  saveTimer = null;
  soon = [];
  waiting = false;
  useGameStore.setState(
    {
      ...actions,
      ...createInitialState(),
      genLoading: false,
      currentGenPoem: null,
      isLoggedIn: false,
      isSyncing: false,
    } as Json,
    true,
  );
  let now = 1_700_000_000_000 + seed;
  const state = () => ({ state: snapshot(), out, waiting });
  out = [];
  yield [state()];
  // The games the crate keeps are short; those played by the thousand are long.
  const length = seed <= 12 ? 70 + (seed % 7) * 25 : 300 + (seed % 7) * 220;
  try {
    for (let step = 0; step < length; step++) {
      now += 1 + Math.floor(dice() * 5000);
      const turnDice = Math.floor(dice() * 4294967296);
      const probing = dice() < 0.02;
      Math.random = mulberry32(turnDice);
      Date.now = () => now;
      out = [];
      let act: Json;
      if (probing) {
        act = {
          probe: pick(dice, [
            "outline",
            "ledger",
            "bible",
            "dedupe",
            "personalize",
            "words",
            "progress",
          ]),
          text: pick(dice, TEXTS),
          custom: pick(dice, [
            "",
            "ze/zir/zirs",
            "xe, xem",
            "fae",
            "a/b/c/d/e",
          ]),
          number: Math.floor(dice() * 20000),
        };
        out.push({ store: { key: "probe", value: probe(act) } });
        yield [act, state()];
        continue;
      }
      act =
        step === 0
          ? { setLoggedIn: seed % 3 === 0 }
          : dice() < 0.1
            ? blind(dice)
            : wise(dice, seed);
      const before = JSON.stringify([snapshot(), waiting]);
      await does(act);
      while (soon.length) soon.shift()!();
      await flush();
      Math.random = mulberry32(turnDice);
      settle();
      await flush();
      const changed =
        typeof act === "object" && "answer" in act
          ? true
          : JSON.stringify([snapshot(), waiting]) !== before || out.length > 0;
      const turn: Turn = { now, dice: turnDice, act };
      yield [turn, changed ? state() : null];
    }
  } finally {
    Math.random = realRandom;
    Date.now = realNow;
    // Nothing of this game is left under way for the next one.
    for (const asked of pending.splice(0)) asked.answer(null);
    await flush();
  }
}
