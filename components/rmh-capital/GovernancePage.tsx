/**
 * RMH Capital, Governance. x is the order of decision: the Board, the Chief Executive, the Executive Committee, the
 * six business heads. Then the three rules, the ten officers and the six heads, as people in columns. These people
 * are fiction; titles are exactly as `docs/people.md` writes them.
 *
 * The one move: two lanes run along the first four panels. The top lane is who decides, in order. The lower lane is
 * who can say no: it starts at the Board's Audit & Risk Committee, runs one stage to the right, and ends at Risk,
 * Legal and Compliance, which also join the Chief Executive's line. Nothing below that lane overrules it.
 */
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { BUSINESS_IDS, getBusiness } from './content/businesses';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Column, Columns } from './ui/Columns';
import { Cta } from './ui/Cta';

export default function GovernancePage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const officers = [
    {
      name: t('person-okpara', { defaultValue: 'Adaeze Okpara' }),
      title: t('title-ceo', { defaultValue: 'Chair & Chief Executive Officer' }),
      remit: t('hb-gov-r-okpara', {
        defaultValue: 'The platform thesis. Chairs the Executive Committee; the six business heads report to her.',
      }),
    },
    {
      name: t('person-lindqvist', { defaultValue: 'Tomas Lindqvist' }),
      title: t('title-coo', { defaultValue: 'President & Chief Operating Officer' }),
      remit: t('hb-gov-r-lindqvist', {
        defaultValue: 'Runs the firm day to day: operations, the operating plan and the seams between businesses.',
      }),
    },
    {
      name: t('person-castellanos', { defaultValue: 'Miriam Castellanos' }),
      title: t('title-cfo', { defaultValue: 'Chief Financial Officer' }),
      remit: t('hb-gov-r-castellanos', {
        defaultValue: 'Capital, liquidity, financial controls and the firm’s own balance sheet.',
      }),
    },
    {
      name: t('person-iwasaki', { defaultValue: 'Hana Iwasaki' }),
      title: t('title-cro', { defaultValue: 'Chief Risk Officer' }),
      remit: t('hb-gov-r-iwasaki', {
        defaultValue: 'The single risk framework across advising, markets, lending and investing.',
      }),
    },
    {
      name: t('person-barakat', { defaultValue: 'Yusuf Barakat' }),
      title: t('title-cclo', { defaultValue: 'Chief Client Officer' }),
      remit: t('hb-gov-r-barakat', { defaultValue: 'The single client record and the coverage model built on it.' }),
    },
    {
      name: t('person-bhattacharya', { defaultValue: 'Priya Bhattacharya' }),
      title: t('title-gc', { defaultValue: 'General Counsel & Chief Legal Officer' }),
      remit: t('hb-gov-r-bhattacharya', {
        defaultValue: 'Legal, corporate governance and the ethics walls between businesses.',
      }),
    },
    {
      name: t('person-haddad', { defaultValue: 'Nadia Haddad' }),
      title: t('title-cco-compliance', { defaultValue: 'Chief Compliance Officer' }),
      remit: t('hb-gov-r-haddad', {
        defaultValue:
          'Regulatory compliance, surveillance and the conflicts regime. Independent of the businesses by design.',
      }),
    },
    {
      name: t('person-mwangi', { defaultValue: 'Samuel Mwangi' }),
      title: t('title-cto', { defaultValue: 'Chief Technology Officer' }),
      remit: t('hb-gov-r-mwangi', {
        defaultValue: 'The client-record platform, execution and risk systems, data and cyber security.',
      }),
    },
    {
      name: t('person-marchetti', { defaultValue: 'Giulia Marchetti' }),
      title: t('title-cso', { defaultValue: 'Chief Strategy Officer' }),
      remit: t('hb-gov-r-marchetti', {
        defaultValue: 'Where the platform goes next, and the case for each step. Owns the firm’s three regions.',
      }),
    },
    {
      name: t('person-rahimi', { defaultValue: 'Farid Rahimi' }),
      title: t('title-cpo', { defaultValue: 'Chief People Officer' }),
      remit: t('hb-gov-r-rahimi', {
        defaultValue: 'Hiring, development and the incentive design that rewards bringing the whole firm to a client.',
      }),
    },
  ];
  const heads = BUSINESS_IDS.map((id) => getBusiness(t, id));
  const rules = [
    {
      title: t('hb-gov-rule-1-title', { defaultValue: 'The control functions are independent.' }),
      body: t('hb-gov-rule-1-body', {
        defaultValue:
          'Risk, Legal and Compliance report to the Chief Executive and have a direct line to the Board’s Audit & Risk Committee. A business head cannot overrule them, and nobody at the firm wins an argument against them by bringing in revenue.',
      }),
    },
    {
      title: t('hb-gov-rule-2-title', { defaultValue: 'Each connector has an owner.' }),
      body: t('hb-gov-rule-2-body', {
        defaultValue:
          'One client record: Yusuf Barakat. One risk framework: Hana Iwasaki. One incentive: Farid Rahimi, with Miriam Castellanos on the compensation arithmetic. Integration that nobody answers for is integration nobody does.',
      }),
    },
    {
      title: t('hb-gov-rule-3-title', { defaultValue: 'Everyone is measured on the same three things.' }),
      body: t('hb-gov-rule-3-body', {
        defaultValue:
          'Performance against plan, the strength of client relationships, and a compliance record without a blemish, in equal measure. Get one without the others, and you have not done the job. That applies to the Executive Committee too.',
      }),
    },
  ];

  /** Two people to a panel: a column each, a hairline between. The first panel carries the section's heading. */
  const pairTick = (a: string, b?: string) =>
    b ? t('ax-gov-tick-pair', { defaultValue: '{{a}} and {{b}}', a, b }) : a;
  const officerGroups = [officers.slice(0, 2), officers.slice(2, 4), officers.slice(4, 6), officers.slice(6, 8), officers.slice(8, 10)];
  const headGroups = [heads.slice(0, 1), heads.slice(1, 3), heads.slice(3, 5), heads.slice(5, 6)];

  const boardName = t('hb-gov-board', { defaultValue: 'The Board' });
  const ceoTitle = t('title-ceo', { defaultValue: 'Chair & Chief Executive Officer' });
  const excoName = t('hb-gov-exco', { defaultValue: 'The Executive Committee' });
  const headsName = t('hb-gov-heads', { defaultValue: 'Six business heads' });

  return (
    <Tape axis={{ label: axes.governance }}>
      {/* 1. The lead */}
      <Panel
        size="lead"
        className="rc-gov-lead"
        labelledBy="rc-gov-title"
        tick={t('ax-gov-tick-lead', { defaultValue: 'Overview' })}
      >
        <h1 id="rc-gov-title" className="rc-t-display rc-shift rc-gov-h1">
          {t('hb-gov-title', { defaultValue: 'Who decides, who can say no.' })}
        </h1>
        <p className="rc-t-body rc-gov-lede">
          {t('hb-gov-lede', {
            defaultValue:
              'Decisions close to the client, accountability across the firm. Business heads own their results; the control functions own the limits; the Board holds both to account.',
          })}
        </p>
      </Panel>

      {/* 2. The order of decision: four stages, two lanes */}
      <Panel
        className="rc-gov-s1"
        labelledBy="rc-gov-order-title"
        tick={boardName}
      >
        <div className="rc-gov-s1-wrap">
          <h2 id="rc-gov-order-title" className="rc-gov-big">
            {t('hb-gov-order-title', { defaultValue: 'Two lines of report, one of them straight to the Board.' })}
          </h2>
          <div className="rc-gov-stage" role="group" aria-label={t('hb-gov-order-label', { defaultValue: 'Reporting lines' })}>
            <div className="rc-gov-row rc-gov-row--decide rc-gov-row--from">
              <h3 className="rc-t-title rc-gov-name">{boardName}</h3>
            </div>
            <div className="rc-gov-row rc-gov-row--say-no rc-gov-row--from">
              <p className="rc-t-body rc-gov-note">
                {t('hb-gov-board-note', { defaultValue: 'and its Audit & Risk Committee' })}
              </p>
            </div>
          </div>
        </div>
      </Panel>
      <Panel className="rc-gov-s2" labelledBy="rc-gov-s2-name" tick={ceoTitle}>
        <div className="rc-gov-stage rc-gov-stage--join">
          <div className="rc-gov-row rc-gov-row--decide">
            <h3 id="rc-gov-s2-name" className="rc-t-title rc-gov-name">
              {t('person-okpara', { defaultValue: 'Adaeze Okpara' })}
            </h3>
            <p className="rc-t-body rc-gov-note">{ceoTitle}</p>
          </div>
          <div className="rc-gov-row rc-gov-row--say-no rc-gov-row--to">
            <h3 className="rc-t-title rc-gov-name">
              {t('hb-gov-control', { defaultValue: 'Risk, Legal and Compliance' })}
            </h3>
            <p className="rc-t-body rc-gov-note">
              {t('hb-gov-control-note', {
                defaultValue: 'Report to the Chief Executive, and directly to the Audit & Risk Committee',
              })}
            </p>
          </div>
        </div>
      </Panel>
      <Panel className="rc-gov-s3" labelledBy="rc-gov-s3-name" tick={excoName}>
        <div className="rc-gov-stage">
          <div className="rc-gov-row rc-gov-row--decide">
            <h3 id="rc-gov-s3-name" className="rc-t-title rc-gov-name">
              {excoName}
            </h3>
            <p className="rc-t-body rc-gov-note">
              {t('hb-gov-exco-note', { defaultValue: 'Ten officers, each owning a function across all six businesses' })}
            </p>
          </div>
        </div>
      </Panel>
      <Panel className="rc-gov-s4" labelledBy="rc-gov-s4-name" tick={headsName}>
        <div className="rc-gov-stage">
          <div className="rc-gov-row rc-gov-row--decide">
            <h3 id="rc-gov-s4-name" className="rc-t-title rc-gov-name">
              {headsName}
            </h3>
            <p className="rc-t-body rc-gov-note">
              {t('hb-gov-heads-note', { defaultValue: 'Full ownership of results, inside firm-wide controls' })}
            </p>
          </div>
        </div>
      </Panel>

      {/* 3. The three rules */}
      <Panel
        className="rc-gov-rule1"
        labelledBy="rc-gov-rules-title"
        tick={t('ax-gov-tick-rules', { defaultValue: 'Three rules' })}
      >
        <div className="rc-gov-rules-row">
          <h2 id="rc-gov-rules-title" className="rc-gov-big">
            {t('hb-gov-rules-title', { defaultValue: 'Three rules that hold the house up.' })}
          </h2>
          <div className="rc-gov-rule rc-gov-rule--first">
            <h3 className="rc-gov-rule-title">{rules[0]!.title}</h3>
            <p className="rc-t-body rc-gov-rule-body">{rules[0]!.body}</p>
          </div>
        </div>
      </Panel>
      {rules.slice(1).map((r, i) => (
        <Panel
          key={i}
          as="article"
          size="read"
          className="rc-gov-rule-panel"
          labelledBy={`rc-gov-rule-${i + 2}`}
          tick={r.title}
        >
          <h3 id={`rc-gov-rule-${i + 2}`} className="rc-gov-rule-title">
            {r.title}
          </h3>
          <p className="rc-t-body rc-gov-rule-body">{r.body}</p>
        </Panel>
      ))}

      {/* 4. The Executive Committee: two people to a panel */}
      {officerGroups.map((g, gi) => (
        <Panel
          key={g[0]!.name}
          className="rc-gov-people-panel"
          labelledBy={gi === 0 ? 'rc-gov-exco-title' : undefined}
          label={gi === 0 ? undefined : pairTick(g[0]!.name, g[1]?.name)}
          tick={gi === 0 ? t('hb-gov-exco-eyebrow', { defaultValue: 'Executive Committee' }) : pairTick(g[0]!.name, g[1]?.name)}
        >
          <div className="rc-gov-people-row">
            {gi === 0 ? (
              <h2 id="rc-gov-exco-title" className="rc-gov-big rc-gov-peoplehead">
                {t('hb-gov-exco-title', { defaultValue: 'Ten officers.' })}
              </h2>
            ) : null}
            <Columns as="ul" className={gi === 0 ? 'rc-gov-people rc-gov-people--rule' : 'rc-gov-people'}>
              {g.map((o) => (
                <Column as="li" key={o.name}>
                  <h3 className="rc-t-title rc-gov-name">{o.name}</h3>
                  <p className="rc-t-head rc-gov-role">{o.title}</p>
                  <p className="rc-t-body rc-gov-remit">{o.remit}</p>
                </Column>
              ))}
            </Columns>
          </div>
        </Panel>
      ))}

      {/* 5. The six business heads */}
      {headGroups.map((g, gi) => (
        <Panel
          key={g[0]!.id}
          className="rc-gov-people-panel"
          labelledBy={gi === 0 ? 'rc-gov-heads-title' : undefined}
          label={gi === 0 ? undefined : pairTick(g[0]!.leader.name, g[1]?.leader.name)}
          tick={
            gi === 0
              ? t('hb-gov-heads-eyebrow', { defaultValue: 'The businesses' })
              : pairTick(g[0]!.leader.name, g[1]?.leader.name)
          }
        >
          <div className="rc-gov-people-row">
            {gi === 0 ? (
              <div className="rc-gov-peoplehead rc-gov-heads-intro">
                <h2 id="rc-gov-heads-title" className="rc-gov-big">
                  {t('hb-gov-heads-title', { defaultValue: 'Six heads, each answering for one business.' })}
                </h2>
                <p className="rc-t-body rc-gov-heads-lede">
                  {t('hb-gov-heads-lede', {
                    defaultValue:
                      'The venture, consulting and private equity leaders are Managing Partners rather than Heads: those three businesses are partnerships, and the title says so.',
                  })}
                </p>
              </div>
            ) : null}
            <Columns as="ul" className={gi === 0 ? 'rc-gov-people rc-gov-people--rule' : 'rc-gov-people'}>
              {g.map((b) => (
                <Column as="li" key={b.id}>
                  <h3 className="rc-t-title rc-gov-name">{b.leader.name}</h3>
                  <p className="rc-t-head rc-gov-role">{b.leader.title}</p>
                  <p className="rc-t-body rc-gov-remit">
                    <CapLink to={`/rmh-capital/businesses/${b.id}`} className="rc-link">
                      {b.alias ? `${b.name} (${b.alias})` : b.name}
                    </CapLink>
                  </p>
                </Column>
              ))}
            </Columns>
            {gi === headGroups.length - 1 ? (
              <p className="rc-t-small rc-notice rc-gov-fiction">
                {t('hb-gov-fiction', {
                  defaultValue:
                    'These people are fiction, as RMH Capital is. No name is drawn from a living executive. Regional leadership is deliberately unfilled: the seat waits for a decision, not an improvisation.',
                })}
              </p>
            ) : null}
          </div>
        </Panel>
      ))}

      {/* 6. Close */}
      <Panel
        tone="tint"
        className="rc-gov-close"
        labelledBy="rc-gov-close-title"
        tick={t('contact-us', { defaultValue: 'Contact us' })}
      >
        <h2 id="rc-gov-close-title" className="rc-t-display rc-gov-close-title">
          {t('hb-gov-close', { defaultValue: 'Questions for the firm’s governance?' })}
        </h2>
        <div className="rc-actions rc-gov-close-actions">
          <Cta to="/rmh-capital/contact" search={{ type: 'General Inquiry' }}>
            {t('contact-us', { defaultValue: 'Contact us' })}
          </Cta>
          <Cta to="/rmh-capital/strategy" variant="line">
            {t('nav-strategy', { defaultValue: 'Strategy' })}
          </Cta>
        </div>
      </Panel>
    </Tape>
  );
}
