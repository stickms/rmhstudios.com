/** What the shell of the Source games takes from React as it is (`pnpm games:tables source-shell`): icons, the drawn
 *  parts of the menus, the names of actions, and each game's maps. */
import {
  ArrowBigDown,
  ArrowBigUp,
  ChevronLeft,
  Flashlight,
  Hand,
  Lock,
  Megaphone,
  Menu,
  MessageSquare,
  MousePointer2,
  Shrink,
  Smartphone,
  VenetianMask,
  Zap,
} from 'lucide-react';
import { readFileSync } from 'node:fs';
import { createElement, type ComponentType, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { ChapterArt, SourceBackdrop, SourceGlyph } from '@/components/sp-game/source-art';
import { GAME_MAPS } from '@/lib/tf2-game/assets/game-maps';

const read = (file: string) => readFileSync(new URL(`../../../${file}`, import.meta.url), 'utf8');

/** The names of actions, whose keys are not made from the action's own word everywhere. */
const actions = [
  ...read('components/tf2-game/menus/action-labels.ts').matchAll(
    /(\w+): t\('(act_\w+)', \{\s*defaultValue: '([^']+)'/g,
  ),
].map(([, id, key, text]) => ({ id, key, text }));

const shape = (icon: ComponentType) =>
  renderToStaticMarkup(createElement(icon))
    .replace(/^<svg[^>]*>/, '')
    .replace(/<\/svg>$/, '');
const draw = (element: ReactElement) => renderToStaticMarkup(element);
const art = (game: 'hl2' | 'portal') => ({
  // The drawn scene alone: the game's own picture goes over it.
  scene: /<div class="gui-scene">(.*?)<\/div>/s.exec(draw(createElement(SourceBackdrop, { game, src: null })))![1],
  glyph: draw(createElement(SourceGlyph, { game })),
  chapter: draw(createElement(ChapterArt, { game })),
});

export default {
  shell: {
    icons: Object.entries({
      ArrowBigDown,
      ArrowBigUp,
      ChevronLeft,
      Flashlight,
      Hand,
      Lock,
      Megaphone,
      Menu,
      MessageSquare,
      MousePointer2,
      Shrink,
      Smartphone,
      VenetianMask,
      Zap,
    }).map(([id, icon]) => ({ id, shape: shape(icon) })),
    actions,
    hl2: art('hl2'),
    portal: art('portal'),
    maps: (['hl2', 'portal', 'csgo'] as const).map((game) => ({
      game,
      maps: GAME_MAPS[game].map(({ name, title }) => ({ name, title })),
    })),
  },
};
