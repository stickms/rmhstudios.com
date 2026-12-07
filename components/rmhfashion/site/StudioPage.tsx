/**
 * /rmh-fashion/studio — the fitting room: the 3D studio (`components/rmhfashion/FashionStudio`, unchanged in
 * behaviour) inside a mirrored gilt frame, with every collection look one click away.
 *
 * The studio is drawn with the site's `--site-*` tokens and the shared `Button`/`Slider` primitives; inside
 * `.rmhf-studio` those tokens are re-pointed at the maison's palette (rmh-fashion.css), so it wears the house
 * colours without a second copy of its controls. Its three.js stage stays a lazy chunk behind the studio's own
 * height-holding fallback.
 *
 * `?look=<id>` opens the studio dressed in that look; the studio is keyed by it, so picking another look starts
 * a fresh fitting rather than merging into the current one.
 */
import { useTranslation } from 'react-i18next';
import { FashionStudio } from '../FashionStudio';
import { findLook, outfitForLook } from '@/lib/fashion/collections';
import { useCollections } from './copy';
import { FLink, PageHero } from './shared';
import { GiltFrame } from './ornament';
import { FashionPage } from './motion/FashionPage';

export default function StudioPage({ look }: { look?: string }) {
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  const found = look ? findLook(look) : null;
  const current = found ? collections.find((c) => c.id === found.collection)?.looks.find((l) => l.look.id === look) : undefined;

  return (
    <FashionPage>
      <PageHero
        kicker={t('nav.studio', { defaultValue: 'Studio' })}
        title={t('studio.title', { defaultValue: 'The fitting room' })}
        script={
          current
            ? t('studio.script-look', { defaultValue: 'Dressed in {{name}}', name: current.copy.name })
            : t('studio.script', { defaultValue: 'Habillez la figure' })
        }
      />

      <section className="fsec studio-sec" aria-label={t('studio.label', { defaultValue: 'The 3D studio' })}>
        <div className="fwrap">
          <GiltFrame tone="ivory" className="studio-frame">
            <div className="rmhf-studio">
              <FashionStudio key={found ? look : 'default'} initial={found ? outfitForLook(look) : undefined} />
            </div>
          </GiltFrame>
        </div>
      </section>

      <section className="fsec looks-picker" aria-labelledby="rmhf-picker">
        <div className="fwrap">
          <h2 id="rmhf-picker" className="f-title" data-rise>
            {t('studio.picker-title', { defaultValue: 'Start from a look' })}
          </h2>
          <p className="f-body" data-rise>
            {t('studio.picker-body', {
              defaultValue: 'Each opens the studio dressed in that look, on that look’s figure. Everything stays yours to change.',
            })}
          </p>
          <div className="picker" data-rise="stagger">
            {collections.map((c) => (
              <div key={c.id} className="picker-col">
                <h3 className="f-kicker">{c.copy.name}</h3>
                <ul>
                  {c.looks.map((l) => (
                    <li key={l.look.id}>
                      <FLink
                        to="/rmh-fashion/studio"
                        look={l.look.id}
                        className="flink"
                        aria-current={l.look.id === look ? 'true' : undefined}
                      >
                        {l.copy.name}
                      </FLink>
                    </li>
                  ))}
                </ul>
              </div>
            ))}
          </div>
        </div>
      </section>
    </FashionPage>
  );
}
