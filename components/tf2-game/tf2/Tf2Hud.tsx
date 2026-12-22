/**
 * The TF2 in-game HUD: every always-on panel of the default HUD composed over
 * the view (the menus are GameHud's). Panels read the snapshot from the store
 * and place themselves from the layout table.
 *
 * With a custom HUD (`custom`), the panels its `.res` files define — health,
 * class, ammo, meters, buildings, disguise, the KOTH clocks, target ID, the
 * freeze and win panels — are drawn by its own canvas (custom-hud/CustomHudLayer); what
 * the game makes at run time (timer, points, flags, cart, kill feed,
 * messages, crosshair) stays here, placed by the HUD's hudlayout.res.
 */

import type { ReactNode } from 'react';
import type { HudState } from '@/lib/tf2-game/client/hud-state';
import { respawnText } from '@/lib/tf2-game/client/custom-hud/death-panels';
import { notificationText } from '@/lib/tf2-game/client/custom-hud/hud-elements';
import { AmmoPanel, ItemEffectMeter, MedicCharge, StickyCharge } from './AmmoPanel';
import { Crosshair, DamageNumbers, ScopeOverlay } from './Crosshair';
import EngineerStatus from './EngineerStatus';
import HealthPanel from './HealthPanel';
import KillFeed from './KillFeed';
import ObjectiveStatus from './ObjectiveStatus';
import TargetId from './TargetId';
import { CenterMessages, DisguiseStatus, FreezeCam, RespawnPanel, WinPanel } from './RoundPanels';

const noText = () => undefined;

export default function Tf2Hud({
  state,
  hideCrosshair,
  custom = false,
  customBuildings = false,
  customSpectator = false,
  customLayer = null,
  locked = false,
  readText,
  strings,
}: {
  state: HudState;
  /** The HUD's language strings, the game's own stand-ins under them. */
  strings: ReadonlyMap<string, string>;
  /** The HUD's files: a prebuilt notification's words are in its own. */
  readText?: (path: string) => string | undefined;
  /** The scoreboard is up: it hides every HUD element (`LockRenderGroup`). */
  locked?: boolean;
  hideCrosshair: boolean;
  /** A custom HUD's canvas draws the `.res`-defined panels. */
  custom?: boolean;
  /** …including the Engineer's building panels. */
  customBuildings?: boolean;
  /** …and the spectator GUI (its respawn text): the game's own stays for screen readers only. */
  customSpectator?: boolean;
  /** The custom HUD's canvas: over the sniper scope, under everything the game draws itself. */
  customLayer?: ReactNode;
}) {
  const local = state.local;
  const zoomed = !!local?.alive && local.conditions.zoomed;
  const team = local?.team ?? 0;
  const dead = !!local && !local.alive && local.team >= 2;
  const note = state.notification;
  const notice = note ? { id: note.id, text: notificationText(note, { strings, readText: readText ?? noText }) } : null;
  if (locked)
    return (
      <>
        {customLayer}
        <KillFeed entries={state.killfeed} strings={strings} srOnly />
      </>
    );
  return (
    <>
      {zoomed && !custom ? <ScopeOverlay charge={local?.meters.sniperCharge ?? null} /> : null}
      {customLayer}
      {state.mvm ? null : <ObjectiveStatus match={state.match} team={team} custom={custom} />}
      <KillFeed entries={state.killfeed} strings={strings} srOnly={custom} />
      <CenterMessages messages={state.center} notice={notice} strings={strings} drawn={custom} />
      {custom && !customBuildings && local?.engineer && local.alive && local.team >= 2 ? (
        <EngineerStatus engineer={local.engineer} team={local.team} />
      ) : null}
      {!custom && local && local.team >= 2 && local.cls > 0 ? (
        <>
          {local.alive ? <HealthPanel local={local} /> : null}
          <AmmoPanel local={local} />
          <StickyCharge local={local} />
          <MedicCharge local={local} />
          <ItemEffectMeter local={local} />
          <DisguiseStatus local={local} />
          {local.engineer && local.alive ? <EngineerStatus engineer={local.engineer} team={local.team} /> : null}
        </>
      ) : null}
      {local ? <RespawnPanel local={local} text={respawnText(state, strings)} freeze={!!state.freezecam} srOnly={custom && customSpectator} /> : null}
      {!custom && dead && state.freezecam ? <FreezeCam freeze={state.freezecam} /> : null}
      {!custom && state.target ? <TargetId target={state.target} /> : null}
      {!custom && state.match.win ? <WinPanel win={state.match.win} /> : null}
      {custom && state.match.win ? (
        <div className="sr-only">
          <WinPanel win={{ ...state.match.win, nextRoundIn: null }} />
        </div>
      ) : null}
      {!custom && local?.alive && !zoomed ? <DamageNumbers numbers={state.damageNumbers} /> : null}
      <Crosshair drawn={custom} hidden={hideCrosshair || zoomed || !local?.alive || local.conditions.taunting} />
    </>
  );
}
