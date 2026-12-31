/**
 * What the calculator in Rust takes from the TypeScript as data (`pnpm games:tables`): the keypad, the units of the
 * notebook, the examples and the drawings of the icons, each written to `data/<name>.json`.
 */
import { createElement, type ComponentType } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import {
  ArrowLeft,
  Check,
  ChevronDown,
  CircleAlert,
  CircleSlash,
  Copy,
  Delete,
  LineChart,
  Link2,
  LoaderCircle,
  NotebookPen,
  Pencil,
  Pi,
  Plus,
  Radical,
  RotateCcw,
  Save,
  Sigma,
  Square,
  Trash2,
  TriangleAlert,
  X,
} from "lucide-react";
import { EXAMPLES } from "@/components/rmhcalculator/GraphingCalculator";
import {
  FN_KEYS,
  FN_NARROW,
  FN_WIDE,
  KEYS,
  MAIN,
  MAIN_KEYS,
} from "@/components/rmhcalculator/keys";
import { UNITS } from "@/lib/rmhcalculator/notebook";

// The strokes React gives where it does not take the library's own.
const strokes: Record<string, number> = {
  back: 1.75,
  pi: 1.75,
  sqrt: 1.75,
  done: 2.5,
  stopped: 2.5,
};

const icons: Record<
  string,
  ComponentType<{ "aria-hidden"?: boolean; strokeWidth?: number }>
> = {
  back: Delete,
  pi: Pi,
  sqrt: Radical,
  "arrow-left": ArrowLeft,
  check: Check,
  done: Check,
  "chevron-down": ChevronDown,
  "circle-alert": CircleAlert,
  "circle-slash": CircleSlash,
  copy: Copy,
  "line-chart": LineChart,
  link: Link2,
  loader: LoaderCircle,
  notebook: NotebookPen,
  pencil: Pencil,
  plus: Plus,
  rotate: RotateCcw,
  save: Save,
  sigma: Sigma,
  stopped: Square,
  trash: Trash2,
  warning: TriangleAlert,
  x: X,
};

export default {
  keys: {
    keys: Object.values(KEYS).map((k) => ({
      id: k.id,
      tone: k.tone,
      text: "text" in k.legend ? k.legend.text : null,
      sup: "text" in k.legend ? (k.legend.sup ?? null) : null,
      glyph: "glyph" in k.legend ? k.legend.glyph : null,
      insert: k.insert ?? null,
      action: k.action ?? null,
      func: Boolean(k.fn),
      strong: Boolean(k.strong),
      wide: k.span === 2,
    })),
    fnWide: FN_WIDE,
    fnNarrow: FN_NARROW,
    main: MAIN,
    fnKeys: FN_KEYS,
    mainKeys: MAIN_KEYS,
  },
  units: Object.entries(UNITS).map(([name, u]) => ({
    name,
    dim: u.dim,
    f: u.f,
    label: u.label,
  })),
  examples: EXAMPLES,
  icons: Object.entries(icons).map(([name, Icon]) => [
    name,
    renderToStaticMarkup(
      createElement(Icon, { "aria-hidden": true, strokeWidth: strokes[name] }),
    ),
  ]),
};
