/**
 * What Laundry Sort in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. The solver's own numbers are typed in `solver.rs`, where the traces hold them.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  AlertTriangle,
  Check,
  Copy,
  Crown,
  Flame,
  Home,
  Link2,
  Loader2,
  LogIn,
  LogOut,
  Medal,
  Play,
  RefreshCw,
  RotateCcw,
  Search,
  Share2,
  ShoppingBasket,
  Swords,
  Timer,
  Trophy,
  UserX,
  Users,
  WashingMachine,
  X,
} from 'lucide-react';
import * as rules from '@features/laundry-sort/engine/constants';
import { UNTIMED_SCHEDULE_SEC } from '@features/laundry-sort/engine/assist-profile';
import { KIND_WEIGHTS } from '@features/laundry-sort/engine/match';
import { GARMENT_KINDS, SOURCES } from '@features/laundry-sort/engine/patterns';
import { WeaveMark } from '@features/laundry-sort/ui/hud/WeaveMark';

/** The inside of an icon: the `<svg>` around it is written where it is used. */
const inside = (icon: typeof X) =>
  renderToStaticMarkup(createElement(icon))
    .replace(/^<svg[^>]*>/, '')
    .replace(/<\/svg>$/, '');

export default {
  rules: {
    substeps: rules.SUBSTEPS,
    maxTicksPerFrame: rules.MAX_TICKS_PER_FRAME,
    arena: rules.ARENA,
    bin: rules.BIN,
    camera: rules.CAMERA,
    washes: rules.WASH_COLORS.map(({ id, labelKey, hex, weave }) => ({ id, labelKey, hex, weave })),
    score: rules.SCORE,
    durations: rules.MATCH_DURATIONS,
    difficulties: rules.DIFFICULTIES.map((id) => ({ id, ...rules.DIFFICULTY_TUNING[id] })),
    maxLiveGarments: rules.MAX_LIVE_GARMENTS,
    scorePublishMs: rules.SCORE_PUBLISH_MS,
    untimedScheduleSec: UNTIMED_SCHEDULE_SEC,
    kinds: GARMENT_KINDS.map((id) => {
      const { cols, rows, spacing, drag, thickness, rows_ } = SOURCES[id];
      return { id, weight: KIND_WEIGHTS[id], cols, rows, spacing, drag, thickness, cut: rows_ };
    }),
  },
  art: {
    icons: Object.fromEntries(
      Object.entries({
        alert: AlertTriangle,
        basket: ShoppingBasket,
        check: Check,
        copy: Copy,
        crown: Crown,
        flame: Flame,
        home: Home,
        link: Link2,
        loader: Loader2,
        'log-in': LogIn,
        'log-out': LogOut,
        medal: Medal,
        play: Play,
        refresh: RefreshCw,
        again: RotateCcw,
        search: Search,
        share: Share2,
        swords: Swords,
        timer: Timer,
        trophy: Trophy,
        'user-x': UserX,
        users: Users,
        washer: WashingMachine,
        x: X,
      }).map(([name, icon]) => [name, inside(icon)]),
    ),
    /** The mark of each wash, in the washes' order, its size left open. */
    marks: rules.WASH_COLORS.map(({ weave, hex }) =>
      renderToStaticMarkup(createElement(WeaveMark, { weave, color: hex }))
        .replace(/^<svg[^>]*>/, '')
        .replace(/<\/svg>$/, ''),
    ),
  },
};
