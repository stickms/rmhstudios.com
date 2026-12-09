/**
 * The journey's opening chapter (Journey.tsx), at /rmh-capital: what RMH Capital is. It holds the document's only h1.
 *
 * Its headline is the first site's line, "Capital, advisory, and intelligence across the full company arc", on ONE
 * line set so large that it runs the whole chapter (about two and a half screens) and holds its top; nothing sits on
 * it. The chapter is three panels, each one rest of the tape, so every rest is a whole screen in both directions:
 * the sentence and the two ways in (Overview), the picture (At a glance), and the three figures the site itself
 * proves, as large as the last stretch of the line allows, the last ending where the line ends (In numbers). The line
 * belongs to the first panel and paints over the other two. The figures belong to the first panel in the markup (so a
 * phone shows them on its first screen) and are placed over the third panel's room (styles/home.css has the numbers).
 * The line's last words arrive as the Businesses chapter begins.
 *
 * On a phone (or a short screen) the line wraps as a large heading on the first screen with the sentence, the ways in
 * and, at its foot, the three figures on a hairline; the second screen holds the picture alone, cropped so both people
 * stay in frame; the third panel is not shown.
 *
 * Nothing here is said again further along the journey: the businesses, the transactions, the firm's links and
 * careers each live in their own chapter or page.
 */
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { getDeal } from '../content/deals';
import { Ink } from '../ink/Ink';
import { Chapter } from '../tape/Chapter';
import { Panel } from '../tape/Panel';
import { Cta } from '../ui/Cta';
import { Figure } from '../ui/Figure';
import { Plate } from '../ui/Plate';

export function OpeningChapter() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const largest = getDeal(t, 'nvidiamd').tomb.amount;
  const figures = [
    { id: 'businesses', value: '6', amount: 6, label: t('ax-home-fig-businesses', { defaultValue: 'Businesses' }) },
    { id: 'offices', value: '12', amount: 12, label: t('ax-home-fig-offices', { defaultValue: 'Offices' }) },
    {
      id: 'largest',
      value: largest.value,
      unit: largest.unit,
      amount: 955e9,
      label: t('ax-home-fig-largest', { defaultValue: 'Largest transaction advised' }),
    },
  ];

  return (
    <Chapter
      id="opening"
      path="/rmh-capital"
      label={t('ax-chrome-menu-home', { defaultValue: 'Home' })}
      axis={{ label: axes.home }}
      className="rc-home"
    >
      {/* The first screen: the line starts here and runs on across the next two panels; the sentence and the ways in,
          and the three figures (placed over the third panel on a desktop, at the foot of this screen on a phone) */}
      <Panel
        size="auto"
        className="rc-home-a"
        labelledBy="rc-home-title"
        tick={t('ax-home-tick-lead', { defaultValue: 'Overview' })}
      >
        <Ink as="h1" id="rc-home-title" className="rc-home-h1">
          {t('ax-home-title-r4', {
            defaultValue: 'Capital, advisory, and intelligence across the full company arc',
          })}
        </Ink>
        <div className="rc-home-text" data-rc-block="">
          <p className="rc-home-lede">
            {t('ax-home-lede-r7', {
              defaultValue: 'RMH Capital is an integrated advisory and financial services platform for founders, boards and investors.',
            })}
          </p>
          <div className="rc-actions rc-home-actions">
            <Cta to="/rmh-capital/businesses" hero>
              {t('ax-home-cta-businesses-r3', { defaultValue: 'See our businesses' })}
            </Cta>
            <Cta to="/rmh-capital/deals" variant="line">
              {t('ax-home-cta-transactions-r3', { defaultValue: 'See transactions' })}
            </Cta>
          </div>
        </div>
        <ul className="rc-home-figures">
          {figures.map((f) => (
            <li key={f.id} className="rc-home-fig" data-rc-block="">
              <Figure value={f.value} unit={f.unit} amount={f.amount} label={f.label} size="large" />
            </li>
          ))}
        </ul>
      </Panel>

      {/* The second screen: the picture alone. */}
      <Panel
        size="auto"
        as="div"
        rest="edge"
        className="rc-home-b"
        tick={t('ax-home-tick-glance-r5', { defaultValue: 'At a glance' })}
      >
        <div className="rc-home-pic">
          <Plate
            name="photo-opening"
            loading="eager"
            sizes="(min-width: 820px) 64vw, 92vw"
            alt={t('ax-home-photo-alt', {
              defaultValue:
                'Two colleagues in silhouette at a tall office window, each holding a coffee, one pointing out at a skyline of towers.',
            })}
          />
        </div>
      </Panel>

      {/* The last screen: room for the figures (placed from the first panel), which end where the line ends (none on a phone) */}
      <Panel
        size="auto"
        as="div"
        rest="edge"
        className="rc-home-c"
        tick={t('ax-home-tick-numbers-r5', { defaultValue: 'In numbers' })}
      />
    </Chapter>
  );
}
