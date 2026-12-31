/**
 * The files, the prompt and the calculator as TypeScript has them, for `tests/files.rs` to repeat:
 * `pnpm exec tsx web-rs/games/dunesday/files-trace.ts [count]` writes `tests/files.jsonl`.
 *
 * Ids differ on each side, so a node is named by its path of names, and a tree is the hash of its sorted nodes.
 */
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import * as S from "../../../lib/dunesday/schedule";
import * as P from "../../../lib/dunesday/state";
import { DUNESDAY } from "../../../lib/dunesday/titles";
import * as V from "../../../lib/dunesday/vfs";

function mulberry(seed: number) {
  let a = seed | 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** FNV-1a over UTF-8. */
function hash(text: string): number {
  let h = 0x811c9dc5;
  for (const byte of Buffer.from(text)) h = Math.imul(h ^ byte, 0x01000193);
  return h >>> 0;
}

const NAMES = [
  "a",
  "A",
  "a2",
  "A10",
  "a02",
  "b c",
  "_x",
  "-y",
  "(1)",
  "é.txt",
  "e.txt",
  "f.txt",
  "New folder",
  "New folder (2)",
  "notes.txt",
  "notes (2).txt",
  "pic.svg",
  ".hidden",
  "x.tar.gz",
  "COM1",
  "con.txt",
  "lpt10",
  "bad:name",
  "q?",
  "  spaced  ",
  "dots...",
  "",
  " ",
  "z".repeat(121),
  "Documents",
  "desktop",
  "Zebra",
  "10",
  "9",
  "~t",
  "#1",
  "a.b",
  "a b.txt",
];
const INPUTS = [
  "",
  "..",
  ".",
  "\\",
  "/",
  "c:",
  "C:\\",
  "c:/Users",
  '"Documents"',
  "..\\..",
  "desktop\\..\\documents",
  "nothing",
  "..\\..\\..\\..\\..",
  " documents ",
  "\\users\\ada",
  "d:\\x",
];

const nameOf = (vfs: V.Vfs, id: string | null): string =>
  id && vfs[id]
    ? vfs[id]!.parent
      ? `${nameOf(vfs, vfs[id]!.parent)}/${vfs[id]!.name}`
      : vfs[id]!.name
    : "";

const listed = (vfs: V.Vfs) =>
  Object.values(vfs)
    .map((n) =>
      [
        nameOf(vfs, n.id),
        n.kind,
        n.content?.length ?? -1,
        n.target ?? "",
        n.system ?? "",
        n.deletedFrom ? nameOf(vfs, n.deletedFrom) : "",
        n.virtual ?? "",
      ].join("|"),
    )
    .sort();

function files(seed: number) {
  const r = mulberry(seed);
  const one = <T>(all: readonly T[]) => all[Math.floor(r() * all.length)]!;
  let vfs = V.seed("Ada", [{ id: "planner", name: "Dunesday Planner" }]);
  const acts: unknown[] = [];
  const paths = () => Object.keys(vfs).map((id) => nameOf(vfs, id));
  const find = (path: string) =>
    Object.keys(vfs).find((id) => nameOf(vfs, id) === path) ?? "none";
  // Most acts want a folder or a file of the reader's, not a system one.
  const some = () => {
    const all = paths();
    const own = all.filter((p) => !vfs[find(p)]!.system);
    return r() < 0.7 && own.length ? one(own) : one(all);
  };
  const folder = () =>
    one(paths().filter((p) => vfs[find(p)]!.kind === "folder"));
  for (let i = 0; i < 60; i++) {
    const kind = one([
      "create",
      "create",
      "create",
      "rename",
      "write",
      "move",
      "move",
      "copy",
      "copy",
      "recycle",
      "restore",
      "purge",
      "resolve",
      "resolve",
      "list",
      "path",
    ]);
    const act: Record<string, unknown> = { do: kind };
    let said = "";
    try {
      switch (kind) {
        case "create": {
          act.at = folder();
          act.name = one(NAMES);
          act.kind = one(["folder", "file", "shortcut"]);
          vfs = V.create(vfs, find(act.at as string), {
            name: act.name as string,
            kind: act.kind as V.NodeKind,
            content: act.kind === "file" ? "hello" : undefined,
            target: act.kind === "shortcut" ? "app:run" : undefined,
          }).vfs;
          break;
        }
        case "rename":
          act.at = some();
          act.name = one(NAMES);
          vfs = V.rename(vfs, find(act.at as string), act.name as string);
          break;
        case "write":
          act.at = some();
          act.name = one(["", "x", "two\r\nlines"]);
          vfs = V.writeContent(vfs, find(act.at as string), act.name as string);
          break;
        case "move":
          act.at = some();
          act.to = folder();
          vfs = V.move(vfs, find(act.at as string), find(act.to as string));
          break;
        case "copy":
          act.at = some();
          act.to = folder();
          // A tree copied into itself over and over fills the disk and tells nothing new.
          if (Object.keys(vfs).length > 90) continue;
          vfs = V.copy(vfs, find(act.at as string), find(act.to as string)).vfs;
          break;
        case "recycle":
          act.at = some();
          vfs = V.recycle(vfs, find(act.at as string));
          break;
        case "restore":
          act.at = some();
          vfs = V.restore(vfs, find(act.at as string));
          break;
        case "purge":
          act.at = some();
          vfs = V.purge(vfs, find(act.at as string));
          break;
        case "resolve": {
          act.at = folder();
          const here = find(act.at as string);
          const kids = V.children(vfs, here);
          act.name =
            r() < 0.5 && kids.length
              ? one(kids).name.toUpperCase()
              : one(INPUTS);
          const found = V.resolve(vfs, here, act.name as string);
          said = found ? nameOf(vfs, found) : "-";
          break;
        }
        case "list":
          act.at = folder();
          said = V.children(vfs, find(act.at as string))
            .map((n) => n.name)
            .join("/");
          break;
        case "path":
          act.at = some();
          said = V.pathOf(vfs, find(act.at as string));
          break;
      }
    } catch (e) {
      if (!(e instanceof V.VfsError)) throw e;
      said = `${e.code}: ${e.message}`;
    }
    acts.push({ ...act, said, tree: hash(listed(vfs).join("\n")) });
  }
  return acts;
}

/** A part of a component's source as a module of its own. */
async function cut(component: string, body: (source: string) => string) {
  const source = readFileSync(
    join(
      import.meta.dirname,
      "../../../components/dunesday/os/apps",
      component,
    ),
    "utf8",
  );
  const folder = mkdtempSync(join(tmpdir(), "cut-"));
  const file = join(folder, "part.ts");
  writeFileSync(file, body(source));
  const made = await import(pathToFileURL(file).href);
  rmSync(folder, { recursive: true, force: true });
  return made;
}

const between = (source: string, from: string, to: string) =>
  source.slice(source.indexOf(from), source.indexOf(to));

/** `execute` and what it calls, out of `CmdApp.tsx`, with what the component hands it given by name. */
async function prompt() {
  const made = await cut("CmdApp.tsx", (source) =>
    [
      "export function make(deps: any) {",
      "const { V, S, P, DUNESDAY, t, useOs, openApp, openNode, showMessage, win, setCwd, setColors, num, dayLabel, dateStr, book } = deps;",
      "const { DRIVE, HOME, QUOTA_BYTES, RECYCLE, ROOT, VfsError, byteSize, children, create, isAncestor, pathOf, recycle, resolve } = V;",
      "const { copy: vfsCopy, rename: vfsRename, writeContent } = V;",
      "const { daysBetween, formatMinutes } = S;",
      "const { titleById } = P;",
      "const { state, plan, pct, progress, remainingMinutes, tonight, today } = book;",
      "const RUN_ALIASES: Record<string, string> = {};",
      "let here = HOME;",
      between(source, "/** Which image", "interface Line"),
      between(source, "const notFoundPath", "const append ="),
      "return (cwd: string, raw: string) => { here = cwd; return execute(raw); };",
      "}",
    ].join("\n"),
  );
  return made.make as (
    deps: unknown,
  ) => (cwd: string, raw: string) => { out: string[]; clear?: boolean };
}

const COMMANDS = [
  "help",
  "help dir",
  "HELP Cd",
  "help zz",
  "cls",
  "ver",
  "c:",
  "z:",
  "cd",
  "cd ..",
  "cd..",
  "cd Documents",
  "cd desktop",
  "cd \\",
  "cd \\Users",
  "cd C:\\Users\\Guest",
  "cd /d Documents",
  'cd "Pictures"',
  "cd nothing",
  "cd Read Me.txt",
  "cd ..\\..\\..",
  "dir",
  "DIR",
  "dir Documents",
  "dir *.txt",
  "dir /b",
  "dir nothing",
  "dir Pictures\\Sample*",
  "dir Pictures\\Sample Pictures\\*",
  "dir ..",
  "dir \\",
  "tree",
  "tree \\Users",
  'tree "Read Me.txt"',
  "tree nothing",
  'type "Read Me.txt"',
  "type *.txt",
  "type Desktop",
  'type "Dunesday Planner"',
  'type "Pictures\\Sample Pictures\\*"',
  "type",
  "type nothing",
  "echo",
  "echo.",
  "echo hi",
  "echo  two  ",
  "ECHO.exe x",
  "mkdir x",
  "md a\\b\\c",
  "md x",
  'md "Read Me.txt\\y"',
  "md ..\\z ..\\z",
  "md bad:name",
  "md \\top",
  "md C:\\Users\\n",
  "mkdir",
  "del x",
  "del *.txt",
  "del Documents\\*",
  "del nothing",
  "del",
  'del /q "Read Me.txt"',
  "erase r.txt",
  "rmdir x",
  "rmdir a",
  "rd /s a",
  "rd /S Documents",
  "rmdir Desktop",
  'rmdir "Read Me.txt"',
  "rmdir nothing",
  "rd",
  'ren "Read Me.txt" r.txt',
  "ren x y",
  "ren x",
  "ren x a\\b",
  "ren Documents D",
  'rename r.txt "Marathon notes.txt"',
  "ren nothing x",
  "ren x Documents",
  'copy "Read Me.txt" Documents',
  "copy r.txt r.txt",
  "copy *.txt x",
  "copy *.txt",
  'copy "Read Me.txt" new.txt',
  'copy "Read Me.txt" nosuch\\b',
  "copy x y",
  "copy",
  'copy "Read Me.txt" ..\\Documents\\c.txt',
  'copy "Read Me.txt" "Dunesday Planner"',
  'copy "Dunesday Planner" r.txt',
  "copy new.txt r.txt",
  "whoami",
  "hostname",
  "color",
  "color zz",
  "color 1f",
  "color 77",
  "color 123",
  "title hi",
  "title",
  "taskkill",
  "taskkill /IM nothing",
  "taskkill /im explorer.exe",
  "taskkill /PID 2026",
  "taskkill /IM DWM",
  "ping",
  "ping localhost",
  "ping -t ::1",
  "ping /n DUNESDAY-PC",
  "ping example.com",
  "ipconfig",
  "dunesday",
  "shutdown",
  "nonsense",
  "Foo.exe bar",
  '"quoted',
  ".\\x",
  "x",
  "r.txt",
  "   ",
];

/** What a date or the free space says differs by nature: both sides put a mark for it. */
const plainLine = (line: string) =>
  line.replace(/(Dir\(s\) )[\d,]+( bytes free)/, "$1N$2");

async function console_(seed: number) {
  const r = mulberry(seed);
  const today = "2027-01-15";
  const day = () => S.addDays("2027-01-01", Math.floor(r() * 60));
  const raw = JSON.stringify({
    settings: {
      startDate: day(),
      deadline: r() < 0.5 ? S.addDays(today, Math.floor(r() * 400)) : day(),
      mode: r() < 0.5 ? "pace" : "fit",
      minutesPerDay: Math.floor(r() * 600),
    },
    watched: r() < 0.3 ? { "iron-man": today, "incredible-hulk": day() } : {},
  });
  const state = P.hydrateState(JSON.parse(raw), today);
  const remaining = P.remainingWork(state);
  const plan = S.buildPlan(remaining, P.effectiveSettings(state, today));
  const progress = P.progressOf(state, today);
  const book = {
    state,
    plan,
    progress,
    today,
    remainingMinutes: remaining.reduce((a, w) => a + w.minutes, 0),
    pct: progress.totalMinutes
      ? Math.round((progress.watchedMinutes / progress.totalMinutes) * 100)
      : 0,
    tonight: plan.days.find((d) => d.date === today) ?? null,
  };
  let vfs = V.seed("Guest", [
    { id: "planner", name: "Dunesday Planner" },
    { id: "calendar", name: "Marathon Calendar" },
    { id: "messenger", name: "Dunesday Messenger" },
    { id: "player", name: "Tonight" },
    { id: "ie", name: "Internet Explorer" },
  ]);
  const make = await prompt();
  let cwd: string = V.HOME;
  const fs = (op: (v: V.Vfs) => V.Vfs) => {
    try {
      vfs = op(vfs);
      return null;
    } catch (e) {
      if (e instanceof V.VfsError) return e;
      throw e;
    }
  };
  const t = (_: string, o: Record<string, unknown>) =>
    String(
      o.count === 1 && o.defaultValue_one ? o.defaultValue_one : o.defaultValue,
    ).replace(/\{\{(\w+)\}\}/g, (_m, name) => String(o[name]));
  const noop = () => {};
  const num = (n: number) => n.toLocaleString("en-US");
  const execute = make({
    V,
    S,
    P,
    DUNESDAY,
    t,
    book,
    num,
    dayLabel: (d: string) => d.split("-").map(Number).join("-"),
    dateStr: () => "D",
    useOs: {
      getState: () => ({ vfs, fs, windows: [], close: noop, setTitle: noop }),
    },
    openApp: noop,
    openNode: noop,
    showMessage: noop,
    win: { id: "w" },
    setCwd: (to: string) => (cwd = to),
    setColors: noop,
  });
  const acts: [string, string[]][] = [];
  for (let i = 0; i < 40; i++) {
    const command = COMMANDS[Math.floor(r() * COMMANDS.length)]!;
    const here = vfs[cwd] && !V.isAncestor(vfs, V.RECYCLE, cwd) ? cwd : V.HOME;
    const echo = `${V.pathOf(vfs, here)}>${command}`;
    let shown: string[];
    if (!command.trim()) shown = [echo];
    else {
      const done = execute(here, command);
      shown = done.clear ? [] : [echo, ...done.out, ""];
    }
    acts.push([command, shown.map(plainLine)]);
  }
  return { raw, acts };
}

/** `reduce` and `fmt` are the component's own: read out of its source. */
async function calculator() {
  const source = readFileSync(
    join(
      import.meta.dirname,
      "../../../components/dunesday/os/apps/CalculatorApp.tsx",
    ),
    "utf8",
  );
  const pure = source.slice(
    source.indexOf("type Op ="),
    source.indexOf("const DATE_PANEL_W"),
  );
  const folder = mkdtempSync(join(tmpdir(), "calc-"));
  const file = join(folder, "calc.ts");
  writeFileSync(file, `${pure}\nexport { reduce, fmt, INITIAL };\n`);
  const made = await import(pathToFileURL(file).href);
  rmSync(folder, { recursive: true, force: true });
  return made as {
    reduce: (
      s: Record<string, unknown>,
      key: unknown,
    ) => Record<string, unknown>;
    fmt: (n: number) => string;
    INITIAL: Record<string, unknown>;
  };
}

const KEYS: unknown[] = [
  ...Array.from({ length: 10 }, (_, d) => ({ k: "digit", d: String(d) })),
  ...Array.from({ length: 6 }, (_, d) => ({
    k: "digit",
    d: String(d + 4),
  })).filter((key) => key.d.length === 1),
  { k: "dot" },
  ...["+", "-", "*", "/"].map((op) => ({ k: "op", op })),
  ...["+", "*", "/"].map((op) => ({ k: "op", op })),
  ...[
    "eq",
    "eq",
    "sqrt",
    "inv",
    "neg",
    "pct",
    "back",
    "ce",
    "c",
    "mc",
    "mr",
    "ms",
    "mplus",
    "mminus",
  ].map((k) => ({ k })),
];

const count = Number(process.argv[2] ?? 12);
const calc = await calculator();
const lines: string[] = [];
for (let seed = 1; seed <= count; seed++) {
  const r = mulberry(seed);
  let state = calc.INITIAL;
  const keys: unknown[] = [];
  for (let i = 0; i < 120; i++) {
    const key = KEYS[Math.floor(r() * KEYS.length)]!;
    state = calc.reduce(state, key);
    const line = [
      ...(state.history as string[]),
      ...(state.expr ? [state.expr as string] : []),
    ].join(" ");
    keys.push([
      key,
      state.entry,
      line,
      state.error ?? "",
      state.memory === null ? "" : calc.fmt(state.memory as number),
    ]);
  }
  const numbers = Array.from({ length: 100 }, () => {
    const n =
      (r() < 0.5 ? -1 : 1) *
      (r() < 0.3 ? Math.floor(r() * 1e6) / 1000 : r()) *
      10 ** Math.floor(r() * 50 - 24);
    return [n, calc.fmt(n)];
  });
  lines.push(
    JSON.stringify({
      seed,
      files: files(seed),
      console: await console_(seed),
      keys,
      numbers,
    }),
  );
}
writeFileSync(
  join(import.meta.dirname, "tests/files.jsonl"),
  `${lines.join("\n")}\n`,
);
