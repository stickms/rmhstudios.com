/**
 * RMH Capital, Our platform (/rmh-capital/platform). One message: the six businesses let the firm stay with a
 * company for its whole life. Three panels and the end panel:
 *
 * 1. A company's life with us: the page's name and one sentence over one line with six stations, one screen wide
 *    (six equal columns on a desktop, one vertical line on a phone). Each station names a stage, the business that
 *    serves it and links to that business. The markup holds one h1 and one sentence at every width.
 * 2. What makes it one firm: one client record, one team.
 * 3. What we believe: three sentences, then the three places to go next (Businesses, Team and the 2026 letter).
 *
 * The business hand-offs (content/businesses.ts) describe how one business passes a company to the next; the six
 * stages here are those hand-offs in order. People live on the Team page, risk is not on this page.
 */
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { businessName } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';

export default function PlatformPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const stages: { id: BusinessId; stage: string; line: string }[] = [
    {
      id: 'venture-capital',
      stage: t('ax-platform-stage-funding-r3', { defaultValue: 'Funding' }),
      line: t('ax-platform-line-funding', { defaultValue: 'RMHCombinator backs founders with their first check.' }),
    },
    {
      id: 'corporate-banking',
      stage: t('ax-platform-stage-credit-r3', { defaultValue: 'Credit' }),
      line: t('ax-platform-line-credit-r3', {
        defaultValue: 'Corporate Banking provides the company’s first credit facility.',
      }),
    },
    {
      id: 'investment-banking',
      stage: t('ax-platform-stage-raising-r3', { defaultValue: 'Advice' }),
      line: t('ax-platform-line-raising', {
        defaultValue: 'RMHan Stanley advises on financings, mergers and acquisitions.',
      }),
    },
    {
      id: 'markets',
      stage: t('ax-platform-stage-public-r3', { defaultValue: 'Listing' }),
      line: t('ax-platform-line-public-r3', { defaultValue: 'RMH Street takes the company public and trades its shares.' }),
    },
    {
      id: 'management-consulting',
      stage: t('ax-platform-stage-scale-r3', { defaultValue: 'Operations' }),
      line: t('ax-platform-line-scale', { defaultValue: 'RMHcKinsey advises on growth, operations and integration.' }),
    },
    {
      id: 'private-equity',
      stage: t('ax-platform-stage-sale-r3', { defaultValue: 'Ownership' }),
      line: t('ax-platform-line-sale', { defaultValue: 'RMHstone takes ownership and sees the company through its sale.' }),
    },
  ];

  const beliefs = [
    t('ax-platform-belief-client', { defaultValue: 'The client outlives the transaction.' }),
    t('ax-platform-belief-patient', { defaultValue: 'Patient capital earns its return.' }),
    t('ax-platform-belief-know', { defaultValue: 'We invest in what we know.' }),
  ];

  return (
    <Tape axis={{ label: axes.platform }} className="rc-pl">
      {/* 1. The page's name, its sentence and a company's life with us, in one panel. */}
      <Panel
        id="life"
        size="screen"
        className="rc-pl-life"
        labelledBy="rc-pl-title"
        tick={t('ax-platform-tick-life', { defaultValue: 'A company’s life' })}
      >
        <header className="rc-pl-head">
          <Ink as="h1" id="rc-pl-title" className="rc-t-display rc-pl-h1">
            {t('ax-platform-title', { defaultValue: 'Our platform' })}
          </Ink>
          <p className="rc-t-title rc-pl-lede">
            {t('ax-platform-lede', { defaultValue: 'We stay with a company from first funding to its sale.' })}
          </p>
        </header>
        <h2 className="rc-visually-hidden">
          {t('ax-platform-life-title', { defaultValue: 'A company’s life with us' })}
        </h2>
        <div className="rc-pl-seq">
          <span className="rc-pl-line" aria-hidden="true" />
          <ol className="rc-pl-stations">
            {stages.map((s) => (
              <li key={s.id} className="rc-pl-station">
                <h3 className="rc-t-title rc-pl-stage">{s.stage}</h3>
                <p className="rc-t-body rc-pl-what">{s.line}</p>
                <CapLink to={`/rmh-capital/businesses/${s.id}`} className="rc-link rc-pl-biz">
                  {businessName(t, s.id)}
                </CapLink>
              </li>
            ))}
          </ol>
        </div>
      </Panel>

      {/* 2. What makes it one firm, and the buttons that go on from there. */}
      <Panel
        id="one-firm"
        size="auto"
        className="rc-pl-one"
        labelledBy="rc-pl-one-h"
        tick={t('ax-platform-tick-one', { defaultValue: 'One firm' })}
      >
        <Ink as="h2" id="rc-pl-one-h" className="rc-t-section rc-pl-h2">
          {t('ax-platform-one-title', { defaultValue: 'What makes us one firm' })}
        </Ink>
        <div className="rc-pl-blocks">
          <div className="rc-pl-block">
            <h3 className="rc-t-title rc-pl-item">
              {t('ax-platform-record-title', { defaultValue: 'One client record' })}
            </h3>
            <p className="rc-t-body">
              {t('ax-platform-record-body', { defaultValue: 'Every business works from the same record of the client.' })}
            </p>
          </div>
          <div className="rc-pl-block">
            <h3 className="rc-t-title rc-pl-item">{t('ax-platform-team-title', { defaultValue: 'One team' })}</h3>
            <p className="rc-t-body">
              {t('ax-platform-team-body-r5', {
                defaultValue: 'The same people stay with the client as the company moves from one business to the next.',
              })}
            </p>
          </div>
        </div>
      </Panel>

      {/* 3. What we believe, and where to go next */}
      <Panel
        id="believe"
        size="auto"
        className="rc-pl-believe"
        labelledBy="rc-pl-believe-h"
        tick={t('ax-platform-tick-believe', { defaultValue: 'What we believe' })}
      >
        <Ink as="h2" id="rc-pl-believe-h" className="rc-t-section rc-pl-h2">
          {t('ax-platform-believe-title', { defaultValue: 'What we believe' })}
        </Ink>
        <ul className="rc-pl-beliefs">
          {beliefs.map((b) => (
            <li key={b} className="rc-t-title rc-pl-belief rc-pl-item">
              {b}
            </li>
          ))}
        </ul>
        <div className="rc-actions rc-pl-actions">
          <Cta to="/rmh-capital/businesses" variant="solid">
            {t('ax-platform-next-businesses-r3', { defaultValue: 'See our businesses' })}
          </Cta>
          <Cta to="/rmh-capital/team" variant="line">
            {t('ax-platform-next-team', { defaultValue: 'Meet the team' })}
          </Cta>
          <Cta to="/rmh-capital/insights/letter-to-partners-2026" variant="line">
            {t('ax-platform-next-letter', { defaultValue: 'Read the letter' })}
          </Cta>
        </div>
      </Panel>
    </Tape>
  );
}
