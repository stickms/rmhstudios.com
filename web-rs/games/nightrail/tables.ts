/**
 * What Nightrail in Rust takes from the TypeScript game as data (`pnpm games:tables`): the five lines, the tricks and
 * the icons the React screens draw.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  ArrowDown,
  ArrowDownLeft,
  ArrowDownRight,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpLeft,
  ArrowUpRight,
  BookOpen,
  Boxes,
  Camera,
  ChevronsUp,
  Copy,
  Download,
  Flame,
  Gauge,
  Lock,
  LogOut,
  Play,
  RotateCcw,
  Send,
  Share2,
  Timer,
  Trophy,
  Wind,
  X,
} from 'lucide-react';
import { TRICK_LIST } from '@features/nightrail/engine/constants';
import { LEVELS, LEVEL_ORDER } from '@features/nightrail/engine/levels';

const icons = {
  ArrowDown,
  ArrowDownLeft,
  ArrowDownRight,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpLeft,
  ArrowUpRight,
  BookOpen,
  Boxes,
  Camera,
  ChevronsUp,
  Copy,
  Download,
  Flame,
  Gauge,
  Lock,
  LogOut,
  Play,
  RotateCcw,
  Send,
  Share2,
  Timer,
  Trophy,
  Wind,
  X,
};

export default {
  levels: LEVEL_ORDER.map((id) => ({
    ...LEVELS[id],
    features: LEVELS[id].features.map(({ consumed: _, ...feature }) => feature),
  })),
  tricks: TRICK_LIST,
  icons: Object.fromEntries(
    Object.entries(icons).map(([name, icon]) => [
      name,
      // What stands inside the `svg`: the class and size are said where it is drawn.
      renderToStaticMarkup(createElement(icon)).replace(/^<svg[^>]*>|<\/svg>$/g, ''),
    ]),
  ),
};
