/**
 * The showroom turntable: one body at a time in 3D (the existing liquid-glass
 * stage, `components/rideshare/cars/LiquidCarStage`, its cage re-inked in gilt
 * by the Mews' token wrapper), with the coach silhouette standing in the same
 * box while three.js loads, and when it cannot.
 *
 * The stage pulls in three.js, so it is a lazy chunk fetched only on a page
 * that shows it, never part of the site's entry.
 */
import { lazy } from 'react';
import { useTranslation } from 'react-i18next';
import { ArrivalSuspense } from '@/components/ui/arrive';
import type { MewsModel } from './models';
import { CoachSilhouette } from './CoachSilhouette';
import { FrameOrnament } from './ornament';

const LiquidCarStage = lazy(() =>
  import('@/components/rideshare/cars/LiquidCarStage').then((m) => ({ default: m.LiquidCarStage })),
);

export function Turntable({ model }: { model: MewsModel }) {
  const { t } = useTranslation('c-rmh-cars');
  const description = t('stage-description', {
    defaultValue: '{{name}}, drawn as a gilt wireframe on a turntable. {{blurb}}',
    name: model.info.name,
    blurb: model.copy.blurb,
  });
  return (
    <div className="rmhc-frame rmhc-turntable rmhc-app">
      <FrameOrnament crown />
      <ArrivalSuspense
        fallback={
          <div className="rmhcar-stage rmhc-turntable-fallback">
            <CoachSilhouette spec={model.body} frame="body" title={description} className="rmhc-turntable-svg" />
          </div>
        }
      >
        <LiquidCarStage spec={model.body} name={model.info.name} description={description} />
      </ArrivalSuspense>
    </div>
  );
}
