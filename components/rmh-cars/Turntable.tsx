/**
 * The turntable: one body at a time in 3D (the rideshare's liquid car stage, its cage re-inked by the page's palette
 * through the `--site-*` tokens), with the body's elevation standing in the same box while three.js loads, and when
 * it cannot.
 *
 * The stage pulls in three.js, so it is a lazy chunk fetched only on a page that shows it, never part of the entry.
 * `className` lets each page place it; the tokens come from the `.rmhc-site-tokens` wrapper in rmh-cars.css.
 */
import { lazy } from 'react';
import { useTranslation } from 'react-i18next';
import { ArrivalSuspense } from '@/components/ui/arrive';
import type { MewsModel } from './models';
import { Elevation } from './Elevation';

const LiquidCarStage = lazy(() =>
  import('@/components/rideshare/cars/LiquidCarStage').then((m) => ({ default: m.LiquidCarStage })),
);

export function Turntable({ model, className = '' }: { model: MewsModel; className?: string }) {
  const { t } = useTranslation('c-rmh-cars');
  const description = t('stage-description-wire', {
    defaultValue: '{{name}}, drawn as a wireframe on a turntable. {{blurb}}',
    name: model.info.name,
    blurb: model.copy.blurb,
  });
  return (
    <div className={`rmhc-site-tokens rmhc-turntable ${className}`}>
      <ArrivalSuspense
        fallback={
          <div className="rmhcar-stage rmhc-turntable-fallback">
            <Elevation spec={model.body} frame="body" title={description} className="rmhc-turntable-svg" strokeWidth={1.75} />
          </div>
        }
      >
        <LiquidCarStage spec={model.body} name={model.info.name} description={description} />
      </ArrivalSuspense>
    </div>
  );
}
