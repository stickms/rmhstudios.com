/** TF2's matchmaking dashboard over the main menu or the Esc menu: its bar, side panels, queue and match-ready card. */

import { useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { buildDashboard, type FlowTarget } from '@/lib/tf2-game/client/flow/flow-scene';
import type { FlowRequest } from '@/lib/tf2-game/client/flow/flow-state';
import SceneScreen, { type HudArt } from './SceneScreen';
import type { Flow } from './use-flow';

/** The main menu's and the Esc menu's own lists have these; the bar only repeats them. */
const inMenu = (a: FlowTarget['action']) =>
  a.kind === 'find' ||
  (a.kind === 'request' && (a.request === 'quit' || a.request === 'resume' || a.request === 'disconnect'));

/** One notch of the wheel, in the HUD's units (`CExScrollingEditablePanel::OnMouseWheeled`). */
const WHEEL_STEP = 24;

export default function Dashboard({
  art,
  flow,
  inGame,
  onRequest,
}: {
  art: HudArt;
  flow: Flow;
  inGame: boolean;
  onRequest: (request: FlowRequest) => void;
}) {
  const { t } = useTranslation('c-tf2-game');
  const { state, now, send } = flow;
  // The countdown is all the clock changes: whole seconds, and only while the card is up.
  const at = state.found && !state.found.joining ? now : 0;
  const build = useCallback(
    (b: Pick<Parameters<typeof buildDashboard>[0], 'source' | 'screen' | 'hover'>) =>
      buildDashboard({ source: b.source, screen: b.screen, hover: b.hover, flow: state, now: at, inGame }),
    [state, at, inGame],
  );
  const act = (a: FlowTarget['action']) => {
    if (a.kind === 'request') onRequest(a.request);
    else if (a.kind !== 'command') send(a);
  };
  const open = state.panels.length > 0;
  return (
    <SceneScreen
      art={art}
      build={build}
      onAction={act}
      title={t('flow_dashboard', { defaultValue: 'Matchmaking' })}
      z={30}
      cover={open || !!state.found}
      listedBehind={open ? undefined : inMenu}
      onOutside={() => send({ kind: 'close' })}
      onWheel={({ scroll }, dy) => {
        if (scroll?.max && dy) send({ kind: 'scroll', to: Math.max(0, Math.min(scroll.max, scroll.at + Math.sign(dy) * WHEEL_STEP)) });
      }}
      onBack={open ? () => send({ kind: 'return' }) : undefined}
    />
  );
}
