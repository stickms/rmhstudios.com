/**
 * A custom HUD's panels over the game, drawn by the HUD editor's own renderer
 * (lib/tf2-game/client/custom-hud/renderer.ts) from the live HUD state. One
 * canvas the size of the game area; it repaints only what changed, inside the
 * HUD store's own ≤30 Hz publish (no frame loop of its own).
 *
 * On a phone the HUD is laid out inside the safe area, like the game's own panels, and panel files
 * that would sit under the touch controls' thumb cluster (the fire / jump / alt-fire buttons) ride up
 * above it: a HUD made for a mouse keeps its ammo readable.
 *
 * The canvas is decoration for assistive tech: the numbers it shows are also
 * in a polite live region, so a screen reader hears health and ammo as it
 * does with the default HUD.
 */

import { useEffect, useMemo, useRef, useSyncExternalStore } from 'react';
import type { TFunction } from 'i18next';
import { useTranslation } from 'react-i18next';
import { addDrawn } from '@/lib/tf2-game/client/custom-hud/drawn';
import type { HudUi } from '@/lib/tf2-game/client/custom-hud/elements';
import { CustomHudRenderer, type PreparedHud } from '@/lib/tf2-game/client/custom-hud/renderer';
import type { HudStore } from '@/lib/tf2-game/client/hud-store';
import type { Rect } from '@/lib/tf2-hud/layout/geometry';
import { NO_INSETS, useHudContext } from '../use-hud';

/**
 * The touch controls' buttons a HUD panel must not sit under — the bottom-right cluster (placed from
 * the right edge) and the small-button column when it runs down the right edge — in CSS px relative to
 * `host`; null when the overlay is not up (a menu is open, or no touch controls).
 */
function touchButtons(host: HTMLElement): Rect[] | null {
  const hud = host.closest('.tf2g-hud');
  const cluster = hud?.querySelectorAll<HTMLElement>('.tf2g-touch .tf2g-touch-btn[data-anchor="right"]');
  if (!cluster?.length) return null;
  const at = host.getBoundingClientRect();
  const rects = [...cluster].map((b) => b.getBoundingClientRect());
  for (const b of hud?.querySelectorAll<HTMLElement>('.tf2g-touch .tf2g-touch-side .tf2g-touch-btn') ?? []) {
    const r = b.getBoundingClientRect();
    if (r.width > 0 && r.left > at.left + at.width / 2) rects.push(r);
  }
  return rects.map((r) => ({
    x: Math.round(r.left - at.left),
    y: Math.round(r.top - at.top),
    w: Math.round(r.width),
    h: Math.round(r.height),
  }));
}

/**
 * The TF2 language strings the in-game panels name (`#TF_Ubercharge`, …), for when neither the HUD nor
 * the game's localisation (`resource/tf_<language>.txt`, published with the HUD base) defines them — before
 * the asset sync has published it. Keys are the tokens, lower-case, without `#`. Any language file wins.
 */
export function hudTokens(t: TFunction): Map<string, string> {
  return new Map([
    ['tf_ubercharge', t('hudtok_ubercharge', { defaultValue: 'ÜBERCHARGE' })],
    ['tf_uberchargeminhud', t('hudtok_ubercharge', { defaultValue: 'ÜBERCHARGE' })],
    ['tf_individualubercharges', t('hudtok_ubercharges', { defaultValue: 'ÜBERCHARGES' })],
    ['tf_individualuberchargesminhud', t('hudtok_ubercharges', { defaultValue: 'ÜBERCHARGES' })],
    ['tf_charge', t('hudtok_charge', { defaultValue: 'CHARGE' })],
    ['tf_ball', t('hudtok_ball', { defaultValue: 'BALL' })],
    ['freezepanel_killer', t('hudtok_killed_by', { defaultValue: 'You were killed by' })],
    ['freezepanel_item', t('hudtok_their_weapon', { defaultValue: 'Their weapon' })],
    ['winpanel_pointsthisround', t('hudtok_points_round', { defaultValue: 'Points this round' })],
    [
      'winpanel_killstreakleader',
      t('hudtok_streak_leader', { defaultValue: 'Longest kill streak' }),
    ],
    ['winpanel_killstreakmaxcount', t('hudtok_streak_count', { defaultValue: 'Kills' })],
    ['building_hud_building', t('hudtok_building', { defaultValue: 'Building…' })],
    [
      'building_hud_sentry_not_built',
      t('hudtok_sentry_not_built', { defaultValue: 'Sentry Gun not built' }),
    ],
    [
      'building_hud_dispenser_not_built',
      t('hudtok_dispenser_not_built', { defaultValue: 'Dispenser not built' }),
    ],
    ['building_hud_disp_sentry_not_built', t('hudtok_not_built', { defaultValue: 'Not built' })],
    [
      'building_hud_tele_not_built',
      t('hudtok_entrance_not_built', { defaultValue: 'Teleporter Entrance not built' }),
    ],
    [
      'building_hud_tele_exit_not_built',
      t('hudtok_exit_not_built', { defaultValue: 'Teleporter Exit not built' }),
    ],
    ['building_hud_sapper_not_built', t('hudtok_sapper', { defaultValue: 'Sapper' })],
    ['building_hud_sentry_upgrade', t('hudtok_upgrade', { defaultValue: 'Upgrade' })],
    ['building_hud_sentry_kills_assists', t('hudtok_kills', { defaultValue: 'Kills' })],
    ['building_hud_tele_charging', t('hudtok_charging', { defaultValue: 'Charging…' })],
    ['building_hud_tele_times_used', t('hudtok_times_used', { defaultValue: 'Times used' })],
    // The kill feed.
    ['msg_captured', t('hudtok_msg_captured', { defaultValue: 'captured' })],
    ['msg_captured_multiple', t('hudtok_msg_captured', { defaultValue: 'captured' })],
    ['msg_defended', t('hudtok_msg_defended', { defaultValue: 'defended' })],
    ['msg_dominating', t('hudtok_msg_dominating', { defaultValue: 'is DOMINATING' })],
    ['msg_revenge', t('hudtok_msg_revenge', { defaultValue: 'got REVENGE on' })],
    ['msg_pickedupflag', t('hudtok_msg_picked_up', { defaultValue: 'picked up the intelligence' })],
    ['msg_capturedflag', t('hudtok_msg_captured_flag', { defaultValue: 'captured the intelligence' })],
    ['msg_defendedflag', t('hudtok_msg_defended_flag', { defaultValue: 'defended the intelligence' })],
    ['deathmsg_suicide', t('hudtok_death_suicide', { defaultValue: 'bid farewell, cruel world' })],
    ['deathmsg_assistedsuicide', t('hudtok_death_finished', { defaultValue: 'finished off' })],
    ['deathmsg_assistedsuicide_multiple', t('hudtok_death_finished', { defaultValue: 'finished off' })],
    ['deathmsg_fall', t('hudtok_death_fall', { defaultValue: 'fell to a clumsy, painful death' })],
    ['tf_object_dispenser', t('building_dispenser', { defaultValue: 'Dispenser' })],
    ['tf_object_tele', t('hudtok_teleporter', { defaultValue: 'Teleporter' })],
    ['tf_object_sentry', t('building_sentry', { defaultValue: 'Sentry Gun' })],
    ['tf_object_sapper', t('hudtok_electro_sapper', { defaultValue: 'Electro Sapper' })],
    // Notifications and warnings.
    ['game_respawntime_now', t('hudtok_respawn_now', { defaultValue: 'Prepare to respawn' })],
    ['game_respawntime_in_sec', t('hudtok_respawn_in_one', { defaultValue: 'Respawn in: 1 second' })],
    ['game_respawntime_in_secs', t('hudtok_respawn_in_secs', { defaultValue: 'Respawn in: %s1 seconds' })],
    ['game_respawntime_next_round', t('hudtok_respawn_next_round', { defaultValue: 'Respawn in: Wait for next round' })],
    ['game_respawntime_stalemate', t('hudtok_respawn_stalemate', { defaultValue: 'No respawning in Sudden Death' })],
    ['tf_arena_norespawning', t('hudtok_respawn_arena', { defaultValue: 'No respawning in Arena Mode' })],
    ['freezepanel_killer_dead', t('hudtok_killed_by_late', { defaultValue: 'You were killed by the late' })],
    ['freezepanel_nemesis', t('hudtok_killed_again_by', { defaultValue: 'You were killed again by' })],
    ['freezepanel_nemesis_dead', t('hudtok_killed_again_by_late', { defaultValue: 'You were killed again by the late' })],
    ['freezepanel_killerobject', t('hudtok_killed_by_object', { defaultValue: 'You were killed by the %objectkiller% of' })],
    ['freezepanel_killerobject_dead', t('hudtok_killed_by_object_late', { defaultValue: 'You were killed by the %objectkiller% of the late' })],
    ['tf_newnemesis', t('hudtok_new_nemesis', { defaultValue: 'New Nemesis' })],
    ['tf_freezenemesis', t('hudtok_nemesis', { defaultValue: 'Nemesis' })],
    ['tf_gotrevenge', t('hudtok_got_revenge', { defaultValue: 'Revenge' })],
    ['tf_cantchangeteamnow', t('hudtok_tf_cantchangeteamnow', { defaultValue: "You can't change team at this time." })],
    ['tf_cantchangeclassnow', t('hudtok_tf_cantchangeclassnow', { defaultValue: "You can't change class at this time." })],
    ['tf_not_enough_resources', t('hudtok_no_metal', { defaultValue: 'Not enough metal' })],
    ['tf_ctf_wrong_goal', t('hudtok_wrong_goal', { defaultValue: 'Take the ENEMY INTELLIGENCE back to YOUR BASE.' })],
    ['tf_ctf_no_tele', t('hudtok_no_tele', { defaultValue: 'You cannot TELEPORT with the INTELLIGENCE' })],
    ['tf_ctf_playerteampickup', t('hudtok_ours_took', { defaultValue: 'Your team TOOK the ENEMY INTELLIGENCE' })],
    ['tf_ctf_playerteamdrop', t('hudtok_ours_dropped', { defaultValue: 'Your team DROPPED the ENEMY INTELLIGENCE' })],
    ['tf_ctf_playerteamreset', t('hudtok_ours_returned', { defaultValue: 'Your INTELLIGENCE was RETURNED' })],
    ['tf_ctf_playerteamcapture', t('hudtok_ours_captured', { defaultValue: 'Your team CAPTURED the ENEMY INTELLIGENCE' })],
    ['tf_ctf_otherteampickup', t('hudtok_theirs_took', { defaultValue: 'Your INTELLIGENCE has been TAKEN' })],
    ['tf_ctf_otherteamdrop', t('hudtok_theirs_dropped', { defaultValue: 'Your INTELLIGENCE has been DROPPED' })],
    ['tf_ctf_otherteamreset', t('hudtok_theirs_returned', { defaultValue: 'The ENEMY INTELLIGENCE was RETURNED' })],
    ['tf_ctf_otherteamcapture', t('hudtok_theirs_captured', { defaultValue: 'Your INTELLIGENCE was CAPTURED' })],
  ]);
}

export default function CustomHudLayer({ hud, store, ui }: { hud: PreparedHud; store: HudStore; ui: HudUi }) {
  const { t } = useTranslation('c-tf2-game');
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const rendererRef = useRef<CustomHudRenderer | null>(null);
  const { safe = NO_INSETS, settings, screen } = useHudContext();
  const touchMode = settings.touch.mode;
  const buttonScale = settings.touch.buttonScale;
  const reserveRef = useRef<Rect[] | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const renderer = new CustomHudRenderer(canvas);
    rendererRef.current = renderer;
    const undraw = addDrawn({ el: canvas, z: 0, read: () => renderer.drawn });
    const host = canvas.parentElement ?? canvas;
    const measure = () => renderer.resize(host.clientWidth, host.clientHeight);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(host);
    const unsub = store.subscribe(() => renderer.update(store.getSnapshot()));
    if (import.meta.env.DEV)
      (window as unknown as { __rmhCustomHud?: CustomHudRenderer }).__rmhCustomHud = renderer;
    return () => {
      undraw();
      unsub();
      ro.disconnect();
      renderer.dispose();
      rendererRef.current = null;
    };
  }, [store]);

  // Placement: the safe area, and the touch buttons, measured again whenever the HUD's layers change (the
  // touch overlay steps aside for a menu and comes back: while it is away the last buttons are kept).
  useEffect(() => {
    const canvas = canvasRef.current;
    const r = rendererRef.current;
    if (!canvas || !r) return;
    const host = canvas.parentElement ?? canvas;
    const place = () => {
      const buttons = touchButtons(host);
      if (buttons) reserveRef.current = buttons;
      else if (touchMode === 'off') reserveRef.current = null;
      r.setPlacement(safe, reserveRef.current);
    };
    place();
    const hud = host.closest('.tf2g-hud');
    if (!hud) return;
    const mo = new MutationObserver(place);
    mo.observe(hud, { childList: true });
    return () => mo.disconnect();
  }, [safe, screen, touchMode, buttonScale]);

  const tokens = useMemo(() => hudTokens(t), [t]);
  useEffect(() => {
    const r = rendererRef.current;
    if (!r) return;
    r.setFallbackTokens(tokens);
    r.setHud(hud);
    r.update(store.getSnapshot(), true);
  }, [hud, store, tokens]);

  useEffect(() => {
    rendererRef.current?.setUi(ui);
  }, [ui]);

  // What the canvas shows, for screen readers (health and ammo, as the default HUD announces them).
  const local = useSyncExternalStore(
    store.subscribe,
    () => store.getSnapshot().local,
    () => null,
  );
  const health = local?.alive ? local.health : null;
  const maxHealth = local?.maxHealth ?? 0;

  return (
    <>
      <canvas
        ref={canvasRef}
        className="tf2g-custom-hud"
        aria-hidden="true"
        data-hud={hud.hud.meta.name}
      />
      {health !== null ? (
        <span className="sr-only" role="status">
          {t('health_aria', {
            defaultValue: 'Health {{health}} of {{max}}',
            health,
            max: maxHealth,
          })}
        </span>
      ) : null}
    </>
  );
}
