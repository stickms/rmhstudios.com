/**
 * /rmh-fashion — "Lights down". A runway show in which only what the spot touches exists: the house's idea, shown
 * as three looks in the dark.
 *
 * 1. The poster: the house rule at 21vw, one look in the beam.
 * 2. The two rules: cut from the body outward; layering is a distance (every garment at its real millimetres).
 * 3. The four collections, as a plain index with the real Heideloff plates and one look in the beam.
 * 4. The studio's real numbers, and the fitting.
 *
 * The beam (useBeam) is two CSS variables; the server HTML parks it on each figure, so the first screen is lit with
 * no pointer, no script and under reduced motion. No WebGL, no GSAP, no loop.
 */
import { useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { GARMENTS, getGarment } from '@/lib/fashion/garments';
import { SWATCHES } from '@/lib/fashion/palette';
import { FIGURE_LIMITS } from '@/lib/fashion/figure';
import { outfitForLook, type CollectionId } from '@/lib/fashion/collections';
import { layered } from '@/lib/fashion/wardrobe';
import { useFashionLabels } from '../labels';
import { useCollections } from './copy';
import { FLink } from './shared';
import { FashionPlate } from './FashionPlate';
import { PLATES } from './plates';
import { useBeam } from './useBeam';

/** The garments on the thickness rule: one per layer, thinnest to thickest. */
const RULE_GARMENTS = ['leggings', 'tank-top', 'shirt', 'jumper', 'blazer', 'coat', 'raincoat', 'parka'] as const;

const outerMm = (lookId: string) =>
  Math.round(Math.max(...layered(outfitForLook(lookId)).map((w) => w.garment.offset)) * 1000);

/** One look standing in the beam. The plate is a link to its look on the collection's page. */
function Spot({ collection, lookId, className = '' }: { collection: CollectionId; lookId: string; className?: string }) {
  const { t } = useTranslation('c-rmhfashion');
  const all = useCollections();
  const c = all.find((x) => x.id === collection)!;
  const look = c.looks.find((l) => l.look.id === lookId)!;
  return (
    <figure className={`ix-fig ${className}`.trim()}>
      <FLink
        to={`/rmh-fashion/collections/${collection}`}
        hash={lookId}
        className="ix-spot"
        data-spot
        aria-label={t('home.spot.open', { defaultValue: '{{name}}, {{collection}}: open the look', name: look.copy.name, collection: c.copy.name })}
      >
        <span className="ix-pool" aria-hidden="true" />
        <FashionPlate outfit={outfitForLook(lookId)} />
        <span className="ix-dark" aria-hidden="true" />
        <span className="ix-beam" aria-hidden="true" />
      </FLink>
      <figcaption className="ix-cap">
        <span className="fx-caps">{look.copy.name}</span>
        <span className="ix-cap-mm">{t('home.spot.mm', { defaultValue: '{{mm}} mm off the skin', mm: outerMm(lookId) })}</span>
      </figcaption>
    </figure>
  );
}

function ThicknessRule() {
  const { t } = useTranslation('c-rmhfashion');
  const { garments } = useFashionLabels();
  const max = Math.max(...RULE_GARMENTS.map((id) => getGarment(id)!.offset));
  return (
    <ol className="ix-rule">
      {RULE_GARMENTS.map((id) => {
        const mm = Math.round(getGarment(id)!.offset * 1000);
        return (
          <li key={id} className="ix-rule-row" style={{ ['--w' as string]: `${(mm / (max * 1000)) * 100}%` }}>
            <span className="ix-rule-name">{garments[id] ?? id}</span>
            <span className="ix-rule-bar" aria-hidden="true" />
            <span className="ix-rule-mm">{t('home.thick.mm', { defaultValue: '{{mm}} mm', mm })}</span>
          </li>
        );
      })}
    </ol>
  );
}

export default function HomePage() {
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  const root = useRef<HTMLDivElement>(null);
  useBeam(root);
  const heightMin = Math.round(FIGURE_LIMITS.height.min * 100);
  const heightMax = Math.round(FIGURE_LIMITS.height.max * 100);

  return (
    <div ref={root} className="ix">
      {/* 1. the poster */}
      <section className="ix-scene ix-hero fx-night" aria-labelledby="rmhf-home-title">
        <div className="fx-wrap ix-hero-grid">
          <div className="ix-hero-copy">
            <p className="fx-caps ix-kicker">{t('home.kicker', { defaultValue: 'Maison de couture · Versailles atelier' })}</p>
            <h1 id="rmhf-home-title" className="ix-poster">
              <span>{t('home.poster-1', { defaultValue: 'Cut from' })}</span>
              <span>{t('home.poster-2', { defaultValue: 'the body' })}</span>
              <span>
                <em>{t('home.poster-3', { defaultValue: 'outward.' })}</em>
              </span>
            </h1>
          </div>
          <Spot collection="galerie-des-glaces" lookId="glaces-04" className="ix-fig-hero" />
          <div className="ix-hero-text">
            <p className="ix-statement">{t('home.script', { defaultValue: 'A wardrobe cut to the one who wears it' })}</p>
            <p className="ix-lede">
              {t('home.lede', {
                defaultValue:
                  'Nothing in this house has a shape of its own. Every garment is the part of the body it covers, plus its own thickness, so change the figure and the clothes change with it.',
              })}
            </p>
            <div className="ix-acts">
              <FLink to="/rmh-fashion/collections" className="fx-btn fx-btn-solid">
                {t('home.cta-collections', { defaultValue: 'See the collections' })}
              </FLink>
              <FLink to="/rmh-fashion/studio" className="fx-btn">
                {t('home.cta-studio', { defaultValue: 'Enter the studio' })}
              </FLink>
            </div>
          </div>
        </div>
      </section>

      {/* 2. the two rules */}
      <section className="ix-scene ix-rules" aria-labelledby="rmhf-thick">
        <div className="fx-stitch" aria-hidden="true" />
        <div className="fx-wrap ix-rules-grid">
          <div className="ix-rules-copy">
            <p className="fx-caps ix-kicker">{t('home.rule.kicker', { defaultValue: 'The house rule' })}</p>
            <p className="ix-big">
              {t('home.rule.body', {
                defaultValue:
                  'A coat in this house is never a coat-shaped object. It is a note that says: the torso, the top of the thighs and both arms, 46 millimetres off the skin. The figure wearing it supplies the shape. That is why the same coat fits a frame of 1.45 metres and one of 2.05 without a second pattern, and why a taller figure gets a longer coat by itself.',
              })}
            </p>
            <p className="fx-caps ix-kicker ix-second">{t('home.thick.kicker', { defaultValue: 'The second rule' })}</p>
            <h2 id="rmhf-thick" className="ix-h2">
              {t('home.thick.title', { defaultValue: 'Layering is a distance, not a stacking order.' })}
            </h2>
            <p className="ix-body">
              {t('home.thick.body', {
                defaultValue:
                  'Each garment knows how far it sits off the skin. That one number is its thickness and its place in the layers at once: a shirt at 15 millimetres is inside a jumper at 26, which is inside a coat at 46, so nothing can ever be drawn over a layer it is really underneath.',
              })}
            </p>
            <ThicknessRule />
          </div>
          <Spot collection="fetes-de-nuit" lookId="nuit-01" className="ix-fig-rules" />
        </div>
      </section>

      {/* 3. the four collections */}
      <section className="ix-scene ix-cols" aria-labelledby="rmhf-cols">
        <div className="fx-stitch" aria-hidden="true" />
        <div className="fx-wrap ix-cols-grid">
          <div className="ix-cols-copy">
            <p className="fx-caps ix-kicker">{t('home.cols.kicker', { defaultValue: 'Four collections, sixteen looks' })}</p>
            <h2 id="rmhf-cols" className="ix-h2">
              {t('home.cols.heading', { defaultValue: 'One room of the palace each.' })}
            </h2>
            <ol className="ix-index">
              {collections.map((c, i) => (
                <li key={c.id}>
                  <FLink to={`/rmh-fashion/collections/${c.id}`} className="ix-index-link">
                    <span className="ix-index-n fx-caps">{String(i + 1).padStart(2, '0')}</span>
                    <span className="ix-index-name">{c.copy.name}</span>
                    <span className="ix-index-motto">
                      {c.copy.season} · {c.copy.motto}
                    </span>
                    <img
                      suppressHydrationWarning
                      className="ix-index-plate"
                      src={PLATES[c.id].src}
                      width={PLATES[c.id].width}
                      height={PLATES[c.id].height}
                      alt=""
                      loading="lazy"
                      decoding="async"
                    />
                  </FLink>
                </li>
              ))}
            </ol>
          </div>
          <Spot collection="orangerie" lookId="orangerie-01" className="ix-fig-cols" />
        </div>
      </section>

      {/* 4. the studio, and the fitting */}
      <section className="ix-scene ix-studio" aria-labelledby="rmhf-studio">
        <div className="fx-stitch" aria-hidden="true" />
        <div className="fx-wrap ix-studio-grid">
          <div>
            <h2 id="rmhf-studio" className="ix-h2">
              {t('home.studio.title', { defaultValue: 'Dress a figure of your own.' })}
            </h2>
            <p className="ix-body">
              {t('home.studio.body', {
                defaultValue:
                  'The studio is the fitting room: a figure on a turntable you can make taller, broader or more tapered, the whole wardrobe on a rail beside it, and every dye. Turn it, drag it, and poke it to send a ripple across the outfit.',
              })}
            </p>
            <FLink to="/rmh-fashion/studio" className="fx-btn fx-btn-solid">
              {t('home.cta-studio', { defaultValue: 'Enter the studio' })}
            </FLink>
          </div>
          <dl className="ix-facts">
            <div>
              <dt className="fx-caps">{t('home.facts.garments-label', { defaultValue: 'Garments and accessories' })}</dt>
              <dd>{GARMENTS.length}</dd>
            </div>
            <div>
              <dt className="fx-caps">{t('home.facts.dyes-label', { defaultValue: 'Dyes' })}</dt>
              <dd>{SWATCHES.length}</dd>
            </div>
            <div>
              <dt className="fx-caps">{t('home.facts.height-label', { defaultValue: 'Figure height, in centimetres' })}</dt>
              <dd>{t('home.facts.height', { defaultValue: '{{min}}–{{max}}', min: heightMin, max: heightMax })}</dd>
            </div>
          </dl>
        </div>
        <div className="fx-wrap ix-close">
          <p className="fx-caps ix-kicker">{t('home.close.kicker', { defaultValue: 'Your fitting awaits' })}</p>
          <h2 id="rmhf-close" className="ix-close-title">
            {t('home.close.title', { defaultValue: 'Come to the salon, or bring the salon to you.' })}
          </h2>
          <div className="ix-acts">
            <FLink to="/rmh-fashion/appointments" className="fx-btn fx-btn-solid">
              {t('book-fitting', { defaultValue: 'Book a fitting' })}
            </FLink>
            <FLink to="/rmh-fashion/maison" className="fx-btn">
              {t('home.close.maison', { defaultValue: 'Meet the maison' })}
            </FLink>
          </div>
        </div>
      </section>
    </div>
  );
}
