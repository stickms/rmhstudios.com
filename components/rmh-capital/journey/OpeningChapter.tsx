/**
 * The journey's opening chapter (Journey.tsx), at /rmh-capital: what RMH Capital is, in one screen. It holds the
 * document's only h1.
 *
 * One panel, one screen wide, composed on the content box's 12 columns: the headline in ink, one sentence and the two
 * ways in on the left seven; a picture of people at work on the right five, from the headline's top line to the
 * figures; the four figures as one row across all twelve, a scale note under each money figure. On a phone the panel
 * is two screens: the headline, the sentence and the ways in; then the picture above the figures.
 *
 * Nothing here is said again further along the journey: the businesses, the deals, the firm's links and careers each
 * live in their own chapter or page.
 */
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { Ink } from '../ink/Ink';
import { Chapter } from '../tape/Chapter';
import { Panel } from '../tape/Panel';
import { Cta } from '../ui/Cta';
import { Figure } from '../ui/Figure';
import { Plate } from '../ui/Plate';
import { ScaleNote } from '../ui/ScaleNote';

export function OpeningChapter() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const figures = [
    {
      id: 'businesses',
      value: '6',
      amount: 6,
      label: t('stat-1', { defaultValue: 'Integrated businesses under one platform' }),
    },
    {
      id: 'markets',
      value: '20+',
      amount: 20,
      label: t('stat-3', { defaultValue: 'Markets served across the Americas, Europe, and Asia' }),
    },
    {
      id: 'nvidiamd',
      value: '$955',
      unit: t('tomb-unit-billion', { defaultValue: 'billion' }),
      amount: 955e9,
      usd: 955e9,
      label: t('home-fig-nvidiamd', { defaultValue: 'AMD and Nvidia, combined to form NvidiAMD' }),
    },
    {
      id: 'tibet',
      value: '$35',
      unit: t('tomb-unit-million', { defaultValue: 'million' }),
      amount: 35e6,
      usd: 35e6,
      label: t('home-fig-acquisition', {
        defaultValue: "Facility for Bain Capital's acquisition of Tibetan Buddhism",
      }),
    },
  ];

  return (
    <Chapter
      id="opening"
      path="/rmh-capital"
      label={t('ax-chrome-menu-home', { defaultValue: 'Home' })}
      axis={{ label: axes.home }}
    >
      <Panel
        size="screen"
        className="rc-home-lead"
        labelledBy="rc-home-title"
        tick={t('ax-home-tick-lead', { defaultValue: 'Overview' })}
      >
        <div className="rc-home-grid">
          <div className="rc-home-text">
            <Ink as="h1" id="rc-home-title" className="rc-home-h1">
              {t('hero-heading', { defaultValue: 'Capital, advisory, and intelligence across the full company arc' })}
            </Ink>
            <p className="rc-home-lede">
              {t('ax-home-lede', {
                defaultValue:
                  'RMH Capital is an integrated investment bank: one firm that brings advisory, capital and research to a company at every stage, from its first funding round to its last sale.',
              })}
            </p>
            <div className="rc-actions rc-home-actions">
              <Cta to="/rmh-capital/firm" hero>
                {t('ax-home-cta-firm', { defaultValue: 'Our firm' })}
              </Cta>
              <Cta to="/rmh-capital/deals" variant="line">
                {t('ax-home-cta-deals', { defaultValue: 'Our deals' })}
              </Cta>
            </div>
          </div>
          <div className="rc-home-pic">
            <Plate
              name="gen-investment-banking"
              loading="eager"
              sizes="(min-width: 820px) 42vw, 92vw"
              alt={t('ax-home-plate-alt', {
                defaultValue:
                  'Bankers and lawyers around a boardroom table covered in papers, two of them shaking hands across it, with a city skyline behind the glass.',
              })}
            />
          </div>
          <ul className="rc-home-figures">
            {figures.map((f) => (
              <li key={f.id} className="rc-home-fig">
                <Figure value={f.value} unit={f.unit} amount={f.amount} label={f.label} size="medium" />
                {f.usd ? <ScaleNote usd={f.usd} className="rc-home-scale" /> : null}
              </li>
            ))}
          </ul>
        </div>
      </Panel>
    </Chapter>
  );
}
