/**
 * The HUD animation events (`scripts/hudanimations_*.txt`) the game starts as
 * the match changes — so a custom HUD's own animations play in game: the
 * overheal and low-health pulses, the low-ammo pulse, Über ready, the damage
 * dealt, the disguise fade, the labels under the round clock.
 *
 * The player-number events are the editor's own (`animationEvents`, the same
 * triggers its Play mode uses), run on the adapted test states; the rest come
 * from what only the live game knows. Pure; tested in events.test.ts.
 */

import { animationEvents } from '@/lib/tf2-hud/play/anim-events';
import type { TestState } from '@/lib/tf2-hud/fixtures';
import { TF_CLASS_MEDIC } from '../../core/constants';
import type { HudLocalPlayer, HudState } from '../hud-state';
import { clockTags } from './objective';

/** The label under the clock pulses for as long as it is up (`CTFHudTimeStatus::SetExtraTimePanels`). */
const TAG_PULSE = [
  ['overtime', 'OvertimeLabelPulseRed'],
  ['suddendeath', 'SuddenDeathLabelPulseRed'],
] as const;

/** A race's cart close to the end flashes behind (`CTFHudEscort::UpdateAlarmAnimations`). */
const cartAlarm = ({ match: m }: HudState): boolean => m.payloads.length > 1 && m.payloads.some((p) => p.alarm);

/** Events to stop: what they pulse is gone. */
export function hudAnimStops(prev: { state: HudState } | null, next: { state: HudState }): string[] {
  if (!prev) return [];
  const before = clockTags(prev.state);
  const now = clockTags(next.state);
  return TAG_PULSE.filter(([tag]) => before.has(tag) && !now.has(tag)).map(([, event]) => event);
}

export function hudAnimEvents(
  prev: {
    state: HudState;
    test: TestState;
  } | null,
  next: {
    state: HudState;
    test: TestState;
  },
): string[] {
  // The editor stands in for these with its own switches; here the match says when.
  const out = animationEvents(prev?.test ?? null, next.test).filter((e) => e !== 'DamagedPlayer' && !e.startsWith('HudMedicCharged'));
  const a = prev?.state ?? null;
  const b = next.state;
  const la = a?.local ?? null;
  const lb = b.local;
  // CTFHudPlayerClass::Reset, on every spawn, and its fade as a disguise comes, changes or goes.
  const masked = (l: HudLocalPlayer | null) => (l?.alive && l.conditions.disguised ? l.conditions : null);
  const ma = masked(la);
  const mb = masked(lb);
  if (lb?.alive && la && !la.alive) out.push('HudSpyDisguiseHide');
  if (mb && (!ma || ma.disguiseClass !== mb.disguiseClass || ma.disguiseTeam !== mb.disguiseTeam)) out.push('HudSpyDisguiseFadeIn');
  else if (ma && !mb && lb?.alive) out.push('HudSpyDisguiseFadeOut');
  // CHudElementMedicCharge: ready, and for as long as it is being spent.
  const charged = (l: HudLocalPlayer | null) => !!l?.alive && l.cls === TF_CLASS_MEDIC && ((l.meters.uber ?? 0) >= 1 || l.meters.uberDeployed);
  if (charged(lb) !== charged(la)) out.push(charged(lb) ? 'HudMedicCharged' : 'HudMedicChargedStop');
  if (!prev || !a) return out;
  // CDamageAccountPanel: somebody was hurt by the player (not the player himself).
  const dealt = (s: HudState) => s.damageNumbers.reduce((id, d) => Math.max(id, d.id), -1);
  if (dealt(b) > dealt(a)) out.push('DamagedPlayer');

  // The flag flies up to the panel when it is picked up, and again when it is lost.
  const carries = (st: HudState) => st.match.flags.some((f) => f.carriedByLocal);
  if (carries(a) !== carries(b)) out.push('FlagOutline');

  const before = clockTags(a);
  const now = clockTags(b);
  for (const [tag, event] of TAG_PULSE) if (now.has(tag) && !before.has(tag)) out.push(event);

  if (!cartAlarm(a) && cartAlarm(b)) out.push('HudCartAlarmPulse');
  else if (cartAlarm(a) && !cartAlarm(b)) out.push('HudCartAlarmPulseStop');

  return out;
}
