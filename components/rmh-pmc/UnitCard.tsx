import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Still } from './motion/Still';
import { prefersReducedMotion } from './motion/prefers';
import type { Capability } from './capabilities';

/**
 * One unit as a two-faced card. Front: its picture and name. Back: a "dossier"
 * with the unit's line and summary.
 *
 * Server HTML, no-JS and reduced motion: both faces are plain content, the back
 * stacked under the front, nothing hidden. After hydration (motion allowed) the
 * card gains `.is-3d` and a button over it turns it on its vertical axis, 0.8s
 * with a slight overshoot (CSS), on click, tap, Enter or Space (`aria-pressed`).
 * Hover only leans it. The faces swap visibility mid-turn so no browser shows
 * the front mirrored. RTL turns the other way (CSS custom property).
 */
export function UnitCard({ unit }: { unit: Capability }) {
  const { t } = useTranslation('c-rmh-pmc');
  const [armed, setArmed] = useState(false);
  const [flipped, setFlipped] = useState(false);

  useEffect(() => {
    setArmed(!prefersReducedMotion());
  }, []);

  return (
    <li id={unit.id} className={`unit${armed ? ' is-3d' : ''}`} data-flipped={flipped ? 'true' : 'false'}>
      <article className="unit-card">
        <div className="unit-face unit-front">
          <Still media={unit.media} fill />
          <h3 className="t-heading unit-name">{unit.name}</h3>
        </div>
        <div className="unit-face unit-back">
          <p className="t-heading unit-line">{unit.line}</p>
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
