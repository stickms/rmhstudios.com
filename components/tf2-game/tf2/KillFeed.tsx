/**
 * The kill feed (HudDeathNotice), top right: "Attacker + Assister [weapon]
 * Victim", names in team colours, the weapon as a stylised label where the
 * game draws its kill icon, crits on a red plate and kills involving you on a
 * light plate. The canvas draws the feed with its icons (custom-hud/kill-feed.ts);
 * this copy is then for screen readers only.
 */

import { useTranslation } from 'react-i18next';
import type { HudKillEntry } from '@/lib/tf2-game/client/hud-state';
import { feedRow } from '@/lib/tf2-game/client/custom-hud/kill-feed';
import { useKillIconLabel } from '../strings';
import { usePanelStyle } from '../use-hud';

export default function KillFeed({
  entries,
  strings,
  srOnly = false,
}: {
  entries: HudKillEntry[];
  /** The HUD's language strings: the words of a capture, a domination. */
  strings: ReadonlyMap<string, string>;
  srOnly?: boolean;
}) {
  const { t } = useTranslation('c-tf2-game');
  const style = usePanelStyle('HudDeathNotice');
  const iconLabel = useKillIconLabel();
  if ((!style && !srOnly) || entries.length === 0) return null;
  return (
    <div className={srOnly ? 'sr-only' : 'tf2g-panel'} style={srOnly ? undefined : style}>
      <ol
        className="tf2g-killfeed"
        aria-live="polite"
        aria-label={t('killfeed_aria', {
          defaultValue: 'Kill feed',
        })}
      >
        {entries.map((k) => {
          const words = feedRow(k, strings);
          const weapon = words.info
            ? words.info
            : k.object
            ? t('kill_destroyed', {
                defaultValue: 'Destroyed',
              })
            : iconLabel(k.icon, k.weaponName, k.customKill);
          return (
            <li key={k.id} className="tf2g-kill" data-local={k.involvesLocal}>
              {k.attacker && !k.selfInflicted ? (
                <span className={`tf2g-kill-name tf2g-team-${k.attacker.team}`}>{k.cappers?.join(', ') ?? k.attacker.name}</span>
              ) : null}
              {k.assister ? (
                <>
                  <span className="tf2g-kill-plus">+</span>
                  <span className={`tf2g-kill-name tf2g-team-${k.assister.team}`}>{k.assister.name}</span>
                </>
              ) : null}
              <span className="tf2g-kill-icon" data-crit={k.crit === 2}>
                {k.crit === 2
                  ? t('kill_crit_prefix', {
                      defaultValue: 'Crit',
                    }) + ' · '
                  : ''}
                {weapon}
              </span>
              <span className={`tf2g-kill-name tf2g-team-${k.victim.team}`}>{words.victim}</span>
            </li>
          );
        })}
      </ol>
    </div>
  );
}
