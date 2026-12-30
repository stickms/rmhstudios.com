/**
 * What RMHType in Rust takes from the TypeScript as data (`pnpm games:tables`): the course of every layout, the words
 * of its drills, where each character is on each keyboard, the passages a challenge can be sent on, and the icons as
 * the React pages draw them.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  AlertCircle,
  AlertTriangle,
  ArrowLeft,
  Ban,
  BookOpen,
  CalendarCheck,
  Check,
  CheckCircle2,
  ChevronDown,
  Circle,
  Code2,
  Copy,
  Crown,
  Globe,
  GlobeLock,
  GraduationCap,
  Info,
  Keyboard,
  LineChart,
  Loader2,
  Plus,
  RefreshCw,
  RotateCcw,
  Sparkles,
  Star,
  Swords,
  Target,
  Trash2,
  Trophy,
  Undo2,
  User,
  UserX,
  Users,
  WifiOff,
  X,
} from 'lucide-react';
import { wordListFor } from '@/lib/rmhtype/custom-test';
import { KEYBOARD_ROWS, TYPING_LAYOUTS } from '@/lib/rmhtype/keystats';
import { keyboardRows, locate } from '@/lib/rmhtype/layouts';
import { courseFor } from '@/lib/rmhtype/lessons';
import { PASSAGES } from '@/lib/rmhtype/passages';
import { CODE_SNIPPETS } from '@/lib/rmhtype/sources';

/** By the names the Rust screens ask for. */
const ICONS = {
  AlertCircle: AlertCircle,
  AlertTriangle: AlertTriangle,
  ArrowLeft: ArrowLeft,
  Ban: Ban,
  BookOpen: BookOpen,
  CalendarCheck: CalendarCheck,
  Check: Check,
  CheckCircle2: CheckCircle2,
  ChevronDown: ChevronDown,
  Circle: Circle,
  Code2: Code2,
  Copy: Copy,
  Crown: Crown,
  Globe: Globe,
  GlobeLock: GlobeLock,
  GraduationCap: GraduationCap,
  Info: Info,
  Keyboard: Keyboard,
  LineChart: LineChart,
  Loader2: Loader2,
  Plus: Plus,
  RefreshCw: RefreshCw,
  RotateCcw: RotateCcw,
  Sparkles: Sparkles,
  Star: Star,
  Swords: Swords,
  Target: Target,
  Trash2: Trash2,
  Trophy: Trophy,
  Undo2: Undo2,
  User: User,
  UserX: UserX,
  Users: Users,
  WifiOff: WifiOff,
  X: X,
};

/** Every printable character a keyboard here can give. */
const CHARS = [
  ...new Set([
    ...Array.from({ length: 95 }, (_, i) => String.fromCharCode(32 + i)),
    ...TYPING_LAYOUTS.flatMap((layout) => [...keyboardRows(layout).join('')]),
    ...'§éèçàùâêîôûëïüöäñ',
  ]),
];

export default {
  courses: TYPING_LAYOUTS.map((layout) => [layout, courseFor(layout)]),
  words: wordListFor('en'),
  rows: TYPING_LAYOUTS.map((layout) => [layout, keyboardRows(layout)]),
  heat: TYPING_LAYOUTS.map((layout) => [layout, KEYBOARD_ROWS[layout].map((row) => row.join(''))]),
  places: TYPING_LAYOUTS.map((layout) => [
    layout,
    CHARS.flatMap((char) => {
      const at = locate(layout, char);
      return at ? [[char, at.row, at.col, at.shift]] : [];
    }),
  ]),
  // The order `localeCompare` puts single characters in.
  order: [...CHARS].sort((a, b) => a.localeCompare(b)).join(''),
  passages: [...PASSAGES.map((p) => p.id), ...CODE_SNIPPETS.map((s) => `code-${s.id}`)],
  icons: Object.entries(ICONS).map(([name, drawing]) => [
    name,
    renderToStaticMarkup(createElement(drawing, { 'aria-hidden': true }))
      .replace(/^<svg[^>]*?class="/, '')
      .replace(/" aria-hidden="true">/, '\u0000')
      .replace(/<\/svg>$/, ''),
  ]),
};
