/**
 * Neon Driftway's tables for the Rust game (`scripts/web-rs/tables.ts`): the levels, what stands in the road and how
 * often each comes, taken from the TypeScript engine.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import {
  ArrowLeft,
  Camera,
  Check,
  Compass,
  Copy,
  Crown,
  Eye,
  Ghost,
  Glasses,
  Link2,
  Lock,
  LogOut,
  Palette,
  Pause,
  Play,
  RotateCcw,
  Trophy,
  Users,
  type LucideIcon,
} from 'lucide-react';
import { LEVELS } from '@/lib/neon-driftway/constants';
import { LEVEL_POOLS, OBSTACLE_TEMPLATES, TRAFFIC_PAINT, TRUCK_PAINT } from '@/lib/neon-driftway/game';

/** An icon of the React page as markup; its size and colour come from the class given where it stands. */
const icon = (of: LucideIcon) => renderToStaticMarkup(createElement(of, { className: '@class@', 'aria-hidden': true }));

export default {
  icons: {
    arrowLeft: icon(ArrowLeft),
    camera: icon(Camera),
    check: icon(Check),
    compass: icon(Compass),
    copy: icon(Copy),
    crown: icon(Crown),
    eye: icon(Eye),
    ghost: icon(Ghost),
    glasses: icon(Glasses),
    link: icon(Link2),
    lock: icon(Lock),
    logOut: icon(LogOut),
    palette: icon(Palette),
    pause: icon(Pause),
    play: icon(Play),
    rotate: icon(RotateCcw),
    trophy: icon(Trophy),
    users: icon(Users),
  },
  levels: [LEVELS[1], LEVELS[2], LEVELS[3]],
  templates: Object.entries(OBSTACLE_TEMPLATES),
  pools: [LEVEL_POOLS[1], LEVEL_POOLS[2], LEVEL_POOLS[3]],
  paints: { traffic: TRAFFIC_PAINT, truck: TRUCK_PAINT },
};
