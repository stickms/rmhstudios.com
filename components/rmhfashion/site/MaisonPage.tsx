/**
 * /rmh-fashion/maison — the house: its three rules, its numbers, its dye book and its rooms.
 */
import { useTranslation } from 'react-i18next';
import { Genie, LiquidReveal } from '@/components/venture-fx';
import { GARMENTS } from '@/lib/fashion/garments';
import { SWATCHES, swatchVar } from '@/lib/fashion/palette';
import { ALL_LOOKS, COLLECTION_IDS } from '@/lib/fashion/collections';
import { useFashionLabels } from '../labels';
import { Cta, FLink, PageHero } from './shared';
import { Bow, Cartouche, GiltFrame, Initial, Rosette } from './ornament';
import { FashionPage } from './motion/FashionPage';

/** Every place on the body that holds one thing (`Slot` in lib/fashion/garments.ts). */
const SLOT_COUNT = new Set(GARMENTS.flatMap((g) => g.slots)).size;

export default function MaisonPage() {
  const { t } = useTranslation('c-rmhfashion');
  const { swatches } = useFashionLabels();

  const rules = [
    {
      n: 'I',
      title: t('maison.rule-1.title', { defaultValue: 'The body comes first.' }),
      body: t('maison.rule-1.body', {
        defaultValue:
          'A garment here is a list of the body parts it covers and how far along each one: a short sleeve is the upper arm to 48 per cent of its length, a skirt is the top half of the thigh widened to one and a half times itself and flared 50 millimetres at the hem. The figure is drawn to classical seven-and-a-half-head proportions, and the clothes take their shape from it.',
      }),
    },
    {
      n: 'II',
      title: t('maison.rule-2.title', { defaultValue: 'Thickness is the order of dressing.' }),
      body: t('maison.rule-2.body', {
        defaultValue:
          'Every garment carries one number, its distance off the skin, from 4 millimetres for a ring to 60 for a backpack. The layers are sorted by it. Nobody keeps a list of what goes over what; the millimetres decide.',
      }),
    },
    {
      n: 'III',
      title: t('maison.rule-3.title', { defaultValue: 'One place holds one thing.' }),
      body: t('maison.rule-3.body', {
        defaultValue:
          'The body has {{slots}} places a garment can claim: the head, the neck, the base layer, the outer layer, the feet and the rest. Putting a coat on takes the jacket off, because both want the outer layer. A dress claims two places, the body and the legs, so it sends the skirt and the shirt back to the rail.',
        slots: SLOT_COUNT,
      }),
    },
  ];

  const numbers = [
    { value: GARMENTS.length, label: t('maison.num.garments', { defaultValue: 'garments and accessories on the rail' }) },
    { value: SWATCHES.length, label: t('maison.num.dyes', { defaultValue: 'dyes in the dye book' }) },
    { value: SLOT_COUNT, label: t('maison.num.slots', { defaultValue: 'places on the body that hold one thing' }) },
    { value: COLLECTION_IDS.length, label: t('maison.num.collections', { defaultValue: 'collections' }) },
    { value: ALL_LOOKS.length, label: t('maison.num.looks', { defaultValue: 'looks, each one dressable in 3D' }) },
    { value: 3, label: t('maison.num.controls', { defaultValue: 'controls: the figure, the wardrobe, the dye' }) },
  ];

  return (
    <FashionPage>
      <PageHero
        kicker={t('nav.maison', { defaultValue: 'The Maison' })}
        title={t('maison.title', { defaultValue: 'A house with three rules' })}
        script={t('maison.script', { defaultValue: 'Fondée sur le corps' })}
        lede={t('maison.lede', {
          defaultValue:
            'RMH Fashion is the couture house of RMH Studios. It makes clothes the way a tailor measures: the person first, then the cloth, then the thickness of the cloth. Everything else on this site follows from three rules.',
        })}
      />

      <section className="fsec" aria-labelledby="rmhf-rules">
        <div className="fwrap">
          <h2 id="rmhf-rules" className="f-title" data-rise>
            {t('maison.rules-title', { defaultValue: 'The rules of the house' })}
          </h2>
          <ol className="rules" data-rise="stagger">
            {rules.map((r) => (
              <li key={r.n} className="rules-row">
                <Cartouche className="rules-n">{r.n}</Cartouche>
                <div>
                  <h3 className="f-heading">{r.title}</h3>
                  <p className="f-body">{r.body}</p>
                </div>
              </li>
            ))}
          </ol>
        </div>
      </section>

      <Bow />

      <section className="fsec mirror-sec" aria-labelledby="rmhf-numbers">
        <div className="fwrap">
          <p className="f-kicker" data-rise>
            {t('maison.numbers-kicker', { defaultValue: 'The house in numbers' })}
          </p>
          <h2 id="rmhf-numbers" className="f-title" data-rise>
            {t('maison.numbers-title', { defaultValue: 'Counted from the wardrobe itself.' })}
          </h2>
          <Genie className="numbers-genie">
          <ul className="numbers">
            {numbers.map((n) => (
              <li key={n.label} className="numbers-item">
                <span className="numbers-value">{n.value}</span>
                <span className="numbers-label">{n.label}</span>
              </li>
            ))}
          </ul>
          </Genie>
        </div>
      </section>

      <section className="fsec" aria-labelledby="rmhf-lining">
        <div className="fwrap">
          <LiquidReveal
            base="/images/fashion/silk-rose.svg"
            reveal="/images/fashion/silk-celadon.svg"
            alt={t('maison.lining-alt', { defaultValue: 'Rose silk with a gold damask, and beneath it a celadon silk lining' })}
            tint="#ecd391"
            className="lining-reveal"
          >
            <div className="lining-copy">
              <p className="f-kicker">{t('maison.lining-kicker', { defaultValue: 'The Hall of Mirrors' })}</p>
              <h2 id="rmhf-lining" className="f-title">
                {t('maison.lining-title', { defaultValue: 'Every outer layer has a second colour underneath.' })}
              </h2>
              <p className="f-body">
                {t('maison.lining-body', {
                  defaultValue:
                    'Draw a hand across the silk to see the lining. In the studio each layer is dyed on its own, so a rose coat can be lined in celadon and the lining shows wherever the coat opens.',
                })}
              </p>
            </div>
          </LiquidReveal>
        </div>
      </section>

      <section className="fsec" aria-labelledby="rmhf-dyes">
        <div className="fwrap dye-grid">
          <GiltFrame tone="celadon" className="dye-frame">
            <h2 id="rmhf-dyes" className="f-title">
              {t('maison.dyes-title', { defaultValue: 'The dye book' })}
            </h2>
            <p className="f-body f-dropcap">
              <Initial letter="U" />
              {t('maison.dyes-body', {
                defaultValue:
                  'Un rouge reste rouge: a red coat is red in every light. The house dyes are fixed colours, not a theme, so the swatch you choose in the studio and the cloth on the figure are the same value, and turning the lights down never re-dyes anybody’s clothes. The one exception is gilt, which follows the house gold.',
              })}
            </p>
          </GiltFrame>
          <ul className="dyes" data-rise="stagger" aria-label={t('maison.dyes-list', { defaultValue: 'The twelve house dyes' })}>
            {SWATCHES.map((s) => (
              <li key={s} className="dye">
                <span className="dye-chip" style={{ background: `var(${swatchVar(s)})` }} aria-hidden="true" />
                <span>{swatches[s] ?? s}</span>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <section className="fsec rooms-sec" aria-labelledby="rmhf-rooms">
        <div className="fwrap">
          <Rosette className="rooms-rosette" />
          <h2 id="rmhf-rooms" className="f-title" data-rise>
            {t('maison.rooms-title', { defaultValue: 'The rooms of the house' })}
          </h2>
          <ul className="rooms" data-rise="stagger">
            <li>
              <FLink to="/rmh-fashion/atelier" className="room">
                <span className="f-heading">{t('nav.atelier', { defaultValue: 'Atelier' })}</span>
                <span className="f-body">{t('maison.room-atelier', { defaultValue: 'How a garment is made from a body, in six steps.' })}</span>
              </FLink>
            </li>
            <li>
              <FLink to="/rmh-fashion/studio" className="room">
                <span className="f-heading">{t('nav.studio', { defaultValue: 'Studio' })}</span>
                <span className="f-body">{t('maison.room-studio', { defaultValue: 'The fitting room: a figure you design and the whole wardrobe, in 3D.' })}</span>
              </FLink>
            </li>
            <li>
              <FLink to="/rmh-fashion/lookbook" className="room">
                <span className="f-heading">{t('nav.lookbook', { defaultValue: 'Lookbook' })}</span>
                <span className="f-body">{t('maison.room-lookbook', { defaultValue: 'All sixteen looks hung salon-style, floor to ceiling.' })}</span>
              </FLink>
            </li>
            <li>
              <FLink to="/rmh-fashion/appointments" className="room">
                <span className="f-heading">{t('footer.appointments', { defaultValue: 'Salons and appointments' })}</span>
                <span className="f-body">{t('maison.room-salons', { defaultValue: 'Three salons and a fitting book.' })}</span>
              </FLink>
            </li>
          </ul>
          <div className="center-cta">
            <Cta to="/rmh-fashion/collections">{t('home.cta-collections', { defaultValue: 'See the collections' })}</Cta>
          </div>
        </div>
      </section>
    </FashionPage>
  );
}
