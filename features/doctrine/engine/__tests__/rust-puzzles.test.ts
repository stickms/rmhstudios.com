/**
 * Doctrine is answered by the Rust server too (web-rs/crates/api/src/endpoints/doctrine), which has a copy of the puzzle
 * generator, the XP table and the ranks. These hold the copies to what is here; the Rust tests read the same file.
 * `UPDATE_DOCTRINE_PUZZLES=1` writes it anew.
 */
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { RANKS, XP_ACTIONS } from "../constants";
import {
  generatePuzzle,
  getSeedForDate,
  stripSolution,
} from "../puzzle-engine";
import type { PuzzleMode } from "../types";

const RUST = join(
  import.meta.dirname,
  "../../../../web-rs/crates/api/src/endpoints/doctrine",
);
const FILE = join(RUST, "doctrine-puzzles.json");
const MODES: PuzzleMode[] = [
  "alibi",
  "spectrum",
  "outcast",
  "chainlink",
  "impostor",
];

function puzzles() {
  return Array.from({ length: 28 }, (_, day) =>
    new Date(Date.UTC(2026, 11, 20 + day * 3)).toISOString().slice(0, 10),
  ).flatMap((date) =>
    MODES.map((mode) => {
      const seed = getSeedForDate(date, mode);
      const content = generatePuzzle(mode, seed, date).content as Record<
        string,
        unknown
      >;
      return {
        mode,
        date,
        seed,
        content,
        shown: stripSolution(mode, content),
      };
    }),
  );
}

describe("the Rust copy of Doctrine's engine", () => {
  it("has the puzzles the generator makes today", () => {
    const expected = { puzzles: puzzles() };
    if (process.env.UPDATE_DOCTRINE_PUZZLES)
      writeFileSync(FILE, `${JSON.stringify(expected)}\n`);
    expect(JSON.stringify(JSON.parse(readFileSync(FILE, "utf8")))).toBe(
      JSON.stringify(expected),
    );
  });

  it("pays what XP_ACTIONS says", () => {
    const rust = readFileSync(join(RUST, "xp.rs"), "utf8");
    for (const [action, worth] of Object.entries(XP_ACTIONS))
      if (typeof worth === "number")
        expect(rust).toContain(`"${action}" => ${worth},`);
    expect(rust).toContain("(streak as f64 * 2.5).floor()");
    expect(XP_ACTIONS.PUZZLE_SOLVE_STREAK_BONUS(3)).toBe(7);
  });

  it("has the ranks", () => {
    const rust = readFileSync(join(RUST, "reputation.rs"), "utf8");
    for (const { name, minXp, badge } of RANKS) {
      const escaped = [...badge]
        .map((c) => `\\u{${c.codePointAt(0)!.toString(16)}}`)
        .join("");
      expect(rust).toContain(`("${name}", ${minXp}, "${escaped}")`);
    }
  });
});
