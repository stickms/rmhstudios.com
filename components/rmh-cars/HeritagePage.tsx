/**
 * Heritage: the carriage each body descends from, turned through in date order
 * (pinned chapters), and the words the coach-house left in the language of the
 * car. The history is real; the Mews' claim on it is affectionate.
 */
import { useTranslation } from 'react-i18next';
import { useMewsMotion } from './motion/useMewsMotion';
import { PinnedChapters } from './motion/PinnedChapters';
import { CarsLink, ClosingBand, Cta, PageHero, SectionHead } from './shared';
import { FrameOrnament } from './ornament';
import { CoachSilhouette } from './CoachSilhouette';
import { useModels } from './models';
import { LINEAGE } from './lineage';
import { CoachHouseHalls } from './fx/effects';
import { Genie } from '@/components/venture-fx';

export function HeritagePage() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const ref = useMewsMotion<HTMLDivElement>();
  const words = [
    {
      word: t('word-coach', { defaultValue: 'Coach' }),
      gloss: t('word-coach-gloss', {
        defaultValue: 'From Kocs, a village in Hungary whose wheelwrights built a light, sprung carriage in the fifteenth century. The kocsi szekér, the cart of Kocs, gave the word to most of Europe.',
      }),
    },
    {
      word: t('word-cab', { defaultValue: 'Cab' }),
      gloss: t('word-cab-gloss', {
        defaultValue: 'Short for cabriolet, a light two-wheeled carriage with a folding hood, let out for hire in Paris and then in London.',
      }),
    },
    {
      word: t('word-dashboard', { defaultValue: 'Dashboard' }),
      gloss: t('word-dashboard-gloss', {
        defaultValue: 'A board across the front of a carriage that stopped the mud dashed up by the horses’ hooves. The name moved to the panel in front of the driver when the horses went.',
      }),
    },
    {
      word: t('word-chauffeur', { defaultValue: 'Chauffeur' }),
      gloss: t('word-chauffeur-gloss', {
        defaultValue: 'French for one who heats: the stoker who kept up steam in an early steam car. The job outlived the boiler.',
      }),
    },
    {
      word: t('word-limousine', { defaultValue: 'Limousine' }),
      gloss: t('word-limousine-gloss', {
        defaultValue: 'From the Limousin region of France, whose shepherds wore a hooded cloak. The covered compartment of the first limousines was thought to resemble it.',
      }),
    },
  ];

  return (
    <div ref={ref} className="rmhc-page">
      <PageHero
        kicker={t('heritage-kicker', { defaultValue: 'Heritage' })}
        title={t('heritage-title', { defaultValue: 'From coach-house to kerb' })}
        line={t('heritage-line', {
          defaultValue: 'A mews was the row of stables and coach-houses behind a great house. Every body in ours is named for the carriage that did its job first.',
        })}
      />

      <PinnedChapters
        label={t('heritage-chapters-label', { defaultValue: 'The lineage, in date order' })}
        chapters={LINEAGE.map(({ slug, mark }) => {
          const m = models.find((x) => x.slug === slug)!;
          return {
            id: slug,
            mark,
            content: (
              <>
                <FrameOrnament crown />
                <p className="rmhc-kicker">{mark}</p>
                <h2 className="rmhc-title">{m.copy.ancestor}</h2>
                <p className="rmhc-illum">{m.copy.ancestry}</p>
                <div className="rmhc-chapter-foot">
                  <CoachSilhouette spec={m.body} frame="body" className="rmhc-chapter-svg" />
                  <CarsLink to={`/rmh-cars/models/${slug}`} className="rmhc-link">
                    {t('heritage-became', { defaultValue: 'Became {{name}}', name: m.info.name })}
                  </CarsLink>
                </div>
              </>
            ),
          };
        })}
      />

      <CoachHouseHalls />

      <section className="rmhc-sec rmhc-sec-dark">
        <div className="rmhc-wrap">
          <SectionHead
            kicker={t('heritage-words-kicker', { defaultValue: 'Lexicon' })}
            title={t('heritage-words-title', { defaultValue: 'Words the coach-house left behind' })}
          />
          <dl className="rmhc-lexicon">
            {words.map((w) => (
              <Genie key={w.word} className="rmhc-lexicon-entry">
                <dt className="rmhc-heading">{w.word}</dt>
                <dd>{w.gloss}</dd>
              </Genie>
            ))}
          </dl>
        </div>
      </section>

      <ClosingBand line={t('heritage-closing', { defaultValue: 'The horses have gone. The coach still comes to the door.' })}>
        <Cta to="/rmh-cars/models">{t('cta-showroom', { defaultValue: 'Tour the showroom' })}</Cta>
        <Cta to="/rmh-cars/ride" variant="line">
          {t('cta-ride', { defaultValue: 'Request a ride' })}
        </Cta>
      </ClosingBand>
    </div>
  );
}
