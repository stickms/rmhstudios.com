/**
 * The coach-house halls: the lineage hung in three halls you can fly through. Heritage (a later chunk) still draws
 * with it; the Mews' other effects went with the redesign of the index, showroom, model and tariff pages.
 */
import { useTranslation } from 'react-i18next';
import { Flythrough, FlythroughSection } from '@/components/venture-fx';
import { CarsLink, Cta, SectionHead } from '../shared';
import { CoachSilhouette } from '../CoachSilhouette';
import { useModels } from '../models';
import { LINEAGE } from '../lineage';

/* 2 · 3D flythrough: the lineage laid out in three coach-house halls. */
export function CoachHouseHalls() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const halls = [
    { id: 'coach', title: t('fx-hall-coach', { defaultValue: 'The coach house' }), marks: ['1600s', '1700s'] },
    { id: 'early', title: t('fx-hall-early', { defaultValue: 'The workshop' }), marks: ['1783', '1817', '1838'] },
    { id: 'motor', title: t('fx-hall-motor', { defaultValue: 'The motor age' }), marks: ['1897', '1910s'] },
  ];
  return (
    <section className="rmhc-sec rmhc-fx-halls">
      <div className="rmhc-wrap">
        <SectionHead
          kicker={t('fx-hall-kicker', { defaultValue: 'The mews, room by room' })}
          title={t('fx-hall-title', { defaultValue: 'Fly through the halls' })}
          lede={t('fx-hall-lede', { defaultValue: 'The same seven ancestors, hung in three halls. Switch on the flight and scroll through them in depth.' })}
        />
      </div>
      <Flythrough
        enterLabel={t('fx-hall-on', { defaultValue: 'Fly through the halls' })}
        exitLabel={t('fx-hall-off', { defaultValue: 'Back to the page' })}
        navLabel={t('fx-hall-nav', { defaultValue: 'Halls' })}
        className="rmhc-halls"
        toggleClassName="rmhc-cta rmhc-cta-line"
      >
        {halls.map((h) => (
          <FlythroughSection key={h.id} label={h.title} className="rmhc-hall">
            <div className="rmhc-wrap">
              <h3 className="rmhc-title">{h.title}</h3>
              <ul className="rmhc-hall-list">
                {LINEAGE.filter((l) => h.marks.includes(l.mark)).map((l) => {
                  const m = models.find((x) => x.slug === l.slug)!;
                  return (
                    <li key={l.slug}>
                      <CoachSilhouette spec={m.body} frame="body" className="rmhc-hall-svg" />
                      <p className="rmhc-kicker">{l.mark}</p>
                      <p className="rmhc-heading">{m.copy.ancestor}</p>
                      <CarsLink to={`/rmh-cars/models/${l.slug}`} className="rmhc-link">
                        {t('heritage-became', { defaultValue: 'Became {{name}}', name: m.info.name })}
                      </CarsLink>
                    </li>
                  );
                })}
              </ul>
            </div>
          </FlythroughSection>
        ))}
      </Flythrough>
      <div className="rmhc-center">
        <Cta to="/rmh-cars/models" variant="line">
          {t('cta-showroom', { defaultValue: 'Tour the showroom' })}
        </Cta>
      </div>
    </section>
  );
}
