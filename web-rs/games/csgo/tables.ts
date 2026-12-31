/** What the page takes from React as it is (`pnpm games:tables csgo`): the icons of the menu and the drawn Dust II. */
import {
  Bot,
  Check,
  Crosshair,
  Globe,
  KeyRound,
  LogIn,
  Play,
  Power,
  RefreshCw,
  Server,
  Settings,
  X,
} from 'lucide-react';
import { createElement, type ComponentType } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { CS_LOGO, CsScene } from '@/components/csgo-game/cs-art';

const shape = (icon: ComponentType) =>
  renderToStaticMarkup(createElement(icon))
    .replace(/^<svg[^>]*>/, '')
    .replace(/<\/svg>$/, '');

export default {
  art: {
    logo: CS_LOGO,
    scene: renderToStaticMarkup(createElement(CsScene)),
    icons: Object.entries({
      Bot,
      Check,
      Crosshair,
      Globe,
      KeyRound,
      LogIn,
      Play,
      Power,
      RefreshCw,
      Server,
      Settings,
      X,
    }).map(([id, icon]) => ({ id, shape: shape(icon) })),
  },
};
