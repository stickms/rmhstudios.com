/**
 * What Synapse Storm in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. The drawings are the React components' own markup.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  Activity,
  Brain,
  Check,
  CheckCircle,
  ChevronDown,
  ChevronUp,
  Circle,
  Copy,
  Crown,
  Layers,
  Link2,
  LogOut,
  Settings2,
  SlidersHorizontal,
  Target,
  Timer,
  Trophy,
  Users,
  Zap,
} from 'lucide-react';
import { CATEGORY_COLORS, CATEGORY_LABELS, SHAPE_COLOR_NAMES } from '@features/synapse-storm/engine/types';
import {
  AFFIXES,
  AFFIX_DISTRACTORS,
  CATEGORY_SETS,
  FLING_INSTRUCTIONS,
  META_INSTRUCTIONS,
  NOT_PALINDROMES,
  PALINDROMES,
  WORDS_BY_LENGTH,
} from '@features/synapse-storm/engine/words';
import { MenuBackdrop } from '@features/synapse-storm/ui/MenuBackdrop';
import { colorGlyph } from '@features/synapse-storm/engine/assist-profile';

const icons = {
  activity: Activity,
  brain: Brain,
  check: Check,
  checkCircle: CheckCircle,
  chevronDown: ChevronDown,
  chevronUp: ChevronUp,
  circle: Circle,
  copy: Copy,
  crown: Crown,
  layers: Layers,
  link: Link2,
  logOut: LogOut,
  settings: Settings2,
  sliders: SlidersHorizontal,
  target: Target,
  timer: Timer,
  trophy: Trophy,
  users: Users,
  zap: Zap,
};

const colors = Object.keys(SHAPE_COLOR_NAMES);

export default {
  words: {
    byLength: Object.values(WORDS_BY_LENGTH),
    categorySets: CATEGORY_SETS,
    affixes: AFFIXES,
    affixDistractors: AFFIX_DISTRACTORS,
    palindromes: PALINDROMES,
    notPalindromes: NOT_PALINDROMES,
  },
  texts: {
    fling: FLING_INSTRUCTIONS,
    meta: META_INSTRUCTIONS,
    categoryColors: CATEGORY_COLORS,
    categoryLabels: CATEGORY_LABELS,
    shapeColors: colors.map((hex) => ({
      hex,
      name: SHAPE_COLOR_NAMES[hex]!,
      glyph: colorGlyph(hex),
    })),
  },
  art: {
    // Each without a size: the page sets the one it wants.
    icons: Object.fromEntries(
      Object.entries(icons).map(([name, Icon]) => [
        name,
        renderToStaticMarkup(createElement(Icon, { size: '1em', 'aria-hidden': true })),
      ]),
    ),
    backdrop: renderToStaticMarkup(createElement(MenuBackdrop)),
  },
};
