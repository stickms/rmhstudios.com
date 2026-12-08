/**
 * The journey's opening chapter (Journey.tsx), at /rmh-capital: what RMH Capital is, in one screen. It holds the
 * document's only h1.
 *
 * One panel, one screen wide, composed on the content box's 12 columns: the headline in ink, one sentence and the two
 * ways in on the left seven; a picture of people at work on the right five, from the headline's top line to the
 * foot; the one firm-level figure under the sentence on the left six. The deals' amounts are not here: the Deals
 * chapter says them once. On a phone the panel is two screens: the headline, the sentence and the ways in; then the
 * picture above the figure.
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

export function OpeningChapter() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const figures = [
    {
      id: 'markets',
      value: '20+',
      amount: 20,
      label: t('stat-3', { defaultValue: 'Markets served across the Americas, Europe, and Asia' }),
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
              {t('ax-home-lede-bank', { defaultValue: 'RMH Capital is an integrated investment bank.' })}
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
                <Figure value={f.value} amount={f.amount} label={f.label} size="medium" />
              </li>
            ))}
          </ul>
        </div>
      </Panel>
    </Chapter>
  );
}
