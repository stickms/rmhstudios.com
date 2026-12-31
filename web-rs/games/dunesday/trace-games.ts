/**
 * Seeded games of Solitaire, Spider and Minesweeper played by the React apps' own rules, for Rust to repeat
 * (`tests/games.rs`). The rules live inside the components, so each is cut out of its source between two marks,
 * stripped of its types and run here with stand-ins for what it reaches for.
 *
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/dunesday/trace-games.ts          # the 12 the tests keep
 *   pnpm exec tsx --tsconfig tsconfig.site.json web-rs/games/dunesday/trace-games.ts 2000     # that many, compared now
 */
import { execFileSync } from "node:child_process";
import {
  closeSync,
  mkdtempSync,
  openSync,
  readFileSync,
  rmSync,
  writeSync,
} from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { shuffle } from "../../../lib/core/rng";
import { KEPT, line, type Trace } from "../../../scripts/web-rs/trace-lines";

const ROOT = join(import.meta.dirname, "../../..");
const APPS = join(ROOT, "components/dunesday/os/apps");

// Untyped: these are the apps' own values.
type Any = any;

function cut(file: string, from: RegExp, to: RegExp): string {
  const source = readFileSync(join(APPS, file), "utf8");
  const start = source.search(from);
  const length = source.slice(start).search(to);
  if (start < 0 || length < 0)
    throw new Error(`${file}: a mark is gone (${from}, ${to})`);
  return source
    .slice(start, start + length)
    .replace(/^export \{[^}]*\};$/gm, "")
    .replace(/^export /gm, "");
}

function load(
  code: string,
  given: Record<string, unknown>,
  names: string[],
): Any {
  const body = `${stripTypeScriptTypes(code)}\nreturn { ${names.join(", ")} };`;
  return new Function(...Object.keys(given), body)(...Object.values(given));
}

const clock = { now: 0 };
const fakeDate = { now: () => clock.now };

const cards = load(
  cut("cards.tsx", /export type Suit/, /\/\* -+ text\/i18n/) +
    cut("cards.tsx", /export function cardMetrics/, /\/\* -+ motion/),
  { shuffle },
  [
    "ALL_SUITS",
    "isRed",
    "topOf",
    "makeDeck",
    "faceUp",
    "faceDown",
    "cardMetrics",
    "fanOffsets",
  ],
);

const RULES = [/const STOCK = 0;/, /\/\* -+ component/] as const;
const sol = load(
  cut("SolitaireApp.tsx", ...RULES),
  { ...cards, shuffle, Date: fakeDate },
  [
    "newGame",
    "canPick",
    "pickIndex",
    "legal",
    "applyMove",
    "drawStock",
    "bestDest",
    "fitIndex",
    "findHints",
    "canAutoComplete",
    "autoStep",
  ],
);
const spider = load(
  cut("SpiderApp.tsx", ...RULES),
  { ...cards, shuffle, Date: fakeDate },
  [
    "newGame",
    "runStart",
    "canPick",
    "legal",
    "applyMove",
    "dealRow",
    "bestDest",
    "fitIndex",
    "findHints",
    "hasEmptyColumn",
    "SUIT_SETS",
  ],
);

const MINES = load(
  cut("MinesweeperApp.tsx", /const STORAGE_KEY/, /export default function/),
  { readJson: () => null, writeJson: () => true },
  [
    "LEVELS",
    "validDims",
    "neighbours",
    "emptyGame",
    "placeMines",
    "openCells",
    "maxMines",
  ],
);
const MOVES = stripTypeScriptTypes(
  cut(
    "MinesweeperApp.tsx",
    /const finish = \(g: Game/,
    /\/\* ─+ Pointer plumbing/,
  ),
);
const mineMoves = new Function(
  "game, saved, startedAt, setGame, setElapsed, persist, setLastResult, setAnnounce, setDialog, sfx, t, openCells, placeMines, neighbours, Date",
  `${MOVES}\nreturn { reveal, toggleFlag, chord };`,
) as (...all: unknown[]) => Any;

function mulberry(seed: number) {
  let a = seed | 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Runs `what` with `Math.random` drawn from `seed`. */
function seeded<T>(seed: number, what: () => T): T {
  const real = Math.random;
  Math.random = mulberry(seed);
  try {
    return what();
  } finally {
    Math.random = real;
  }
}

function dice(seed: number) {
  const r = mulberry(seed * 7919 + 13);
  const up = (n: number) => Math.floor(r() * n);
  return { r, up, one: <T>(all: T[]): T => all[up(all.length)]! };
}

const range = (from: number, to: number) =>
  Array.from({ length: to - from }, (_, i) => from + i);
const felt = (
  cardsOf: Any[][],
  w: number,
  h: number,
  cols: number,
  tall: number,
) => {
  const { gap, cw, ch, left } = cards.cardMetrics(w, h, cols, tall);
  return {
    m: { gap, cw, ch, left },
    fans: cardsOf.map((pile) =>
      cards.fanOffsets(pile, ch, h - ch - gap * 3, 0.1, 0.26),
    ),
  };
};

/* --------------------------------------------------------------- Solitaire */

/** A game all but won: foundations to some rank, the rest in runs of alternating colour. */
function solEndgame(d: ReturnType<typeof dice>) {
  const g = seeded(1, () => sol.newGame(d.one([1, 3])));
  const top = 7 + d.up(6);
  let id = 0;
  const card = (suit: string, rank: number, up = true) => ({
    id: id++,
    suit,
    rank,
    up,
  });
  const piles: Any[][] = range(0, 13).map(() => []);
  ["S", "H", "D", "C"].forEach((suit, f) =>
    range(1, top + 1).forEach((rank) => piles[2 + f]!.push(card(suit, rank))),
  );
  [
    ["S", "H"],
    ["H", "S"],
    ["C", "D"],
    ["D", "C"],
  ].forEach((pair, c) => {
    for (let rank = 13; rank > top; rank--)
      piles[6 + c]!.push(card(pair[(13 - rank) % 2]!, rank));
  });
  if (d.r() < 0.4 && piles[6]!.length)
    piles[d.r() < 0.5 ? 0 : 1]!.push({ ...piles[6]!.pop(), up: false });
  if (d.r() < 0.4 && piles[7]!.length > 1)
    piles[7]![0] = { ...piles[7]![0], up: false };
  return { ...g, piles };
}

function solSeen(g: Any, layout: Any) {
  return {
    g,
    hints: sol.findHints(g),
    pick: range(0, 13).map((p) => sol.pickIndex(g, p)),
    best: range(0, 13).flatMap((p) =>
      g.piles[p].flatMap((_: Any, i: number) =>
        sol.canPick(g, p, i) ? [sol.bestDest(g, p, i)] : [],
      ),
    ),
    fit: range(0, 13).flatMap((src) =>
      range(2, 13).map((dst) => sol.fitIndex(g, src, dst)),
    ),
    auto: sol.canAutoComplete(g),
    felt: layout,
  };
}

const solitaire: Trace = function* (seed) {
  const d = dice(seed);
  let layout = felt([], 800, 500, 7, 2.9);
  let g =
    seed % 3 === 0
      ? solEndgame(d)
      : seeded(seed, () => sol.newGame(d.one([1, 3])));
  layout = felt(g.piles.slice(6), 800, 500, 7, 2.9);
  yield [solSeen(g, layout)];
  for (let step = 0; step < 220; step++) {
    clock.now = 1_800_000_000_000 + step * 900;
    const now = clock.now;
    let act: Any;
    let next: Any = null;
    const every = range(0, 13).flatMap((src) =>
      g.piles[src].flatMap((_: Any, i: number) =>
        range(2, 13)
          .map((dst) => ({ src, i, dst }))
          .filter((m) => sol.legal(g, m)),
      ),
    );
    const hints = sol.findHints(g).filter((m: Any) => m.dst >= 0);
    const roll = d.r();
    if (roll < 0.02) {
      const w = 260 + d.up(1200);
      const h = 200 + d.up(800);
      layout = felt(g.piles.slice(6), w, h, 7, 2.9);
      act = { t: "layout", w, h };
      next = g;
    } else if (roll < 0.03 && seed % 3 !== 0) {
      const draw = d.one([1, 3]);
      const fresh = d.up(1_000_000);
      act = { t: "new", draw, seed: fresh };
      next = seeded(fresh, () => sol.newGame(draw));
    } else if (roll < 0.13) {
      const move = { src: d.up(13), i: d.up(14) - 1, dst: d.up(14) - 1 };
      act = { t: "move", ...move, now };
      next =
        move.dst >= 0 && move.i >= 0 && sol.legal(g, move)
          ? sol.applyMove(g, move)
          : null;
    } else if (sol.canAutoComplete(g) && roll < 0.8) {
      act = { t: "auto", now };
      next = sol.autoStep(g);
    } else if (roll < 0.6 && hints.length) {
      const move = hints[d.up(Math.min(2, hints.length))];
      act = { t: "move", ...move, now };
      next = sol.applyMove(g, move);
    } else if (roll < 0.75 && every.length) {
      const move = d.one(every as Any[]);
      act = { t: "move", ...move, now };
      next = sol.applyMove(g, move);
    } else {
      act = { t: "draw", now };
      next = sol.drawStock(g);
    }
    if (next) g = next;
    yield [act, next ? solSeen(g, layout) : null];
  }
};

/* ------------------------------------------------------------------ Spider */

/** A game with few runs left, each cut in pieces across the columns. */
function spiderEndgame(d: ReturnType<typeof dice>) {
  const suits = d.one([1, 2, 4]);
  const g = seeded(1, () => spider.newGame(suits));
  const left = 1 + d.up(3);
  let id = 0;
  const piles: Any[][] = range(0, 19).map(() => []);
  const set = spider.SUIT_SETS[suits];
  const run = (suit: string) =>
    range(0, 13).map((k) => ({ id: id++, suit, rank: 13 - k, up: true }));
  range(0, 8 - left).forEach((f) =>
    piles[1 + f]!.push(...run(set[f % set.length]).reverse()),
  );
  range(0, left).forEach((k) => {
    const all = run(set[(8 - left + k) % set.length]);
    const at = 3 + d.up(8);
    piles[9 + 2 * k]!.push(...all.slice(0, at));
    piles[10 + 2 * k]!.push(...all.slice(at));
  });
  if (d.r() < 0.5) {
    const from = piles[9]!;
    if (from.length > 2) from[0] = { ...from[0], up: false };
  }
  if (d.r() < 0.3)
    range(0, 10).forEach(
      () =>
        piles[10]!.length && piles[0]!.push({ ...piles[10]!.pop(), up: false }),
    );
  return { ...g, piles, done: 8 - left };
}

function spiderSeen(g: Any, layout: Any) {
  return {
    g,
    hints: spider.findHints(g),
    pick: range(0, 19).map((p) => spider.runStart(g.piles[p])),
    best: range(9, 19).flatMap((p) =>
      g.piles[p].flatMap((_: Any, i: number) =>
        spider.canPick(g, p, i) ? [spider.bestDest(g, p, i)] : [],
      ),
    ),
    fit: range(9, 19).flatMap((src) =>
      range(9, 19).map((dst) => spider.fitIndex(g, src, dst)),
    ),
    empty: spider.hasEmptyColumn(g),
    felt: layout,
  };
}

const spiders: Trace = function* (seed) {
  const d = dice(seed);
  let g =
    seed % 3 === 0
      ? spiderEndgame(d)
      : seeded(seed, () => spider.newGame(d.one([1, 1, 2, 4])));
  let layout = felt(g.piles.slice(9), 800, 500, 10, 2.8);
  yield [spiderSeen(g, layout)];
  for (let step = 0; step < 220; step++) {
    clock.now = 1_800_000_000_000 + step * 900;
    const now = clock.now;
    let act: Any;
    let next: Any = null;
    const every = range(9, 19).flatMap((src) =>
      g.piles[src].flatMap((_: Any, i: number) =>
        range(9, 19)
          .map((dst) => ({ src, i, dst }))
          .filter((m) => spider.legal(g, m)),
      ),
    );
    const hints = spider.findHints(g).filter((m: Any) => m.dst >= 0);
    const roll = d.r();
    if (roll < 0.02) {
      const w = 260 + d.up(1200);
      const h = 200 + d.up(800);
      layout = felt(g.piles.slice(9), w, h, 10, 2.8);
      act = { t: "layout", w, h };
      next = g;
    } else if (roll < 0.03 && seed % 3 !== 0) {
      const suits = d.one([1, 2, 4]);
      const fresh = d.up(1_000_000);
      act = { t: "new", suits, seed: fresh };
      next = seeded(fresh, () => spider.newGame(suits));
    } else if (roll < 0.13) {
      const move = { src: d.up(19), i: d.up(14) - 1, dst: d.up(20) - 1 };
      act = { t: "move", ...move, now };
      next =
        move.dst >= 0 && move.i >= 0 && spider.legal(g, move)
          ? spider.applyMove(g, move)
          : null;
    } else if (roll < 0.65 && hints.length) {
      const move = hints[d.up(Math.min(2, hints.length))];
      act = { t: "move", ...move, now };
      next = spider.applyMove(g, move);
    } else if (roll < 0.85 && every.length) {
      const move = d.one(every as Any[]);
      act = { t: "move", ...move, now };
      next = spider.applyMove(g, move);
    } else {
      // A deal is refused while a column is empty (the component's own check).
      act = { t: "deal", now };
      next = spider.hasEmptyColumn(g) ? null : spider.dealRow(g);
    }
    if (next) g = next;
    yield [act, next ? spiderSeen(g, layout) : null];
  }
};

/* ------------------------------------------------------------- Minesweeper */

const minesweeper: Trace = function* (seed) {
  const d = dice(seed);
  const size = () => ({
    rows: 9 + d.up(16),
    cols: 9 + d.up(22),
    mines: 10 + d.up(80),
  });
  const level = d.one([
    "beginner",
    "beginner",
    "beginner",
    "intermediate",
    "expert",
    "custom",
  ]);
  const s: Any = {
    game: null,
    level,
    marks: d.r() < 0.7,
    record: { best: {}, played: {}, won: {} },
    elapsed: 0,
    startedAt: 0,
    last: { time: 0, best: null, isBest: false },
  };
  let custom = MINES.validDims(size()) ?? { rows: 9, cols: 9, mines: 10 };
  const fresh = (dims: Any) => {
    s.game = MINES.emptyGame(dims);
    s.elapsed = 0;
  };
  fresh(level === "custom" ? custom : MINES.LEVELS[level]);
  if (level === "custom") s.game = MINES.emptyGame(custom);
  yield [structuredClone({ field: s, custom })];

  /** One of the component's moves, on a copy. False when it did nothing. */
  const move = (which: "reveal" | "toggleFlag" | "chord", i: number) => {
    let did = false;
    const saved = {
      level: s.level,
      marks: s.marks,
      ...structuredClone(s.record),
    };
    const startedAt = { current: s.startedAt };
    const quiet = () => {};
    const sfx = {
      pop: quiet,
      tick: quiet,
      bloop: quiet,
      undo: quiet,
      fanfare: quiet,
    };
    mineMoves(
      s.game,
      saved,
      startedAt,
      (g: Any) => {
        s.game = g;
        did = true;
      },
      (n: number) => {
        s.elapsed = n;
      },
      (patch: Any) => {
        const next = patch({ ...saved, ...s.record });
        s.record = { best: next.best, played: next.played, won: next.won };
      },
      (last: Any) => {
        s.last = last;
      },
      quiet,
      quiet,
      sfx,
      () => "",
      MINES.openCells,
      MINES.placeMines,
      MINES.neighbours,
      fakeDate,
    )[which](i);
    s.startedAt = startedAt.current;
    return did;
  };

  for (let step = 0; step < 160; step++) {
    clock.now = 1_800_000_000_000 + step * (300 + d.up(3000));
    const now = clock.now;
    const cells = s.game.cells;
    const over = s.game.status === "won" || s.game.status === "lost";
    const where = (test: (c: Any) => boolean) =>
      range(0, cells.length).filter((i) => test(cells[i]));
    const roll = d.r();
    let act: Any;
    let did = false;
    if ((over && roll < 0.6) || roll < 0.02) {
      const next = d.one([
        "beginner",
        "beginner",
        "intermediate",
        "expert",
        "custom",
      ]);
      const typed =
        d.r() < 0.7
          ? size()
          : { rows: d.up(40), cols: d.up(40), mines: d.up(900) - 5 };
      const dims =
        next === "custom" ? MINES.validDims(typed) : MINES.LEVELS[next];
      act = { t: "new", level: next, ...typed };
      if (dims) {
        s.level = next;
        if (next === "custom") custom = dims;
        fresh(dims);
        did = true;
      }
    } else if (roll < 0.12) {
      const which = d.one(["reveal", "flag", "chord"] as const);
      const i = d.up(cells.length);
      act = { t: which, i, now, seed: seed * 1000 + step };
      did = seeded(seed * 1000 + step, () =>
        move(which === "flag" ? "toggleFlag" : which, i),
      );
    } else {
      const safe = where(
        (c) => !c.mine && (c.state === "hidden" || c.state === "q"),
      );
      const mines = where((c) => c.mine && c.state === "hidden");
      const numbers = where((c) => c.state === "open" && c.adj > 0);
      let which: "reveal" | "flag" | "chord" = "reveal";
      let i = s.game.placed && safe.length ? d.one(safe) : d.up(cells.length);
      if (roll < 0.35 && mines.length) [which, i] = ["flag", d.one(mines)];
      else if (roll < 0.45 && numbers.length)
        [which, i] = ["chord", d.one(numbers)];
      act = { t: which, i, now, seed: seed * 1000 + step };
      did = seeded(seed * 1000 + step, () =>
        move(which === "flag" ? "toggleFlag" : which, i),
      );
    }
    yield [act, did ? structuredClone({ field: s, custom }) : null];
  }
};

/* ----------------------------------------------------------------- running */

const KINDS = { solitaire, spider: spiders, minesweeper };

const count = Number(process.argv[2] ?? KEPT);
const folder = count > KEPT ? mkdtempSync(join(tmpdir(), "games-")) : null;
try {
  for (const [kind, trace] of Object.entries(KINDS)) {
    const file = join(
      folder ?? join(import.meta.dirname, "tests"),
      `traces-${kind}.jsonl`,
    );
    const out = openSync(file, "w");
    for (let seed = 1; seed <= count; seed++) writeSync(out, line(trace, seed));
    closeSync(out);
    execFileSync(
      "cargo",
      [
        "test",
        "--release",
        "--locked",
        "-p",
        "dunesday",
        "--test",
        "games",
        kind,
        "--",
        "--nocapture",
      ],
      {
        cwd: join(ROOT, "web-rs"),
        stdio: "inherit",
        env: { ...process.env, ...(folder ? { TRACES: file } : {}) },
      },
    );
    if (folder) rmSync(file);
  }
} finally {
  if (folder) rmSync(folder, { recursive: true, force: true });
}
