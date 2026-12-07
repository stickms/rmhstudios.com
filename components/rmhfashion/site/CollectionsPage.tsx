/**
 * /rmh-fashion/collections — the four collections, each in a gilt frame, then the runway: all sixteen looks
 * walking past while the section holds still.
 */
import { useTranslation } from 'react-i18next';
import { Flythrough, FlythroughSection } from '@/components/venture-fx';
import { outfitForLook } from '@/lib/fashion/collections';
import { useCollections } from './copy';
import { Cta, FLink, PageHero } from './shared';
import { Bow, Cartouche, GiltFrame } from './ornament';
import { FashionPlate } from './FashionPlate';
import { FashionPage } from './motion/FashionPage';
import { Runway } from './motion/Runway';

export default function CollectionsPage() {
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  return (
    <FashionPage>
      <PageHero
        kicker={t('nav.collections', { defaultValue: 'Collections' })}
        title={t('collections.title', { defaultValue: 'Four rooms of a palace' })}
        script={t('collections.script', { defaultValue: 'Quatre collections, seize silhouettes' })}
        lede={t('collections.lede', {
          defaultValue:
            'Each collection is named for a room or a garden at Versailles and dressed for what happened there: a mirrored gallery, a model farm, a night of fireworks, a glasshouse in winter. Four looks each, every one dressable on the 3D figure.',
        })}
      />

      <section className="fsec" aria-label={t('collections.list-label', { defaultValue: 'The collections' })}>
        <div className="fwrap cols">
          <Flythrough
            enterLabel={t('collections.fly-on', { defaultValue: 'Fly through the galleries' })}
            exitLabel={t('collections.fly-off', { defaultValue: 'Back to the page' })}
            navLabel={t('collections.fly-nav', { defaultValue: 'Collections' })}
            toggleClassName="fcta fcta-line"
          >
          {collections.map((c, i) => (
            <FlythroughSection key={c.id} label={c.copy.name} className={`col-row${i % 2 ? ' col-row-flip' : ''}`}>
              <GiltFrame tone={i % 2 ? 'celadon' : 'silk'} className="col-frame">
                <div className="col-plates">
                  {c.looks.slice(0, 3).map((l) => (
                    <FashionPlate key={l.look.id} outfit={outfitForLook(l.look.id)} />
                  ))}
                </div>
              </GiltFrame>
              <div className="col-copy" data-rise>
                <Cartouche className="col-n">{String(i + 1)}</Cartouche>
                <p className="f-kicker">{c.copy.season}</p>
                <h2 className="f-title">
                  <FLink to={`/rmh-fashion/collections/${c.id}`} className="flink">
                    {c.copy.name}
                  </FLink>
                </h2>
                <p className="f-script-sm">{c.copy.motto}</p>
                <p className="f-body">{c.copy.lede}</p>
                <Cta to={`/rmh-fashion/collections/${c.id}`} variant="line">
                  {t('collections.open', { defaultValue: 'Open the collection' })}
                </Cta>
              </div>
            </FlythroughSection>
          ))}
          </Flythrough>
        </div>
      </section>

      <Bow />

      <section className="fsec runway-sec" aria-labelledby="rmhf-runway">
        <div className="fwrap">
          <p className="f-kicker" data-rise>
            {t('collections.runway-kicker', { defaultValue: 'The défilé' })}
          </p>
          <h2 id="rmhf-runway" className="f-title" data-rise>
            {t('collections.runway-title', { defaultValue: 'Every look, walking past.' })}
          </h2>
        </div>
        <Runway label={t('collections.runway-label', { defaultValue: 'All sixteen looks' })}>
          {collections.flatMap((c) =>
            c.looks.map((l) => (
              <FLink key={l.look.id} to={`/rmh-fashion/collections/${c.id}`} className="runway-look" hash={l.look.id}>
                <span className="runway-frame">
                  <FashionPlate outfit={outfitForLook(l.look.id)} />
                </span>
                <span className="runway-name f-heading">{l.copy.name}</span>
                <span className="f-caption">{c.copy.name}</span>
              </FLink>
            )),
          )}
        </Runway>
      </section>
    </FashionPage>
  );
}
