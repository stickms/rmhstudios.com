/**
 * /rmh-fashion/lookbook — all sixteen looks hung salon-style, frame against frame, floor to ceiling, as the
 * Académie hung the Salon of the Louvre. Each frame swings on its nail as it comes into view and settles.
 */
import { useTranslation } from 'react-i18next';
import { Disintegrate } from '@/components/venture-fx';
import { outfitForLook } from '@/lib/fashion/collections';
import { useCollections } from './copy';
import { Cta, FLink, PageHero } from './shared';
import { Bow, GiltFrame } from './ornament';
import { FashionPlate } from './FashionPlate';
import { FashionPage } from './motion/FashionPage';
import { useGsapScope } from './motion/useGsapScope';

/** Frame sizes for the hang, repeated: the rhythm of a salon wall rather than a grid of equals. */
const SILKS = ['/images/fashion/silk-rose.svg', '/images/fashion/silk-celadon.svg', '/images/fashion/silk-gold.svg', '/images/fashion/silk-night.svg'] as const;

const HANG = ['tall', 'small', 'small', 'wide', 'small', 'tall', 'small', 'small'] as const;

export default function LookbookPage() {
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  const looks = collections.flatMap((c) => c.looks.map((l) => ({ ...l, collection: c })));

  const wall = useGsapScope<HTMLDivElement>(({ gsap, reduced }) => {
    const root = wall.current;
    if (!root || reduced) return;
    for (const frame of Array.from(root.querySelectorAll<HTMLElement>('.hang-item'))) {
      gsap.from(frame, {
        rotate: gsap.utils.random(-7, 7),
        y: -40,
        opacity: 0,
        transformOrigin: '50% -24px',
        duration: 1.6,
        ease: 'elastic.out(1, 0.45)',
        scrollTrigger: { trigger: frame, start: 'top 92%', once: true },
      });
    }
  });

  return (
    <FashionPage>
      <PageHero
        kicker={t('nav.lookbook', { defaultValue: 'Lookbook' })}
        title={t('lookbook.title', { defaultValue: 'The salon wall' })}
        script={t('lookbook.script', { defaultValue: 'Accrochées du sol au plafond' })}
        lede={t('lookbook.lede', {
          defaultValue:
            'Sixteen looks from four collections, hung the way the Salon hung paintings: close, crowded, every frame a different size. Open any look in its collection, or put it on the figure in the studio.',
        })}
      />

      <section className="fsec" aria-labelledby="rmhf-silks">
        <div className="fwrap">
          <p className="f-kicker">{t('lookbook.silks-kicker', { defaultValue: 'Four silks' })}</p>
          <h2 id="rmhf-silks" className="f-title">
            {t('lookbook.silks-title', { defaultValue: 'Each collection begins as a bolt of cloth.' })}
          </h2>
        </div>
        <Disintegrate
          background="#f5dfdf"
          density={1.6}
          copyClassName="silk-copy"
          chapters={collections.map((c, i) => ({
            id: c.id,
            image: SILKS[i % SILKS.length]!,
            alt: t('lookbook.silk-alt', { defaultValue: 'The silk of {{name}}', name: c.copy.name }),
            content: (
              <div className="silk-card">
                <p className="f-kicker">{c.copy.season}</p>
                <h3 className="f-title">{c.copy.name}</h3>
                <p className="f-script-sm">{c.copy.motto}</p>
                <FLink to={`/rmh-fashion/collections/${c.id}`} className="flink">
                  {t('collections.open', { defaultValue: 'Open the collection' })}
                </FLink>
              </div>
            ),
          }))}
        />
      </section>

      <section className="fsec hang-sec" aria-label={t('lookbook.wall-label', { defaultValue: 'All sixteen looks' })}>
        <div className="fwrap">
          <div ref={wall} className="hang" data-own-motion>
            {looks.map((l, i) => (
              <article key={l.look.id} className={`hang-item hang-${HANG[i % HANG.length]}`}>
                <span className="hang-nail" aria-hidden="true" />
                <GiltFrame tone={(['silk', 'celadon', 'mirror', 'ivory'] as const)[i % 4]} className="hang-frame" as="figure">
                  <FashionPlate outfit={outfitForLook(l.look.id)} />
                </GiltFrame>
                <h2 className="f-heading hang-name">
                  <FLink to={`/rmh-fashion/collections/${l.collection.id}`} hash={l.look.id} className="flink">
                    {l.copy.name}
                  </FLink>
                </h2>
                <p className="f-caption">{l.collection.copy.name}</p>
                <FLink to="/rmh-fashion/studio" look={l.look.id} className="flink hang-try">
                  {t('lookbook.try', { defaultValue: 'Try it on' })}
                </FLink>
              </article>
            ))}
          </div>
        </div>
      </section>

      <Bow />

      <section className="fsec next-sec">
        <div className="fwrap next">
          <p className="f-script">{t('lookbook.close-script', { defaultValue: 'Seen one you like?' })}</p>
          <div className="curtain-ctas">
            <Cta to="/rmh-fashion/appointments">{t('book-fitting', { defaultValue: 'Book a fitting' })}</Cta>
            <Cta to="/rmh-fashion/studio" variant="line">
              {t('home.cta-studio', { defaultValue: 'Enter the studio' })}
            </Cta>
          </div>
        </div>
      </section>
    </FashionPage>
  );
}
