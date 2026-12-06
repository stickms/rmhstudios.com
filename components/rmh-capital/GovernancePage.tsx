/**
 * RMH Capital — Governance. Who decides, who can say no, and who they answer
 * to, as `docs/people.md` sets the firm out: the order of the house drawn as
 * a gilded diagram, the three rules that hold it up, the Executive Committee
 * and the six business heads as plain data tables, and the measure everyone
 * shares. These people are fiction; titles are exactly as written there.
 */
import { useTranslation } from 'react-i18next';
import { Frame, Medallion, roman } from './ornament';
import { Flythrough, FlythroughSection } from '@/components/venture-fx';
import { Page } from './motion/Page';
import { CapLink, Cta, PageHero, SectionHead } from './shared';
import { BUSINESS_IDS, getBusiness } from './content/businesses';

export default function GovernancePage() {
  const { t } = useTranslation('c-rmh-capital');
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

  return (
    <Page className="governance">
      <PageHero
        eyebrow={t('nav-governance', { defaultValue: 'Governance' })}
        title={t('hb-gov-title', { defaultValue: 'Who decides, who can say no.' })}
        lede={t('hb-gov-lede', {
          defaultValue:
            'Decisions close to the client, accountability across the firm. Business heads own their results; the control functions own the limits; the Board holds both to account.',
        })}
        emblem="shield"
      />

      {/* Effect 2: a toggle hangs the four rooms one behind another and the scroll flies the camera through them. */}
      <Flythrough
        className="cap-fly"
        toggleClassName="cap-fly-toggle"
        enterLabel={t('fx-fly-on', { defaultValue: 'Fly through the house' })}
        exitLabel={t('fx-fly-off', { defaultValue: 'Back to the page' })}
        navLabel={t('fx-fly-nav', { defaultValue: 'Rooms' })}
      >
        <FlythroughSection
          label={t('hb-gov-order-eyebrow', { defaultValue: 'The order of the house' })}
          className="sala sala--porphyry"
        >
          <div className="wrap">
            <SectionHead
              eyebrow={t('hb-gov-order-eyebrow', { defaultValue: 'The order of the house' })}
              title={t('hb-gov-order-title', {
                defaultValue: 'Two lines of report, one of them straight to the Board.',
              })}
            />
            <ol
              className="order"
              aria-label={t('hb-gov-order-label', { defaultValue: 'Reporting lines' })}
              data-rise-group=""
            >
              <li className="order-tier order-tier--board">
                <Frame className="order-node">
                  <span className="order-name">{t('hb-gov-board', { defaultValue: 'The Board' })}</span>
                  <span className="order-note">
                    {t('hb-gov-board-note', { defaultValue: 'and its Audit & Risk Committee' })}
                  </span>
                </Frame>
              </li>
              <li className="order-tier">
                <Frame className="order-node">
                  <span className="order-name">{t('person-okpara', { defaultValue: 'Adaeze Okpara' })}</span>
                  <span className="order-note">
                    {t('title-ceo', { defaultValue: 'Chair & Chief Executive Officer' })}
                  </span>
                </Frame>
                <Frame className="order-node order-node--control">
                  <span className="order-name">
                    {t('hb-gov-control', { defaultValue: 'Risk, Legal and Compliance' })}
                  </span>
                  <span className="order-note">
                    {t('hb-gov-control-note', {
                      defaultValue: 'Report to the Chief Executive, and directly to the Audit & Risk Committee',
                    })}
                  </span>
                </Frame>
              </li>
              <li className="order-tier order-tier--wide">
                <Frame className="order-node">
                  <span className="order-name">{t('hb-gov-exco', { defaultValue: 'The Executive Committee' })}</span>
                  <span className="order-note">
                    {t('hb-gov-exco-note', {
                      defaultValue: 'Ten officers, each owning a function across all six businesses',
                    })}
                  </span>
                </Frame>
                <Frame className="order-node">
                  <span className="order-name">{t('hb-gov-heads', { defaultValue: 'Six business heads' })}</span>
                  <span className="order-note">
                    {t('hb-gov-heads-note', { defaultValue: 'Full ownership of results, inside firm-wide controls' })}
                  </span>
                </Frame>
              </li>
            </ol>
          </div>
        </FlythroughSection>

        <FlythroughSection
          label={t('hb-gov-rules-title', { defaultValue: 'Three rules that hold the house up.' })}
          className="sala sala--marble"
        >
          <div className="wrap">
            <SectionHead title={t('hb-gov-rules-title', { defaultValue: 'Three rules that hold the house up.' })} />
            <ol className="cartouches cartouches--three" data-rise-group="">
              {rules.map((r, i) => (
                <li key={i} className="cartouche">
                  <span className="cartouche-num" aria-hidden="true">
                    {roman(i + 1)}
                  </span>
                  <h3 className="t-heading">{r.title}</h3>
                  <p>{r.body}</p>
                </li>
              ))}
            </ol>
          </div>
        </FlythroughSection>

        <FlythroughSection
          label={t('hb-gov-exco-eyebrow', { defaultValue: 'Executive Committee' })}
          className="sala sala--porphyry"
        >
          <div className="wrap">
            <SectionHead
              eyebrow={t('hb-gov-exco-eyebrow', { defaultValue: 'Executive Committee' })}
              title={t('hb-gov-exco-title', { defaultValue: 'Ten officers.' })}
            />
            <div className="book-scroll">
              <table className="book book--dark" data-ink="">
                <thead>
                  <tr>
                    <th scope="col">{t('hb-gov-col-name', { defaultValue: 'Name' })}</th>
                    <th scope="col">{t('hb-gov-col-title', { defaultValue: 'Title' })}</th>
                    <th scope="col">{t('hb-gov-col-remit', { defaultValue: 'Remit' })}</th>
                  </tr>
                </thead>
                <tbody>
                  {officers.map((o) => (
                    <tr key={o.name}>
                      <th scope="row">{o.name}</th>
                      <td>{o.title}</td>
                      <td>{o.remit}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </FlythroughSection>

        <FlythroughSection
          label={t('hb-gov-heads-eyebrow', { defaultValue: 'The businesses' })}
          className="sala sala--marble"
        >
          <div className="wrap">
            <SectionHead
              eyebrow={t('hb-gov-heads-eyebrow', { defaultValue: 'The businesses' })}
              title={t('hb-gov-heads-title', { defaultValue: 'Six heads, each answering for one business.' })}
              lede={t('hb-gov-heads-lede', {
                defaultValue:
                  'The venture, consulting and private equity leaders are Managing Partners rather than Heads: those three businesses are partnerships, and the title says so.',
              })}
            />
            <div className="book-scroll">
              <table className="book" data-ink="">
                <thead>
                  <tr>
                    <th scope="col">{t('hb-gov-col-name', { defaultValue: 'Name' })}</th>
                    <th scope="col">{t('hb-gov-col-title', { defaultValue: 'Title' })}</th>
                    <th scope="col">{t('hb-gov-col-business', { defaultValue: 'Business' })}</th>
                  </tr>
                </thead>
                <tbody>
                  {heads.map((b) => (
                    <tr key={b.id}>
                      <th scope="row">{b.leader.name}</th>
                      <td>{b.leader.title}</td>
                      <td>
                        <CapLink to={`/rmh-capital/businesses/${b.id}`}>
                          {b.alias ? `${b.name} (${b.alias})` : b.name}
                        </CapLink>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            <p className="notice">
              {t('hb-gov-fiction', {
                defaultValue:
                  'These people are fiction, as RMH Capital is. No name is drawn from a living executive. Regional leadership is deliberately unfilled: the seat waits for a decision, not an improvisation.',
              })}
            </p>
          </div>
        </FlythroughSection>
      </Flythrough>

      <section className="sala sala--close">
        <div className="wrap close">
          <Medallion
            emblem="shield"
            className="close-medal"
            strike
            legend={t('hb-gov-legend', { defaultValue: 'FIDES · RATIO · PATIENTIA ·' })}
          />
          <h2 className="t-section">{t('hb-gov-close', { defaultValue: 'Questions for the firm’s governance?' })}</h2>
          <div className="actions">
            <Cta to="/rmh-capital/contact" search={{ type: 'General Inquiry' }}>
              {t('contact-us', { defaultValue: 'Contact us' })}
            </Cta>
            <Cta to="/rmh-capital/strategy" variant="line">
              {t('nav-strategy', { defaultValue: 'Strategy' })}
            </Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
