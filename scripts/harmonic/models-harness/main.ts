/**
 * A bare page that runs the Harmonic client without the site (no SSR, no database): a canvas, the
 * HUD store and input state, `createHarmonicClient`. Used by `models-smoke.ts` to check the entity
 * renderer drawing the procedural models. Exposes `window.__rmhGame` like the play page does.
 */
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import i18next from 'i18next';
import { initReactI18next } from 'react-i18next';
import '../../../components/shared/app-theme.css';
import '../../../components/harmonic-game/harmonic.css';
import '../../../components/tf2-game/tf2-game.css';
import HarmonicHud from '../../../components/harmonic-game/HarmonicHud';
import HarmonicGameUi from '../../../components/harmonic-game/HarmonicGameUi';
import { isHarmonicHud } from '../../../lib/harmonic-game/client/hud-state';
import { createHarmonicClient } from '../../../lib/harmonic-game/client/harmonic-client';
import { createHudStore } from '../../../lib/tf2-game/client/hud-store';
import { createInputState } from '../../../lib/tf2-game/client/input';
import { loadSettings } from '../../../lib/tf2-game/client/settings';

const canvas = document.getElementById('game') as HTMLCanvasElement;
const params = new URLSearchParams(location.search);
const level = params.get('level') ?? undefined;
// `touch=1`: mount Harmonic's whole in-game UI (HarmonicGameUi) with the touch controls forced on, as a phone gets it.
const touch = params.get('touch') === '1';
let settings = loadSettings('hl2');
if (touch) settings = { ...settings, touch: { ...settings.touch, mode: 'on' } };
const bake = (params.get('bake') as 'off' | 'fast' | 'full' | null) ?? undefined;
const compile = {
  cull: (params.get('cull') as 'off' | 'covered' | 'trim' | 'split' | null) ?? undefined,
  vis: params.get('vis') === 'all' ? ('all' as const) : undefined,
};
// `bump=off` / `post=off`: the realistic-graphics switches (H7.2), for before/after shots.
const graphics = { bump: params.get('bump') !== 'off', post: params.get('post') !== 'off' };
const store = createHudStore({ game: 'hl2' });
const input = createInputState();
const client = createHarmonicClient({
  canvas,
  inputTarget: canvas,
  store,
  input,
  settings,
  callbacks: {
    onPhase: (p) => {
      document.title = `harmonic:${p}`;
    },
    onError: (e) => {
      document.title = 'harmonic:error';
      console.error('client error', e);
    },
  },
  level,
  bake,
  compile,
  graphics,
});
(window as unknown as { __rmhGame: unknown }).__rmhGame = client;
(window as unknown as { __rmhInput: unknown }).__rmhInput = input;
void client.start();

// The HUD overlay (English defaults), so screenshots show the meters and the frost edge.
void i18next.use(initReactI18next).init({ lng: 'en', resources: {} });
const hudRoot = createRoot(document.getElementById('hud') as HTMLElement);
const renderUi = () => {
  hudRoot.render(
    createElement(HarmonicGameUi, {
      game: 'hl2',
      store,
      input,
      settings,
      onSettingsChange: (next) => {
        settings = next;
        renderUi();
      },
      onDisconnect: () => {},
    }),
  );
};
if (touch) {
  store.subscribe(renderUi);
  renderUi();
}
store.subscribe(() => {
  if (touch) return;
  const ext = store.getSnapshot().ext;
  hudRoot.render(
    isHarmonicHud(ext)
      ? createElement(HarmonicHud, {
          hud: ext,
          now: store.getSnapshot().now,
          subtitleSize: 'medium',
          showSubtitles: true,
        })
      : null,
  );
});
