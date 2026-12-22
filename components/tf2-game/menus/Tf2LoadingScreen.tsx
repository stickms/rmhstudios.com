/**
 * TF2's loading screen, drawn from the HUD's own files as the game fills them
 * (lib/tf2-game/client/flow/loading-screen.ts): the map's card with its photo and who made it, a tip, and the
 * engine's loading box in the corner. A plain bar stands in until the files are there.
 */

import { useCallback, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { buildLoading } from '@/lib/tf2-game/client/flow/loading-screen';
import type { LoadStage } from '@/lib/tf2-game/client/game-client';
import { TF2_MAPS } from '@/lib/tf2-game/data/maps';
import SceneScreen, { type SceneScreenProps } from '../flow/SceneScreen';
import type { LoadingView } from '../GameCanvas';
import { gameText, useMenuSource } from './use-menu-source';

/** One tip per load, like the game's. */
const roll = () => Math.random();

export default function Tf2LoadingScreen({ view, map, mvm = false }: { view: LoadingView; map?: string; mvm?: boolean }) {
  const { t } = useTranslation('c-tf2-game');
  const source = useMenuSource('tf2');
  const [pick] = useState(roll);
  const info = TF2_MAPS.find((m) => (map ? m.name === map : m.title === view.title));
  const name = map ?? info?.name ?? null;
  const mode = info?.mode ?? null;
  const { title, fraction, onCancel } = view;
  const id = view.stages.find((s) => !s.done)?.id;
  // The words of the engine's own steps (gameui_<language>.txt), for the nearest of this loader's.
  const words: Partial<Record<LoadStage, readonly [token: string, words: string]>> = {
    connect: ['#LoadingProgress_BeginConnect', t('load_connect', { defaultValue: 'Establishing connection to server...' })],
    map: ['#LoadingProgress_LoadMap', t('load_world', { defaultValue: 'Loading world...' })],
    textures: ['#LoadingProgress_PrecacheWorld', t('load_init_world', { defaultValue: 'Initializing world...' })],
  };
  const [token, english] = (id && words[id]) ?? [
    '#LoadingProgress_LoadResources',
    t('load_resources', { defaultValue: 'Loading resources...' }),
  ];
  const stage = gameText(source, token, english);
  const build = useCallback<SceneScreenProps['build']>(
    (b) => buildLoading({ ...b, map: name, title, mode, mvm, fraction, stage, pick }) ?? { scene: { screen: b.screen, nodes: [], images: [] }, targets: [] },
    [name, title, mode, mvm, fraction, stage, pick],
  );
  const pct = Math.round(fraction * 100);
  const loading = t('play_loading', { defaultValue: 'Loading' });
  return (
    <div className="tf2-load">
      <p
        className="sr-only"
        role="progressbar"
        aria-label={`${loading} ${title}`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={pct}
        aria-valuetext={stage}
      />
      {source ? (
        <SceneScreen art={source} build={build} onAction={onCancel} onBack={onCancel} title={loading} z={5} cover />
      ) : (
        <span className="tf2g-play-bar tf2-load-wait" aria-hidden="true">
          <span style={{ width: `${pct}%` }} />
        </span>
      )}
    </div>
  );
}
