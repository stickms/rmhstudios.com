/**
 * Estimate a trip in any class before booking: a distance slider, the seven
 * classes as a radio group, and the rideshare's own fare breakdown (the same
 * component and sum the ride page shows), re-inked in the Mews' palette.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { FareBreakdown } from '@/components/rideshare/FareBreakdown';
import type { RideClassId } from '@/lib/rideshare/classes';
import { useModels } from './models';
import { FrameOrnament } from './ornament';

/** Average city speed the estimate assumes for the time component, km/h. */
export const ESTIMATE_KMH = 30;

export function FareEstimator() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const [km, setKm] = useState(8);
  const [classId, setClassId] = useState<RideClassId>('RMH_X');
  const seconds = Math.round((km / ESTIMATE_KMH) * 3600);

  return (
    <div className="rmhc-frame rmhc-estimator" data-rise="">
      <FrameOrnament />
      <div className="rmhc-estimator-controls">
        <label htmlFor="rmhc-km" className="rmhc-field-label">
          {t('estimator-distance', { defaultValue: 'Trip distance' })}
          <output htmlFor="rmhc-km" className="rmhc-field-value">
            {t('estimator-km', { defaultValue: '{{km}} km', km })}
          </output>
        </label>
        <input id="rmhc-km" type="range" min={1} max={60} value={km} onChange={(e) => setKm(Number(e.target.value))} className="rmhc-range" />
        <p className="rmhc-note">
          {t('estimator-assumes', { defaultValue: 'Time is estimated at {{kmh}} km/h, a typical city average.', kmh: ESTIMATE_KMH })}
        </p>
        <fieldset className="rmhc-classes">
          <legend className="rmhc-field-label">{t('estimator-class', { defaultValue: 'Class' })}</legend>
          {models.map((m) => (
            <label key={m.slug} className="rmhc-class-option">
              <input type="radio" name="rmhc-class" value={m.info.id} checked={classId === m.info.id} onChange={() => setClassId(m.info.id)} />
              <span>{m.info.name}</span>
            </label>
          ))}
        </fieldset>
      </div>
      <div className="rmhc-app rmhc-estimator-result">
        <FareBreakdown distanceMeters={km * 1000} durationSeconds={seconds} classId={classId} />
      </div>
    </div>
  );
}
