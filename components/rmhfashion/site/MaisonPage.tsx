/**
 * /rmh-fashion/maison — "The house paper". The house's charter and ledger, set as a broadsheet on rose paper: a
 * masthead, a display headline, three numbered rules in justified columns, a ledger of figures counted from the
 * wardrobe, the ancestor robe, and the dye book as a fan deck of the twelve house dyes (the second colour of each is
 * its lining).
 *
 * Server HTML is the finished page: the deck is open, every dye named in the ledger below it. The fan closes and
 * opens once, as it first enters the viewport, only where motion is allowed.
 */
import { useEffect, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { GARMENTS } from '@/lib/fashion/garments';
import { SWATCHES, swatchVar, type SwatchId } from '@/lib/fashion/palette';
import { ALL_LOOKS, COLLECTION_IDS } from '@/lib/fashion/collections';
import { useFashionLabels } from '../labels';
import { FLink } from './shared';
import { ROBE } from './plates';

/** Every place on the body that holds one thing (`Slot` in lib/fashion/garments.ts). */
const SLOT_COUNT = new Set(GARMENTS.flatMap((g) => g.slots)).size;

/** The house's lining for each dye: what shows beneath where the outer layer opens. */
const LINING: Record<SwatchId, SwatchId> = {
  ink: 'sand',
  bone: 'indigo',
  slate: 'rose',
  sand: 'ink',
  clay: 'sky',
  moss: 'bone',
  sky: 'clay',
  indigo: 'ochre',
  plum: 'sand',
  rose: 'moss',
  ochre: 'plum',
  accent: 'bone',
};

const hex = (rgb: string) => {
  const m = /(\d+)[ ,]+(\d+)[ ,]+(\d+)/.exec(rgb);
  return m
    ? `#${[m[1], m[2], m[3]]
        .map((n) => Number(n).toString(16).padStart(2, '0'))
        .join('')
        .toUpperCase()}`
    : '';
};

function DyeBook() {
  const { t } = useTranslation('c-rmhfashion');
  const { swatches } = useFashionLabels();
  const root = useRef<HTMLDivElement>(null);
  const buttons = useRef<(HTMLButtonElement | null)[]>([]);
  const [focus, setFocus] = useState(SWATCHES.indexOf('rose'));
  const [pressed, setPressed] = useState<SwatchId | null>('rose');
  const [peek, setPeek] = useState<SwatchId | null>(null);
  const [printed, setPrinted] = useState('');
  const shown: SwatchId = peek ?? pressed ?? SWATCHES[focus]!;

  // The deck closes and opens once, as it first enters the viewport.
  useEffect(() => {
    const el = root.current;
    if (
      !el ||
      window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ||
      typeof IntersectionObserver === 'undefined'
    )
      return;
    if (el.getBoundingClientRect().top < window.innerHeight * 0.85) return;
    el.setAttribute('data-pending', 'true');
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          el.removeAttribute('data-pending');
          io.disconnect();
        }
      },
      { rootMargin: '0px 0px -20% 0px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);

  // The printed hex is read from the dye's own value, so the page never keeps a second copy of the palette.
  useEffect(() => {
    const idx = SWATCHES.indexOf(shown);
    const chip = root.current?.querySelectorAll('.mf-chip')[idx];
    if (chip) setPrinted(hex(getComputedStyle(chip).backgroundColor));
  }, [shown]);

  const onKey = (e: KeyboardEvent<HTMLUListElement>) => {
    const rtl = getComputedStyle(e.currentTarget).direction === 'rtl';
    let next: number;
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') next = focus + (rtl && e.key === 'ArrowRight' ? -1 : 1);
    else if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') next = focus + (rtl && e.key === 'ArrowLeft' ? 1 : -1);
    else if (e.key === 'Home') next = 0;
    else if (e.key === 'End') next = SWATCHES.length - 1;
    else return;
    e.preventDefault();
    next = (next + SWATCHES.length) % SWATCHES.length;
    setFocus(next);
    buttons.current[next]?.focus();
  };

  return (
    <div ref={root} className="mf-book">
      <ul
        className="mf-fan"
        onKeyDown={onKey}
        aria-label={t('maison.dyes-list', { defaultValue: 'The twelve house dyes' })}
      >
        {SWATCHES.map((s, i) => (
          <li key={s} style={{ ['--i' as string]: i }}>
            <button
              ref={(el) => {
                buttons.current[i] = el;
              }}
              type="button"
              className="mf-sw"
              style={{
                ['--dye' as string]: `var(${swatchVar(s)})`,
                ['--lining' as string]: `var(${swatchVar(LINING[s])})`,
              }}
              aria-pressed={pressed === s}
              aria-label={swatches[s] ?? s}
              tabIndex={focus === i ? 0 : -1}
              onClick={() => {
                setFocus(i);
                setPressed((p) => (p === s ? null : s));
              }}
              onMouseEnter={() => setPeek(s)}
              onMouseLeave={() => setPeek(null)}
              onFocus={() => setPeek(s)}
              onBlur={() => setPeek(null)}
            />
          </li>
        ))}
      </ul>
      <p className="mf-caption" aria-live="polite">
        <span className="mf-cap-name">{swatches[shown] ?? shown}</span>
        <span className="mf-cap-hex fx-caps">{printed}</span>
        <span className="mf-cap-lining">
          {t('maison.fan-lining', {
            defaultValue: 'Lined in {{dye}}.',
            dye: (swatches[LINING[shown]] ?? LINING[shown]).toLowerCase(),
          })}
        </span>
      </p>
      <ul className="mf-ledger" aria-label={t('maison.fan-ledger', { defaultValue: 'Each dye and its lining' })}>
        {SWATCHES.map((s) => (
          <li key={s}>
            <span className="mf-chip" aria-hidden="true" style={{ background: `var(${swatchVar(s)})` }} />
            <span>{swatches[s] ?? s}</span>
            <span className="mf-leader" aria-hidden="true" />
            <span className="mf-lined">{swatches[LINING[s]] ?? LINING[s]}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

export default function MaisonPage() {
  const { t } = useTranslation('c-rmhfashion');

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
    {
      value: GARMENTS.length,
      label: t('maison.num.garments', { defaultValue: 'garments and accessories on the rail' }),
    },
    { value: SWATCHES.length, label: t('maison.num.dyes', { defaultValue: 'dyes in the dye book' }) },
    { value: SLOT_COUNT, label: t('maison.num.slots', { defaultValue: 'places on the body that hold one thing' }) },
    { value: COLLECTION_IDS.length, label: t('maison.num.collections', { defaultValue: 'collections' }) },
    { value: ALL_LOOKS.length, label: t('maison.num.looks', { defaultValue: 'looks, each one dressable in 3D' }) },
    { value: 3, label: t('maison.num.controls', { defaultValue: 'controls: the figure, the wardrobe, the dye' }) },
  ];

  return (
    <div className="mf">
      <header className="mf-mast fx-wrap">
        <div className="mf-mast-row fx-caps">
          <span>{t('nav.maison', { defaultValue: 'The Maison' })}</span>
          <span>{t('maison.script', { defaultValue: 'Fondée sur le corps' })}</span>
        </div>
        <h1 className="mf-headline">{t('maison.title', { defaultValue: 'A house with three rules' })}</h1>
        <div className="mf-intro">
          <p className="mf-lede">
            {t('maison.lede', {
              defaultValue:
                'RMH Fashion is the couture house of RMH Studios. It makes clothes the way a tailor measures: the person first, then the cloth, then the thickness of the cloth. Everything else on this site follows from three rules.',
            })}
          </p>
          <p className="mf-sign" aria-hidden="true">
            RMH Fashion
          </p>
        </div>
      </header>

      <section className="mf-rules fx-wrap" aria-labelledby="rmhf-rules">
        <h2 id="rmhf-rules" className="fx-caps mf-kicker">
          {t('maison.rules-title', { defaultValue: 'The rules of the house' })}
        </h2>
        <ol className="mf-cols">
          {rules.map((r) => (
            <li key={r.n}>
              <span className="mf-num" aria-hidden="true">
                {r.n}
              </span>
              <h3 className="mf-rule-title">{r.title}</h3>
              <p className="mf-text">{r.body}</p>
            </li>
          ))}
        </ol>
      </section>

      <section className="mf-numbers fx-wrap" aria-labelledby="rmhf-numbers">
        <div className="mf-numbers-copy">
          <p className="fx-caps mf-kicker">{t('maison.numbers-kicker', { defaultValue: 'The house in numbers' })}</p>
          <h2 id="rmhf-numbers" className="mf-h2">
            {t('maison.numbers-title', { defaultValue: 'Counted from the wardrobe itself.' })}
          </h2>
          <dl className="mf-sheet">
            {numbers.map((n) => (
              <div key={n.label}>
                <dt>{n.label}</dt>
                <dd>{n.value}</dd>
              </div>
            ))}
          </dl>
        </div>
        <figure className="mf-ancestor fx-mount">
          <div className="fx-mount-frame">
            <img
              suppressHydrationWarning
              src={ROBE.src}
              width={ROBE.width}
              height={ROBE.height}
              alt={t('maison.ancestor-alt', {
                defaultValue: 'A robe à la française of the 1760s on a dress form, in pale silk with ruffled trim',
              })}
              loading="lazy"
              decoding="async"
            />
          </div>
          <figcaption>
            <span className="fx-caps">{t('maison.ancestor-kicker', { defaultValue: 'The ancestor' })}</span>
            {t('maison.ancestor-cap', {
              defaultValue:
                'A robe whose bodice is also a list of parts. Robe à la française, 1760–70, The Metropolitan Museum of Art, Open Access.',
            })}
          </figcaption>
        </figure>
      </section>

      <section className="mf-dyes fx-wrap" aria-labelledby="rmhf-dyes">
        <div className="mf-dyes-copy">
          <h2 id="rmhf-dyes" className="mf-h2">
            {t('maison.dyes-title', { defaultValue: 'The dye book' })}
          </h2>
          <p className="mf-text">
            {t('maison.dyes-body-rose', {
              defaultValue:
                'Un rouge reste rouge: a red coat is red in every light. The house dyes are fixed colours, not a theme, so the swatch you choose in the studio and the cloth on the figure are the same value, and turning the lights down never re-dyes anybody’s clothes. The twelfth dye is the house rose, the colour of the house itself.',
            })}
          </p>
          <div className="mf-lining">
            <p className="fx-caps mf-kicker">{t('maison.lining-kicker', { defaultValue: 'The Hall of Mirrors' })}</p>
            <h3 className="mf-rule-title">
              {t('maison.lining-title', { defaultValue: 'Every outer layer has a second colour underneath.' })}
            </h3>
            <p className="mf-text">
              {t('maison.lining-note', {
                defaultValue:
                  'Press a dye to see its lining. In the studio each layer is dyed on its own, so a rose coat can be lined in another colour and the lining shows wherever the coat opens.',
              })}
            </p>
          </div>
        </div>
        <DyeBook />
      </section>

      <section className="mf-rooms fx-wrap" aria-labelledby="rmhf-rooms">
        <h2 id="rmhf-rooms" className="mf-h2">
          {t('maison.rooms-title', { defaultValue: 'The rooms of the house' })}
        </h2>
        <ul className="mf-room-list">
          <li>
            <FLink to="/rmh-fashion/atelier" className="mf-room">
              <span className="mf-room-name">{t('nav.atelier', { defaultValue: 'Atelier' })}</span>
              <span>
                {t('maison.room-atelier', { defaultValue: 'How a garment is made from a body, in six steps.' })}
              </span>
            </FLink>
          </li>
          <li>
            <FLink to="/rmh-fashion/studio" className="mf-room">
              <span className="mf-room-name">{t('nav.studio', { defaultValue: 'Studio' })}</span>
              <span>
                {t('maison.room-studio', {
                  defaultValue: 'The fitting room: a figure you design and the whole wardrobe, in 3D.',
                })}
              </span>
            </FLink>
          </li>
          <li>
            <FLink to="/rmh-fashion/lookbook" className="mf-room">
              <span className="mf-room-name">{t('nav.lookbook', { defaultValue: 'Lookbook' })}</span>
              <span>
                {t('maison.room-lookbook', { defaultValue: 'All sixteen looks hung salon-style, floor to ceiling.' })}
              </span>
            </FLink>
          </li>
          <li>
            <FLink to="/rmh-fashion/appointments" className="mf-room">
              <span className="mf-room-name">
                {t('footer.appointments', { defaultValue: 'Salons and appointments' })}
              </span>
              <span>{t('maison.room-salons', { defaultValue: 'Three salons and a fitting book.' })}</span>
            </FLink>
          </li>
        </ul>
        <FLink to="/rmh-fashion/collections" className="fx-btn fx-btn-solid">
          {t('home.cta-collections', { defaultValue: 'See the collections' })}
        </FLink>
      </section>
    </div>
  );
}
