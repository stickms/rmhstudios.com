/**
 * The cellar: the pairings (a pinned scene: a roemer fills as the nine courses
 * pass beside it), the full pairing card as a table, and the room downstairs.
 */
import { useTranslation } from 'react-i18next';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { JUICE_PAIRING_SEK, WINE_PAIRING_SEK } from '@/lib/rebar-rutabaga/prices';
import { courseText, juicePairing } from './copy';
import { Frame } from './ornament';
import { ClosingBand, PageHead, SectionHead, useKronor } from './shared';
import { usePinnedScene } from './motion/useGsapScope';
import { CellarToys, OpenFrame } from './fx';

/** A roemer: prunted stem, a bowl whose wine level the scene raises. */
function Roemer() {
  return (
    <svg className="rr-glass" viewBox="0 0 200 360" aria-hidden="true" focusable="false">
      <defs>
        <clipPath id="rr-bowl">
          <path d="M30 150C26 90 50 30 100 20C150 30 174 90 170 150C166 182 140 196 100 196C60 196 34 182 30 150Z" />
        </clipPath>
      </defs>
      <g clipPath="url(#rr-bowl)">
        <rect className="rr-wine" x="20" y="40" width="160" height="170" fill="url(#rr-claret)" opacity="0.92" />
      </g>
      <path d="M30 150C26 90 50 30 100 20C150 30 174 90 170 150C166 182 140 196 100 196C60 196 34 182 30 150Z" fill="rgba(206,224,170,0.06)" stroke="rgba(230,240,210,0.6)" strokeWidth="2" />
      <path d="M52 60C44 82 42 112 46 140" stroke="#fff" strokeWidth="3" opacity="0.4" fill="none" strokeLinecap="round" />
      <path d="M84 196H116V280H84Z" fill="rgba(110,140,80,0.35)" stroke="rgba(190,214,150,0.5)" />
      {[214, 238, 262].map((y) => (
        <circle key={y} cx="100" cy={y} r="9" fill="rgba(150,180,100,0.45)" stroke="rgba(214,232,180,0.6)" />
      ))}
      <path d="M50 352C56 312 80 288 100 280C120 288 144 312 150 352Z" fill="rgba(110,140,80,0.3)" stroke="rgba(190,214,150,0.5)" />
    </svg>
  );
}

function Pour() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const ref = usePinnedScene<HTMLElement>((tl, root) => {
    tl.fromTo(root.querySelector('.rr-wine'), { y: 160 }, { y: 0, duration: 1 }, 0);
    root.querySelectorAll('.rr-pour-row').forEach((row, i) => {
      tl.fromTo(row, { opacity: 0.3 }, { opacity: 1, duration: 0.08 }, i * 0.1);
    });
  }, '+=140%');
  return (
    <section className="rr-section" ref={ref} aria-labelledby="rr-pour" style={{ minHeight: '100svh', display: 'grid', alignContent: 'center' }}>
      <div className="rr-wrap rr-split rr-split-flip" style={{ alignItems: 'center' }}>
        <div>
          <SectionHead
            id="rr-pour"
            kicker={t('cellar.pourKicker', { defaultValue: 'The wine pairing' })}
            title={t('cellar.pourTitle', { defaultValue: 'Eight pours for nine courses.' })}
            lede={t('cellar.pourLede', { defaultValue: 'The birch caviar is served with nothing, because anything would be in the way. Every other course has one glass, poured at the table, about 70 ml.' })}
          />
          <ol className="rr-facts" style={{ display: 'grid' }}>
            {COURSES.map((c) => (
              <li key={c.id} className="rr-pour-row" style={{ display: 'grid', gridTemplateColumns: '2rem minmax(0,1fr) auto', gap: 14, padding: '10px 0', borderBlockEnd: '1px solid var(--rr-rule)' }}>
                <span className="rr-course-no" aria-hidden="true">
                  {c.no}
                </span>
                <span>{courseText(c.id, t).name}</span>
                <span style={{ color: 'var(--rr-linen-soft)', textAlign: 'end' }}>{courseText(c.id, t).pairing}</span>
              </li>
            ))}
          </ol>
        </div>
        <Roemer />
      </div>
    </section>
  );
}

function PairingCard() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  return (
    <section className="rr-section" aria-labelledby="rr-card">
      <div className="rr-wrap">
        <SectionHead
          id="rr-card"
          kicker={t('cellar.cardKicker', { defaultValue: 'Both pairings' })}
          title={t('cellar.cardTitle', { defaultValue: 'The card, course by course.' })}
        />
        <div className="rr-table-wrap">
          <table className="rr-table">
            <caption>
              {t('cellar.cardCaption', {
                defaultValue: 'Wine pairing {{wine}} a guest; juice pairing {{juice}}, pressed and fermented in the kitchen.',
                wine: kr(WINE_PAIRING_SEK),
                juice: kr(JUICE_PAIRING_SEK),
              })}
            </caption>
            <thead>
              <tr>
                <th scope="col">{t('cellar.colCourse', { defaultValue: 'Course' })}</th>
                <th scope="col">{t('cellar.colWine', { defaultValue: 'Wine' })}</th>
                <th scope="col">{t('cellar.colJuice', { defaultValue: 'Juice' })}</th>
              </tr>
            </thead>
            <tbody>
              {COURSES.map((c) => {
                const text = courseText(c.id, t);
                return (
                  <tr key={c.id}>
                    <td className="rr-cell-key">{text.name}</td>
                    <td>{text.pairing}</td>
                    <td>{juicePairing(c.id, t)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </div>
    </section>
  );
}

function Downstairs() {
  const { t, i18n } = useTranslation('c-rebar-rutabaga');
  const kr = useKronor();
  const facts = [
    [t('cellar.factBottles', { defaultValue: 'Bottles' }), new Intl.NumberFormat(i18n.language || 'en').format(1400)],
    [t('cellar.factTemp', { defaultValue: 'Temperature' }), '11 °C'],
    [t('cellar.factDepth', { defaultValue: 'Below the slab' }), '3.2 m'],
    [t('cellar.factGlass', { defaultValue: 'By the glass' }), t('cellar.factGlassValue', { defaultValue: 'Twelve, changed weekly' })],
    [t('cellar.factCorkage', { defaultValue: 'Your own bottle' }), t('cellar.factCorkageValue', { defaultValue: '{{price}}, one bottle per table', price: kr(450) })],
  ] as const;
  return (
    <section className="rr-section" aria-labelledby="rr-down">
      <div className="rr-wrap rr-split rr-split-even">
        <OpenFrame>
        <Frame className="rr-panel">
          <SectionHead
            id="rr-down"
            kicker={t('cellar.downKicker', { defaultValue: 'Downstairs' })}
            title={t('cellar.downTitle', { defaultValue: 'The foundry’s oil store.' })}
          />
          <p className="rr-body">
            {t('cellar.downBody', {
              defaultValue:
                'The foundry kept its cutting oil in a concrete pit under the weighbridge, which holds eleven degrees all year without a compressor. It took four months to get the smell out. Now it holds 1,400 bottles, mostly the cool, high-acid wines that stand up to a sphere: Mosel, Jura, Chablis, the Loire, the northern Rhône.',
            })}
          </p>
          <p className="rr-body">
            {t('cellar.downBody2', {
              defaultValue: 'Non-drinkers are not an afterthought: the juice pairing is made in the kitchen that afternoon, from the same producers as the food.',
            })}
          </p>
        </Frame>
        </OpenFrame>
        <dl className="rr-facts">
          {facts.map(([k, v]) => (
            <div key={k}>
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          ))}
        </dl>
      </div>
    </section>
  );
}

export function CellarPage() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <>
      <PageHead
        kicker={t('cellar.kicker', { defaultValue: 'The cellar' })}
        title={t('cellar.title', { defaultValue: 'Claret, pewter, and something cold to start.' })}
        lede={t('cellar.lede', {
          defaultValue: 'Two pairings, poured course by course: one from the cellar under the weighbridge, one pressed and fermented in the kitchen. Both are optional; neither is an afterthought.',
        })}
      />
      <Pour />
      <PairingCard />
      <Downstairs />
      <CellarToys />
      <ClosingBand line={t('cellar.closingLine', { defaultValue: 'The first glass is birch sap, and it is on the house.' })} />
    </>
  );
}
