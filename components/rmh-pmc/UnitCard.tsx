import { useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { Still } from './motion/Still';
import { MEDIA } from './media';
import type { Capability } from './capabilities';

/**
 * One unit as a two-faced card. Front: its picture and name. Back: a "dossier"
 * with the unit's line and summary.
 *
 * Server HTML, no-JS and reduced motion: both faces are plain content, the back
 * stacked under the front, nothing hidden. Once the page passes `armed` (after
 * hydration, motion allowed) the card gains `.is-3d` and a button over it turns
 * it on its vertical axis, 0.8s with a slight overshoot (CSS), on click, tap,
 * Enter or Space (`aria-pressed`). Hover only leans it. One number, `--unit-turn`,
 * sets both faces' rotation and which one shows (a hard switch while both are
 * edge-on), so no browser shows a face mirrored or both hidden. RTL turns the
 * other way (CSS custom property). The back carries the unit's still as
 * `--unit-img`, dimmed behind the dossier.
 */
export function UnitCard({ unit, armed = false }: { unit: Capability; armed?: boolean }) {
  const { t } = useTranslation('c-rmh-pmc');
  const [flipped, setFlipped] = useState(false);

  return (
    <li id={unit.id} className={`unit${armed ? ' is-3d' : ''}`} data-flipped={flipped ? 'true' : 'false'}>
      <article className="unit-card">
        <div className="unit-face unit-front">
          <Still media={unit.media} fill />
          <h3 className="t-subhead unit-name">{unit.name}</h3>
        </div>
        <div className="unit-face unit-back" style={{ '--unit-img': `url("${MEDIA[unit.media].poster}")` } as CSSProperties}>
          <p className="t-subhead unit-line">{unit.line}</p>
          <p className="t-body unit-body">{unit.body}</p>
        </div>
      </article>
      {armed ? (
        <button
          type="button"
          className="unit-flip"
          aria-pressed={flipped}
          aria-label={t('unit-flip', { defaultValue: 'Dossier: {{name}}', name: unit.name })}
          onClick={() => setFlipped((f) => !f)}
        />
      ) : null}
    </li>
  );
}
