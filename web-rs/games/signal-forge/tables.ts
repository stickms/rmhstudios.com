/**
 * What Signal Forge in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. The drawings are the React components' own markup, with the act's colours left open.
 */
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { SIGNAL_FORGE_ACHIEVEMENT_NAMES } from '@features/signal-forge/engine/achievements';
import { ASCENSION } from '@features/signal-forge/engine/balance';
import { CARDS, STARTER_DECK } from '@features/signal-forge/engine/data/cards';
import { ENCOUNTERS, ENEMIES } from '@features/signal-forge/engine/data/enemies';
import { EVENTS } from '@features/signal-forge/engine/data/events';
import { RELICS } from '@features/signal-forge/engine/data/relics';
import { LABELS } from '@features/signal-forge/engine/labels';
import { TUTORIAL_STEPS } from '@features/signal-forge/engine/tutorial';
import { ACT_INK, Body } from '@features/signal-forge/ui/art/EnemyArt';
import { Backdrop } from '@features/signal-forge/ui/art/Backdrop';
import { ICON, STROKED, WAVE_PATH } from '@features/signal-forge/ui/art/glyphs';

const open = { plate: '@plate@', plateDark: '@dark@', trim: '@trim@', glow: '@glow@', core: '@core@' };
const shapes = [...new Set(ENEMIES.map((enemy) => enemy.shape))].sort();
const scenes = ['menu', 1, 2, 3] as const;

export default {
  cards: { cards: CARDS, starter: STARTER_DECK },
  relics: RELICS,
  enemies: { enemies: ENEMIES, encounters: ENCOUNTERS },
  events: EVENTS,
  texts: { ascension: ASCENSION, labels: LABELS, tutorial: TUTORIAL_STEPS, achievements: SIGNAL_FORGE_ACHIEVEMENT_NAMES },
  art: {
    icons: Object.fromEntries(
      Object.entries(ICON).map(([name, d]) => [name, { d, stroked: STROKED.has(name as keyof typeof ICON) }]),
    ),
    waves: WAVE_PATH,
    inks: ACT_INK,
    shapes: Object.fromEntries(
      shapes.map((shape) => [
        shape,
        renderToStaticMarkup(createElement(Body, { shape, ink: open, coreId: '@id@' })),
      ]),
    ),
    backdrops: Object.fromEntries(
      scenes.map((scene) => [scene, renderToStaticMarkup(createElement(Backdrop, { scene }))]),
    ),
  },
};
