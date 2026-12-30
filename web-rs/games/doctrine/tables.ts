/**
 * What RMH Strategies in Rust takes from the TypeScript app as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  ArrowLeft,
  ArrowUpDown,
  Check,
  ChevronDown,
  ChevronUp,
  Clock,
  Copy,
  ExternalLink,
  Eye,
  EyeOff,
  Flame,
  GripVertical,
  House,
  ListOrdered,
  Lock,
  MessageSquare,
  Moon,
  Puzzle,
  RotateCcw,
  Settings,
  Share2,
  Shield,
  Target,
  TriangleAlert,
  Trophy,
  User,
  UserPlus,
  Zap,
} from 'lucide-react';
import {
  CURRENT_PHASE,
  DI_BOOST_THRESHOLD,
  DI_MIN_REACTIONS,
  DI_SUPPRESS_THRESHOLD,
  RANKS,
  SAHUR_WINDOW,
  TIERS,
} from '@features/doctrine/engine/constants';
import { ACTION_LABEL_KEYS } from '@features/doctrine/engine/ledger';
import { LOCALES, LOCALE_LABELS } from '@/lib/i18n/config';

const icons = {
  'arrow-left': ArrowLeft,
  'arrow-up-down': ArrowUpDown,
  check: Check,
  'chevron-down': ChevronDown,
  'chevron-up': ChevronUp,
  clock: Clock,
  copy: Copy,
  external: ExternalLink,
  eye: Eye,
  'eye-off': EyeOff,
  flame: Flame,
  grip: GripVertical,
  house: House,
  ledger: ListOrdered,
  lock: Lock,
  message: MessageSquare,
  moon: Moon,
  puzzle: Puzzle,
  rotate: RotateCcw,
  settings: Settings,
  share: Share2,
  shield: Shield,
  target: Target,
  alert: TriangleAlert,
  trophy: Trophy,
  user: User,
  'user-plus': UserPlus,
  zap: Zap,
};

/** What stands inside the `<svg>`. */
const inner = (markup: string) => markup.slice(markup.indexOf('>') + 1, markup.lastIndexOf('</svg>'));

export default {
  facts: {
    ranks: RANKS,
    tiers: Object.fromEntries(Object.values(TIERS).map(({ id, name, color }) => [id, { name, color }])),
    phase: CURRENT_PHASE.name,
    sahur: {
      xpMultiplier: SAHUR_WINDOW.xpMultiplier,
      greeting: SAHUR_WINDOW.greeting,
    },
    divisive: {
      boost: DI_BOOST_THRESHOLD,
      suppress: DI_SUPPRESS_THRESHOLD,
      minReactions: DI_MIN_REACTIONS,
    },
    labels: Object.entries(ACTION_LABEL_KEYS),
    locales: LOCALES.map((code) => [code, LOCALE_LABELS[code]]),
  },
  icons: Object.fromEntries(
    Object.entries(icons).map(([name, icon]) => [name, inner(renderToStaticMarkup(createElement(icon)))]),
  ),
};
