/** Target ID: who is under the crosshair (`CTargetID`), their health and a Medic's ÜberCharge, on their team's plate. */

import { useTranslation } from 'react-i18next';
import type { HudTarget } from '@/lib/tf2-game/client/hud-state';
import { usePanelStyle } from '../use-hud';
import { HealthCross } from './HealthPanel';

export default function TargetId({ target }: { target: HudTarget }) {
  const { t } = useTranslation('c-tf2-game');
  const style = usePanelStyle('CMainTargetID');
  return (
    <div className={`tf2g-target tf2g-team-${target.team}`} style={style} data-testid="target-id">
      <div className="tf2g-target-plate">
        <span className="tf2g-target-health">
          <HealthCross fraction={target.health / Math.max(1, target.maxHealth)} className="tf2g-target-cross" />
          <span className="tf2g-target-number">{Math.max(0, Math.round(target.health))}</span>
        </span>
        <span className="tf2g-target-words">
          <span className="tf2g-target-name">{target.name}</span>
          {target.uber !== null ? (
            <span className="tf2g-target-data">
              {t('target_uber', { defaultValue: 'ÜberCharge: {{pct}}%', pct: Math.round(target.uber * 100) })}
            </span>
          ) : null}
        </span>
      </div>
    </div>
  );
}
