/**
 * The calculator's sums as the TypeScript does them, for the Rust ones to repeat (`scripts/web-rs/traces.ts`): the
 * notebook's lines, the typeset tree, the plot's geometry and figures, the keypad's arrows, the saved result made
 * small, and graph links. There is no game here, so the state is only what the last act gave. Every number is written
 * as `String(n)`, so that the two JSON writers cannot differ. No `sin`, `ln` or odd power: a test's Rust and Node may
 * differ in their last digit, and in the browser the Rust page calls the browser's own `Math`.
 */
import {
  FN_NARROW,
  FN_WIDE,
  KEYS,
  MAIN,
  keyForInput,
  keyMove,
} from "@/components/rmhcalculator/keys";
import { compactGraphResult } from "@/lib/rmhcalculator/graph-compact";
import { buildGraphLink, parseGraphLink } from "@/lib/rmhcalculator/graph-link";
import { evaluateNotebook } from "@/lib/rmhcalculator/notebook";
import * as plot from "@/lib/rmhcalculator/plot-geometry";
import type { GraphPoint, GraphResult } from "@/lib/rmhcalculator/types";
import { typeset } from "@/lib/rmhcalculator/typeset";

type Rng = () => number;
const rng = (seed: number): Rng => {
  let s = (seed * 2654435761) >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
};
const upTo = (r: Rng, n: number) => Math.floor(r() * n);
const pick = <T>(r: Rng, all: readonly T[]) => all[upTo(r, all.length)]!;

/** Numbers as text, all the way down. */
const told = (v: unknown): unknown =>
  typeof v === "number"
    ? String(v)
    : Array.isArray(v)
      ? v.map(told)
      : v && typeof v === "object"
        ? Object.fromEntries(
            Object.entries(v).flatMap(([k, x]) =>
              x === undefined ? [] : [[k, told(x)]],
            ),
          )
        : v;

/** A number of any size a page meets, some of them on a rounding's edge. */
function some(r: Rng): number {
  switch (upTo(r, 7)) {
    case 0:
      return upTo(r, 21) - 10;
    case 1:
      return (upTo(r, 4000) - 2000) / 8;
    case 2:
      return pick(
        r,
        [
          0, -0, 1.005, 2.5, -2.5, 0.125, 1e21, 1e-7, 1e15, 999999.5, 0.0001,
          12345.6789, 1e4, 1e6,
        ],
      );
    case 3:
      return (r() - 0.5) * 10 ** (upTo(r, 30) - 12);
    case 4:
      return (upTo(r, 200001) - 100000) / 1000;
    case 5:
      return (2 * upTo(r, 1000) + 1) / 2 ** upTo(r, 12);
    default:
      return (r() - 0.5) * 100;
  }
}

const NUMBERS = [
  "0",
  "1",
  "2",
  "5",
  "12",
  "150",
  "20",
  "1,450",
  "3.5",
  ".5",
  "1000000000000000",
  "0.0000001",
  "7",
];
const UNITS = [
  "cm",
  "in",
  "ft",
  "m",
  "km",
  "mi",
  "lb",
  "kg",
  "oz",
  "g",
  "gal",
  "l",
  "cup",
  "ml",
  "h",
  "min",
  "s",
  "day",
  "week",
  "C",
  "F",
  "K",
  "inches",
  "Feet",
  "xy",
];
const WORDS = [
  "rent",
  "x",
  "ans",
  "sum",
  "pi",
  "e",
  "sqrt",
  "of",
  "to",
  "as",
  "in",
  "Total_2",
  "cm",
];
const SIGNS = ["+", "-", "*", "/", "^", "(", ")", "=", "%", "$"];

function term(r: Rng, deep: number): string {
  switch (upTo(r, deep > 2 ? 3 : 7)) {
    case 0:
    case 1:
      return pick(r, NUMBERS);
    case 2:
      return pick(r, WORDS);
    case 3:
      return `(${line(r, deep + 1)})`;
    case 4:
      return `${pick(r, ["sqrt", "abs", "round", "floor", "ceil", "Sqrt"])}(${line(r, deep + 1)})`;
    case 5:
      return `$${pick(r, NUMBERS)}`;
    default:
      return `${pick(r, NUMBERS)} ${pick(r, UNITS)}`;
  }
}
function line(r: Rng, deep = 0): string {
  let out = term(r, deep);
  while (r() < 0.35)
    out += `${pick(r, [" + ", " - ", " * ", " / ", "^2 + ", " of ", " to ", " in ", "% ", " "])}${term(r, deep)}`;
  if (r() < 0.1)
    out += `${pick(r, ["%", ` to ${pick(r, UNITS)}`, " @", ",", " )"])}`;
  return out;
}
function notebook(r: Rng): string {
  return Array.from({ length: 1 + upTo(r, 8) }, () => {
    if (r() < 0.1)
      return pick(r, [
        "",
        "# note",
        "// note",
        "   ",
        pick(r, SIGNS),
        "5 in",
        "2^-2",
        "-$5",
        "1/0",
      ]);
    return r() < 0.3
      ? `${pick(r, ["rent", "x", "ans", "pi", "cm", "toString", "a_1"])} = ${line(r)}`
      : line(r);
  }).join(r() < 0.05 ? "\r\n" : "\n");
}

const PIECES = [
  "1",
  "2.5",
  ".5",
  "x",
  "y",
  "pi",
  "e",
  "+",
  "-",
  "*",
  "/",
  "^",
  "!",
  "%",
  "(",
  ")",
  " ",
  "sin(",
  "asin(",
  "sqrt(",
  "abs(",
  "ln(",
  "log(",
  "xy",
  "=",
  "π",
  "2",
  "x",
  ")",
];
function expression(r: Rng): string {
  if (r() < 0.02) return "1+".repeat(upTo(r, 120)) + "1";
  const built = (deep: number): string => {
    const atom = () =>
      deep > 3 || r() < 0.5
        ? pick(r, ["1", "2.5", "x", "pi", "e", "10"])
        : `${pick(r, ["(", "sin(", "acos(", "sqrt(", "abs("])}${built(deep + 1)})`;
    let out = `${r() < 0.15 ? "-" : ""}${atom()}`;
    while (r() < 0.45)
      out += `${pick(r, ["+", "-", "*", "/", "^", "/", "", " ", "!", "%"])}${atom()}`;
    return out;
  };
  return r() < 0.7
    ? built(0)
    : Array.from({ length: upTo(r, 12) }, () => pick(r, PIECES)).join("");
}

function graph(r: Rng): GraphResult {
  const xMin = upTo(r, 20) - 15 + (r() < 0.3 ? r() : 0);
  const xMax = xMin + pick(r, [1, 10, 20, 6.283185307179586, 0.001]);
  const yMin = upTo(r, 20) - 15;
  const yMax = yMin + pick(r, [2, 10, 40, 1000000]);
  const ticks = (a: number, b: number) =>
    Array.from(
      { length: upTo(r, 9) },
      (_, i) => a + ((b - a) * i) / pick(r, [4, 5, 8]),
    );
  return {
    view: { xMin, xMax, yMin, yMax },
    xTicks: ticks(xMin, xMax),
    yTicks: ticks(yMin, yMax),
    series: Array.from({ length: 1 + upTo(r, 4) }, (_, s) => ({
      expression: `f${s}`,
      points: Array.from({ length: upTo(r, 30) }, (_, i): GraphPoint => {
        const x = r() < 0.05 ? some(r) : xMin + ((xMax - xMin) * i) / 25;
        return [x, r() < 0.12 ? null : yMin - 1 + r() * (yMax - yMin + 2)];
      }),
    })),
  };
}

const KEY_NAMES = [
  "ArrowRight",
  "ArrowLeft",
  "ArrowUp",
  "ArrowDown",
  "PageUp",
  "PageDown",
  "Home",
  "End",
  "a",
];

function geometry(
  r: Rng,
  g: GraphResult,
  width: number,
  height: number,
  px: number,
  py: number,
  key: string,
  at: number[],
) {
  const frame = { width, height, left: 40, right: 20, top: 12, bottom: 31 };
  const scale = plot.plotScale(g.view, frame);
  const { view } = g;
  const xTicks = plot.ticksInView(g.xTicks, view.xMin, view.xMax);
  const placed = plot.placedPoints(g.series, view, scale);
  const series = g.series.map((s) => {
    const runs = plot.seriesRuns(s.points);
    const last = plot.lastPointInView(s.points, view);
    return {
      runs,
      paths: runs.map((run) => plot.runPath(run, scale)),
      timing: plot.runTimings(runs, view, { draw: 2400, drawRuns: 1600 }),
      last,
    };
  });
  const tags = series.flatMap((s) => (s.last ? [scale.sy(s.last.y)] : []));
  const nearest = plot.nearestPoint(placed, px, py);
  return {
    xTicks,
    minor: plot.minorTicks(g.xTicks, view.xMin, view.xMax),
    minorY: plot.minorTicks(g.yTicks, view.yMin, view.yMax),
    kept: plot.fittingLabels(
      xTicks.map(scale.sx),
      xTicks.map((x) => plot.formatTick(x).length * 7.8),
    ),
    nudged: plot.nudgeApart(tags, 14, scale.y0 + 7, scale.y0 + scale.h - 7),
    series,
    nearest,
    step: plot.stepPoint(placed, [at[0]!, at[1]!], key),
    labels: xTicks.map(plot.formatTick),
    values: g.series.flatMap((s) =>
      s.points.slice(0, 3).map(([x]) => plot.formatValue(x)),
    ),
    compact: compactGraphResult(g).series.map((s) => s.points),
  };
}

const QUERY = [
  "tab=graph",
  "tab=graph",
  "f=x",
  "f=sin(x)",
  "f=x%5E2+-+3",
  "f=",
  "f=%20",
  "f=%zz",
  "f=x%00",
  "f=%CF%80",
  "min=-5",
  "max=5",
  "min=1e2",
  "max=abc",
  "min=",
  "min=0x10",
  "min=.5",
  "max=1e10",
  "tab=x",
  "a",
  "&",
  "f=a%26b",
  "max=10.",
  "min=%2D2",
];

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const r = rng(seed);
  yield [{ out: null }];
  for (let step = 0; step < 100; step++) {
    let act: Record<string, unknown>;
    let out: unknown;
    switch (upTo(r, 8)) {
      case 0: {
        const body = notebook(r);
        act = { note: body };
        out = evaluateNotebook(body).map((line) =>
          line.kind === "ok" ? { kind: "ok", text: line.text } : line,
        );
        break;
      }
      case 1: {
        const source = expression(r);
        act = { math: source };
        out = typeset(source);
        break;
      }
      case 2: {
        const g = graph(r);
        const [width, height] = [200 + upTo(r, 900), 150 + upTo(r, 500)];
        const [px, py] = [upTo(r, width), upTo(r, height)];
        const key = pick(r, KEY_NAMES);
        const at = [upTo(r, g.series.length), upTo(r, 6)];
        const placed = plot.placedPoints(
          g.series,
          g.view,
          plot.plotScale(g.view, {
            width,
            height,
            left: 40,
            right: 20,
            top: 12,
            bottom: 31,
          }),
        );
        // The plot only ever steps from a point it has.
        if (!placed[at[0]!]?.[at[1]!]) at[1] = 0;
        act = {
          plot: [JSON.stringify(g), width, height, px, py, key, at[0], at[1]],
        };
        out = told(geometry(r, g, width, height, px, py, key, at));
        break;
      }
      case 3: {
        const query = Array.from({ length: upTo(r, 7) }, () =>
          pick(r, QUERY),
        ).join("&");
        const search = `${r() < 0.5 ? "?" : ""}${r() < 0.6 ? "tab=graph&" : ""}${query}`;
        act = { link: search };
        out = told(parseGraphLink(search));
        break;
      }
      case 4: {
        const functions = Array.from({ length: upTo(r, 6) }, () =>
          expression(r),
        );
        const domain = r() < 0.5 ? null : { min: some(r), max: some(r) };
        act = {
          build: [
            functions,
            domain ? String(domain.min) : null,
            domain ? String(domain.max) : null,
          ],
        };
        out = buildGraphLink("https://rmhstudios.com", { functions, domain });
        break;
      }
      case 5: {
        const n = some(r) || 0;
        act = { num: String(n) };
        out = {
          tick: plot.formatTick(n),
          value: plot.formatValue(n),
          string: String(n),
          fixed: Math.abs(n) < 1e20 ? n.toFixed(upTo(r, 1) + 1) : "",
          two: Math.abs(n) < 1e20 ? n.toFixed(2) : "",
          precision: n.toPrecision(8),
          locale: n.toLocaleString("en-US", { maximumFractionDigits: 8 }),
          money: n.toLocaleString("en-US", {
            minimumFractionDigits: 2,
            maximumFractionDigits: 2,
          }),
        };
        break;
      }
      default: {
        const layout = pick(r, [FN_NARROW, FN_WIDE, MAIN]);
        const from = pick(r, Object.keys(KEYS));
        const key = pick(r, [...KEY_NAMES, "1", "+", "×", "Enter", "x"]);
        const ctrl = r() < 0.3;
        act = {
          key: [[FN_NARROW, FN_WIDE, MAIN].indexOf(layout), from, key, ctrl],
        };
        out = {
          move: keyMove(layout, from as never, key, ctrl),
          input: keyForInput(key),
        };
      }
    }
    yield [act, { out: out ?? null }];
  }
  // A link of nothing is none: the state a game ends in is one the kit's reader can be held to.
  yield [{ build: [[], null, null] }, { out: null }];
}
