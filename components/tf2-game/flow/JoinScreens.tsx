/**
 * What a player sees between the loading screen and the team menu: the server's message of the day
 * (textwindow.res) and the map's page (mapinfomenu.res), from the HUD's own files.
 */

import { useCallback, useMemo } from 'react';
import { useTranslation } from 'react-i18next';
import { buildMapInfo, buildMotd, type FlowTarget } from '@/lib/tf2-game/client/flow/flow-scene';
import type { Tf2Mode } from '@/lib/tf2-game/data/maps';
import SceneScreen, { type HudArt } from './SceneScreen';

export interface JoinMap {
  name: string;
  title: string;
  mode: Tf2Mode | 'mvm' | null;
}

type At = Parameters<typeof buildMapInfo>[0];

export function Motd({ art, onNext }: { art: HudArt; onNext: () => void }) {
  const { t } = useTranslation('c-tf2-game');
  const title = t('flow_motd_title', { defaultValue: 'Message of the day' });
  const body = t('flow_motd_body', {
    defaultValue:
      'Welcome to your HUD test.\n\nOne friendly bot and one enemy bot stand in front of you. Look at them for target ID, shoot them for damage numbers and the kill feed.\n\nHold Tab for the scoreboard. Press Esc for the menu.',
  });
  const build = useCallback(
    (b: Pick<At, 'source' | 'screen' | 'hover'>) => buildMotd({ source: b.source, screen: b.screen, hover: b.hover, title, body }),
    [title, body],
  );
  return (
    <SceneScreen art={art} build={build} onAction={onNext} onBack={onNext} title={title} text={body} z={20} cover focusFirst className="tf2f-join" />
  );
}

export function MapInfo({ art, map, onNext, onBack }: { art: HudArt; map: JoinMap; onNext: () => void; onBack: () => void }) {
  const { t } = useTranslation('c-tf2-game');
  const fallback = t('flow_map_info_body', { defaultValue: 'A test map: no objective, just room to look at your HUD.' });
  const info = useMemo(() => ({ map: map.name, title: map.title, mode: map.mode }), [map.name, map.title, map.mode]);
  const build = useCallback(
    (b: Pick<At, 'source' | 'screen' | 'hover' | 'hasImage'>) => buildMapInfo({ ...b, ...info, fallback }),
    [info, fallback],
  );
  const act = (a: FlowTarget['action']) => (a.kind === 'request' && a.request === 'back' ? onBack() : onNext());
  return (
    <SceneScreen art={art} build={build} onAction={act} onBack={onNext} title={map.title} z={20} cover focusFirst className="tf2f-join" />
  );
}
