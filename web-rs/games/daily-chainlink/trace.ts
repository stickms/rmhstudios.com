/** Days of Chainlink as the TypeScript plays them, for the Rust to repeat (`pnpm games:traces daily-chainlink`). */
import {
  ASSOCIATION_MAP,
  computeChainlinkScore,
  generateChainlinkPuzzle,
  isValidAssociation,
} from "@/lib/daily-puzzles/chainlink";
import { getPuzzleNumber } from "@/lib/daily-puzzles/seed";
import { generateChainlinkShare } from "@/lib/daily-puzzles/share";
import { dateOf, days } from "../daily/days";

const KEYS = Object.keys(ASSOCIATION_MAP);

/** A chain that walks the map from a word, so that most links are good. */
function walk(from: string, length: number, n: number): string[] {
  const out: string[] = [];
  let at = from.toLowerCase();
  for (let i = 0; i < length; i++) {
    const next =
      ASSOCIATION_MAP[at]?.[(n + i * 7) % (ASSOCIATION_MAP[at]!.length || 1)];
    at = (n + i) % 9 === 0 || !next ? KEYS[(n * 31 + i) % KEYS.length]! : next;
    out.push((n + i) % 5 === 0 ? ` ${at.toUpperCase()} ` : at);
  }
  return out;
}

function play(date: string, chain: string[]) {
  const puzzle = generateChainlinkPuzzle(dateOf(date));
  const full = [
    puzzle.startWord,
    ...chain.map((w) => w.trim()),
    puzzle.endWord,
  ];
  const links = full.slice(1).map((w, i) => isValidAssociation(full[i]!, w));
  const length = chain.length + 2;
  const score = computeChainlinkScore(length);
  const share = generateChainlinkShare(
    getPuzzleNumber(dateOf(date)),
    puzzle.startWord,
    puzzle.endWord,
    length,
    score,
    puzzle.parLinks,
  );
  return { puzzle, links, score, share };
}

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const all = days(seed, 30);
  yield [play(all[0]!, ["light"])];
  for (const [i, date] of all.entries()) {
    const act = {
      date,
      chain: walk(
        generateChainlinkPuzzle(dateOf(date)).startWord,
        1 + ((seed + i) % 6),
        seed * 13 + i,
      ),
    };
    yield [act, play(act.date, act.chain)];
  }
}
