/**
 * /rmh-fashion — the front of the house.
 *
 * 1. The curtain: a pinned scene in the Hall of Mirrors. Two silk drapes gather back to the walls, the arcade's
 *    mirrors catch a travelling sheen and the name settles, all scrubbed by the scroll. Server HTML, reduced
 *    motion and phones get the open stage: drapes tied back, everything readable.
 * 2. The house rule, under an illuminated initial.
 * 3. Layering is a distance: the gilt thickness rule, every garment at its real millimetres.
 * 4. The four collections as an arcade of mirrored arches.
 * 5. The studio teaser with the wardrobe's real numbers, and the close.
 */
import { ClipReveal, Cylinder, Tunnel } from '@/components/venture-fx';
import { useTranslation } from 'react-i18next';
import { GARMENTS, getGarment } from '@/lib/fashion/garments';
import { SWATCHES } from '@/lib/fashion/palette';
import { FIGURE_LIMITS } from '@/lib/fashion/figure';
import { outfitForLook } from '@/lib/fashion/collections';
import { useFashionLabels } from '../labels';
import { useCollections } from './copy';
import { Cta, FLink } from './shared';
import { Bow, Cartouche, GiltFrame, Initial, Rocaille, Rosette, Shears } from './ornament';
import { FashionPlate } from './FashionPlate';
import { FashionPage } from './motion/FashionPage';
import { useGsapScope } from './motion/useGsapScope';
import { PIN_QUERY } from './motion/prefers';

/** The garments on the thickness rule: one per layer, thinnest to thickest. */
const RULE_GARMENTS = ['leggings', 'tank-top', 'shirt', 'jumper', 'blazer', 'coat', 'raincoat', 'parka'] as const;

function Curtain() {
  const { t } = useTranslation('c-rmhfashion');
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      root.classList.add('is-pinned');
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: { trigger: root, start: 'top top', end: '+=110%', scrub: 0.7, pin: true, anticipatePin: 1 },
      });
      tl.fromTo('.curtain-drape-start', { scaleX: 1.9 }, { scaleX: 0.55 }, 0)
        .fromTo('.curtain-drape-end', { scaleX: 1.9 }, { scaleX: 0.55 }, 0)
        .fromTo('.curtain-pelmet', { yPercent: 0 }, { yPercent: -55 }, 0)
        .fromTo('.curtain-arcade', { scale: 1.12 }, { scale: 1 }, 0)
        .fromTo('.curtain-sheen', { xPercent: -120 }, { xPercent: 120 }, 0)
        .fromTo('.curtain-title', { letterSpacing: '0.06em', scale: 0.92 }, { letterSpacing: '0.02em', scale: 1 }, 0)
        .fromTo('.curtain-script', { autoAlpha: 0, y: 30 }, { autoAlpha: 1, y: 0 }, 0.45)
        .fromTo('.curtain-lede', { autoAlpha: 0, y: 30 }, { autoAlpha: 1, y: 0 }, 0.6)
        .fromTo('.curtain-cue', { autoAlpha: 1 }, { autoAlpha: 0, duration: 0.2 }, 0);
      return () => root.classList.remove('is-pinned');
    });
    return () => mm.revert();
  });

  return (
    <section ref={ref} className="curtain" data-own-motion aria-labelledby="rmhf-home-title">
      <div className="curtain-arcade" aria-hidden="true">
        {Array.from({ length: 7 }, (_, i) => (
          <span key={i} className="curtain-arch">
            <span className="curtain-glass" />
          </span>
        ))}
        <span className="curtain-sheen" />
      </div>
      <div className="curtain-chandelier" aria-hidden="true">
        <Rosette />
      </div>
      <div className="curtain-stage">
        <p className="f-kicker">{t('home.kicker', { defaultValue: 'Maison de couture · Versailles atelier' })}</p>
        <h1 id="rmhf-home-title" className="curtain-title f-display">
          {t('brand', { defaultValue: 'RMH Fashion' })}
        </h1>
        <p className="curtain-script f-script">{t('home.script', { defaultValue: 'A wardrobe cut to the one who wears it' })}</p>
        <p className="curtain-lede f-lede">
          {t('home.lede', {
            defaultValue:
              'Nothing in this house has a shape of its own. Every garment is the part of the body it covers, plus its own thickness, so change the figure and the clothes change with it.',
          })}
        </p>
        <div className="curtain-ctas">
          <Cta to="/rmh-fashion/collections">{t('home.cta-collections', { defaultValue: 'See the collections' })}</Cta>
          <Cta to="/rmh-fashion/studio" variant="line">
            {t('home.cta-studio', { defaultValue: 'Enter the studio' })}
          </Cta>
        </div>
      </div>
      <div className="curtain-pelmet" aria-hidden="true">
        <span className="curtain-fringe" />
      </div>
      <span className="curtain-drape curtain-drape-start" aria-hidden="true">
        <span className="curtain-tieback" />
      </span>
      <span className="curtain-drape curtain-drape-end" aria-hidden="true">
        <span className="curtain-tieback" />
      </span>
      <p className="curtain-cue" aria-hidden="true">
        {t('home.scroll-cue', { defaultValue: 'Scroll to draw the curtains' })}
      </p>
    </section>
  );
}

function ThicknessRule() {
  const { t } = useTranslation('c-rmhfashion');
  const { garments } = useFashionLabels();
  const max = Math.max(...RULE_GARMENTS.map((id) => getGarment(id)!.offset));
  return (
    <section className="fsec thick" aria-labelledby="rmhf-thick">
      <div className="fwrap">
        <p className="f-kicker" data-rise>
          {t('home.thick.kicker', { defaultValue: 'The second rule' })}
        </p>
        <h2 id="rmhf-thick" className="f-title" data-rise>
          {t('home.thick.title', { defaultValue: 'Layering is a distance, not a stacking order.' })}
        </h2>
        <p className="f-body" data-rise>
          {t('home.thick.body', {
            defaultValue:
              'Each garment knows how far it sits off the skin. That one number is its thickness and its place in the layers at once: a shirt at 15 millimetres is inside a jumper at 26, which is inside a coat at 46, so nothing can ever be drawn over a layer it is really underneath.',
          })}
        </p>
        <ol className="thick-rule" data-rise="stagger">
          {RULE_GARMENTS.map((id) => {
            const mm = Math.round(getGarment(id)!.offset * 1000);
            return (
              <li key={id} className="thick-row" style={{ ['--w' as string]: `${(mm / (max * 1000)) * 100}%` }}>
                <span className="thick-name">{garments[id] ?? id}</span>
                <span className="thick-bar" aria-hidden="true" />
                <span className="thick-mm">{t('home.thick.mm', { defaultValue: '{{mm}} mm', mm })}</span>
              </li>
            );
          })}
        </ol>
      </div>
    </section>
  );
}

export default function HomePage() {
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  const heightMin = Math.round(FIGURE_LIMITS.height.min * 100);
  const heightMax = Math.round(FIGURE_LIMITS.height.max * 100);
  return (
    <FashionPage>
      <Curtain />

      <section className="fsec rule-sec" aria-labelledby="rmhf-rule">
        <div className="fwrap rule-grid">
          <GiltFrame tone="ivory" className="rule-frame">
            <p className="f-kicker">{t('home.rule.kicker', { defaultValue: 'The house rule' })}</p>
            <h2 id="rmhf-rule" className="f-title">
              {t('home.rule.title', { defaultValue: 'Cut from the body outward.' })}
            </h2>
            <p className="f-body f-dropcap">
              <Initial letter="A" />
              {t('home.rule.body', {
                defaultValue:
                  'A coat in this house is never a coat-shaped object. It is a note that says: the torso, the top of the thighs and both arms, 46 millimetres off the skin. The figure wearing it supplies the shape. That is why the same coat fits a frame of 1.45 metres and one of 2.05 without a second pattern, and why a taller figure gets a longer coat by itself.',
              })}
            </p>
          </GiltFrame>
          <figure className="rule-plate" data-rise>
            <ClipReveal shape="circle" className="rule-clip">
              <FashionPlate outfit={outfitForLook('glaces-04')} title={t('home.rule.plate', { defaultValue: 'Fashion plate: a bone coat to the knee over a sky blouse' })} />
            </ClipReveal>
            <figcaption className="f-caption">{t('home.rule.caption', { defaultValue: 'Dix-sept arcades, Galerie des Glaces' })}</figcaption>
          </figure>
        </div>
      </section>

      <Bow />
      <ThicknessRule />

      <section className="fsec arcade-sec" aria-labelledby="rmhf-cols">
        <div className="fwrap">
          <p className="f-kicker" data-rise>
            {t('home.cols.kicker', { defaultValue: 'Four collections, sixteen looks' })}
          </p>
          <h2 id="rmhf-cols" className="f-title" data-rise>
            {t('home.cols.title', { defaultValue: 'An arcade of mirrors, one collection in each.' })}
          </h2>
          <Cylinder
            items={collections}
            label={t('home.cols.cylinder', { defaultValue: 'The four collections, on a turning drum. Drag or use the arrow keys.' })}
            getKey={(c) => c.id}
            className="arcade-cyl"
            radius={520}
            listClassName="arcade"
            faceClassName="arcade-item"
            renderItem={(c) => (
              <FLink to={`/rmh-fashion/collections/${c.id}`} className="arcade-link">
                <span className="arcade-arch">
                  <span className="arcade-glass" aria-hidden="true" />
                  <FashionPlate outfit={outfitForLook(c.looks[0]!.look.id)} />
                </span>
                <span className="arcade-season f-kicker">{c.copy.season}</span>
                <span className="arcade-name f-heading">{c.copy.name}</span>
                <span className="arcade-motto f-script-sm">{c.copy.motto}</span>
              </FLink>
            )}
          />
        </div>
      </section>

      <section className="fsec studio-teaser" aria-labelledby="rmhf-studio">
        <div className="fwrap teaser-grid">
          <div>
            <Shears className="teaser-shears" />
            <h2 id="rmhf-studio" className="f-title" data-rise>
              {t('home.studio.title', { defaultValue: 'Dress a figure of your own.' })}
            </h2>
            <p className="f-body" data-rise>
              {t('home.studio.body', {
                defaultValue:
                  'The studio is the fitting room: a figure on a turntable you can make taller, broader or more tapered, the whole wardrobe on a rail beside it, and every dye. Turn it, drag it, and poke it to send a ripple across the outfit.',
              })}
            </p>
            <Cta to="/rmh-fashion/studio">{t('home.cta-studio', { defaultValue: 'Enter the studio' })}</Cta>
          </div>
          <dl className="facts" data-rise="stagger">
            <div className="fact">
              <dt>{t('home.facts.garments-label', { defaultValue: 'Garments and accessories' })}</dt>
              <dd>
                <Cartouche>{GARMENTS.length}</Cartouche>
              </dd>
            </div>
            <div className="fact">
              <dt>{t('home.facts.dyes-label', { defaultValue: 'Dyes' })}</dt>
              <dd>
                <Cartouche>{SWATCHES.length}</Cartouche>
              </dd>
            </div>
            <div className="fact">
              <dt>{t('home.facts.height-label', { defaultValue: 'Figure height, in centimetres' })}</dt>
              <dd>
                <Cartouche>{t('home.facts.height', { defaultValue: '{{min}}–{{max}}', min: heightMin, max: heightMax })}</Cartouche>
              </dd>
            </div>
          </dl>
        </div>
      </section>

      <Tunnel
        className="fsec fclose fclose-tunnel"
        background="#2b1c25"
        colors={['#d98c98', '#ecd391', '#fffaf3']}
      >
        <div className="fclose-mirror" aria-hidden="true">
          <Rocaille corner="tl" />
          <Rocaille corner="tr" />
          <Rocaille corner="bl" />
          <Rocaille corner="br" />
        </div>
        <div className="fwrap fclose-inner">
          <p className="f-script">{t('home.close.script', { defaultValue: 'Your fitting awaits' })}</p>
          <h2 id="rmhf-close" className="f-title">
            {t('home.close.title', { defaultValue: 'Come to the salon, or bring the salon to you.' })}
          </h2>
          <div className="curtain-ctas">
            <Cta to="/rmh-fashion/appointments">{t('book-fitting', { defaultValue: 'Book a fitting' })}</Cta>
            <Cta to="/rmh-fashion/maison" variant="line">
              {t('home.close.maison', { defaultValue: 'Meet the maison' })}
            </Cta>
          </div>
        </div>
      </Tunnel>
    </FashionPage>
  );
}
