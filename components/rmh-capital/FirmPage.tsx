/**
 * RMH Capital, Our Firm. x is the order the firm is built in: what it is, why, how three connectors tie six
 * businesses together, the principles, the people.
 *
 * The one move: three connectors run through three panels as three parallel lines, each in its own ink (emerald,
 * teal, cobalt). Each panel drops a line from its own wire to its text and names its owner at the foot, so the owners
 * share one baseline. After the third panel the lines join: six businesses, one relationship.
 */
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Column, Columns } from './ui/Columns';
import { Cta, CtaArrow } from './ui/Cta';
import { Prose } from './ui/Prose';
import { Quote } from './ui/Quote';

export default function FirmPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const connectors = [
    {
      id: 'record',
      title: t('card1-title', { defaultValue: 'One client record' }),
      body: t('card1-body', {
        defaultValue:
          'A shared view of every relationship across all businesses, so the firm always sees the whole client — not one transaction at a time.',
      }),
      who: t('hb-firm-owner-record', { defaultValue: 'Yusuf Barakat, Chief Client Officer' }),
    },
    {
      id: 'risk',
      title: t('card2-title', { defaultValue: 'One risk framework' }),
      body: t('card2-body', {
        defaultValue:
          'A unified approach to risk and compliance keeps exposures coherent and ethics walls intact as a client moves between advisory, markets, and lending.',
      }),
      who: t('hb-firm-owner-risk', { defaultValue: 'Hana Iwasaki, Chief Risk Officer' }),
    },
    {
      id: 'incentive',
      title: t('card3-title', { defaultValue: 'One incentive' }),
      body: t('card3-body', {
        defaultValue:
          'We reward collaboration over territory. Teams are measured on the value they create for the client across the platform, over the life of the relationship.',
      }),
      who: t('hb-firm-owner-incentive', { defaultValue: 'Farid Rahimi, Chief People Officer' }),
    },
  ];

  const values = [
    {
      title: t('value-clients-first-title', { defaultValue: 'Clients first' }),
      body: t('value-clients-first-body', {
        defaultValue:
          "We measure ourselves on the total value of a relationship over its lifetime, not the revenue of a single transaction. The client's outcome leads.",
      }),
    },
    {
      title: t('value-risk-discipline-title', { defaultValue: 'Risk discipline' }),
      body: t('value-risk-discipline-body', {
        defaultValue:
          'A unified risk and compliance framework runs across every business. We protect the firm and our clients by understanding exposure before we take it.',
      }),
    },
    {
      title: t('value-intellectual-rigor-title', { defaultValue: 'Intellectual rigor' }),
      body: t('value-intellectual-rigor-body', {
        defaultValue:
          'We hire people who think for themselves and argue for the right answer. Strong opinions are welcome; sloppy reasoning is not.',
      }),
    },
    {
      title: t('value-integrity-title', { defaultValue: 'Integrity, without exception' }),
      body: t('value-integrity-body', {
        defaultValue:
          'Confidentiality and ethics walls are non-negotiable. Our reputation is the asset every business depends on.',
      }),
    },
    {
      title: t('value-one-firm-title', { defaultValue: 'One firm' }),
      body: t('value-one-firm-body', {
        defaultValue:
          'Bankers here are advisors first and product specialists second. We are rewarded for bringing the whole platform to a client, not for guarding territory.',
      }),
    },
    {
      title: t('value-long-term-title', { defaultValue: 'The long term' }),
      body: t('value-long-term-body', {
        defaultValue:
          'We build relationships, businesses, and careers to last. Short-term wins that compromise the franchise are not wins at all.',
      }),
    },
  ];
  const valuePairs = [values.slice(0, 2), values.slice(2, 4), values.slice(4, 6)];

  const onward = [
    {
      to: '/rmh-capital/governance' as const,
      title: t('hb-firm-people-cta', { defaultValue: 'Governance and leadership' }),
      line: t('hb-home-door-governance', { defaultValue: 'Who decides, who can say no, and who they answer to.' }),
    },
    {
      to: '/rmh-capital/history' as const,
      title: t('hb-firm-history-cta', { defaultValue: 'Our history' }),
      line: t('hb-home-door-history', {
        defaultValue: 'From the Medici branches to one ledger: the idea, and our part of it.',
      }),
    },
    {
      to: '/rmh-capital/strategy' as const,
      title: t('nav-strategy', { defaultValue: 'Strategy' }),
      line: t('hb-home-door-strategy', { defaultValue: 'Five theses we hold, and what each one commits us to.' }),
    },
    {
      to: '/rmh-capital/careers' as const,
      title: t('nav-careers', { defaultValue: 'Careers' }),
      line: t('careers-heading', { defaultValue: 'Build a career across the whole company arc.' }),
    },
  ];

  return (
    <Tape axis={{ label: axes.firm }}>
      {/* 1. The lead */}
      <Panel
        size="lead"
        className="rc-firm-lead"
        labelledBy="rc-firm-title"
        tick={t('ax-firm-tick-lead', { defaultValue: 'Overview' })}
      >
        <h1 id="rc-firm-title" className="rc-t-display rc-shift rc-firm-h1">
          {t('hero-heading-firm-page', { defaultValue: 'A firm built around the client, not the product.' })}
        </h1>
        <p className="rc-t-body rc-firm-lede rc-firm-foot">
          {t('hero-lede-firm-page', {
            defaultValue:
              'RMH Capital is an integrated investment bank and financial platform. We bring advisory, capital, and intelligence to a single relationship — and we stay with our clients through every stage of their growth.',
          })}
        </p>
      </Panel>

      {/* 2. The mission */}
      <Panel
        size="read"
        className="rc-firm-mission"
        labelledBy="rc-firm-mission-title"
        tick={t('ax-firm-tick-mission', { defaultValue: 'Mission' })}
      >
        <h2 id="rc-firm-mission-title" className="rc-firm-big">
          {t('mission-heading', { defaultValue: 'Serve a client across the full arc of their journey.' })}
        </h2>
        <Prose className="rc-firm-foot">
          <p>
            {t('mission-p1', {
              defaultValue:
                "Most financial institutions are organized as a federation of product lines, each optimizing for its own mandate. The result is a client experience that fragments at exactly the moments that matter most — a financing that doesn't talk to an acquisition, advice that ends where capital begins.",
            })}
          </p>
        </Prose>
      </Panel>
      <Panel
        size="read"
        className="rc-firm-mission-2"
        label={t('ax-firm-mission-label', { defaultValue: 'Mission, continued' })}
      >
        <Prose>
          <p>
            {t('mission-p2', {
              defaultValue:
                'We built RMH Capital the other way around. One platform follows a company from its first venture round to large-cap M&A, from a revolving credit line to a public listing and beyond. Every interaction deepens what we know, and lowers the cost of serving the next need.',
            })}
          </p>
        </Prose>
        <Prose className="rc-firm-foot">
          <p>
            {t('mission-p3', {
              defaultValue:
                'Our mission is simple to state and demanding to live: be the firm a client can rely on at every stage, and earn that trust through judgment, discretion, and results.',
            })}
          </p>
        </Prose>
      </Panel>

      {/* 3. The thesis */}
      <Panel
        className="rc-firm-thesis"
        label={t('ax-firm-thesis-label', { defaultValue: 'The platform thesis' })}
        tick={t('ax-firm-tick-thesis', { defaultValue: 'The thesis' })}
      >
        <Quote
          text={`${t('durable-advantage', { defaultValue: 'Durable advantage' })} ${t('pullquote-body', {
            defaultValue:
              'belongs to the firm that serves a client across the full arc of their journey — not the firm that sells one product and walks away.',
          })}`}
          by={t('firm-pullquote-attrib', { defaultValue: 'The RMH Capital platform thesis' })}
        />
      </Panel>

      {/* 4. The platform: three connectors, three lines */}
      <Panel
        size="read"
        className="rc-firm-platform"
        labelledBy="rc-firm-platform-title"
        tick={t('ax-firm-tick-platform', { defaultValue: 'The platform' })}
      >
        <h2 id="rc-firm-platform-title" className="rc-firm-big">
          {t('platform-heading', { defaultValue: 'How the platform compounds.' })}
        </h2>
        <p className="rc-t-body rc-firm-plat-lede rc-firm-foot">
          {t('platform-lede', {
            defaultValue:
              'Integration is engineered, not hoped for. Three structural connectors turn six businesses into one advantage.',
          })}
        </p>
      </Panel>
      {connectors.map((c, i) => (
        <Panel
          key={c.id}
          className="rc-firm-wired rc-firm-conn-panel"
          labelledBy={`rc-firm-conn-${c.id}`}
          tick={c.title}
        >
          <span className="rc-firm-wires" aria-hidden="true">
            <i />
            <i />
            <i />
            <b className={`rc-firm-dot rc-firm-lane-${i}`} />
            <u className={`rc-firm-drop rc-firm-lane-${i}`} />
          </span>
          <div className="rc-firm-conn">
            <h3 id={`rc-firm-conn-${c.id}`} className="rc-t-title">
              {c.title}
            </h3>
            <p className="rc-t-body rc-firm-conn-body">{c.body}</p>
            <p className="rc-t-small rc-firm-owner">{c.who}</p>
          </div>
        </Panel>
      ))}
      <Panel
        className="rc-firm-wired rc-firm-sum-panel"
        label={t('ax-firm-sum-label', { defaultValue: 'What the three connectors add up to' })}
        tick={t('hb-firm-sum-l', { defaultValue: 'Six businesses' })}
      >
        <span className="rc-firm-wires rc-firm-wires--join" aria-hidden="true">
          <i />
          <i />
          <i />
          <u className="rc-firm-joiner" />
        </span>
        <p className="rc-t-display rc-firm-sum">
          <span>{t('hb-firm-sum-l', { defaultValue: 'Six businesses' })}</span>
          <span className="rc-shift">{t('hb-firm-sum-r', { defaultValue: 'One relationship' })}</span>
        </p>
        <div className="rc-actions rc-firm-sum-actions">
          <Cta to="/rmh-capital/businesses" variant="line">
            {t('hb-bp-all', { defaultValue: 'All six businesses' })}
          </Cta>
        </div>
      </Panel>

      {/* 5. The principles */}
      <Panel
        className="rc-firm-values"
        labelledBy="rc-firm-values-title"
        tick={t('ax-firm-tick-principles', { defaultValue: 'Principles' })}
      >
        <div className="rc-firm-row">
          <h2 id="rc-firm-values-title" className="rc-firm-big rc-firm-valhead">
            {t('values-heading', { defaultValue: 'The principles behind every decision.' })}
          </h2>
          <Columns as="ul" className="rc-firm-vals rc-firm-vals--rule">
            {valuePairs[0]!.map((v) => (
              <Column as="li" key={v.title}>
                <h3 className="rc-t-head">{v.title}</h3>
                <p className="rc-t-body rc-firm-val-body">{v.body}</p>
              </Column>
            ))}
          </Columns>
        </div>
      </Panel>
      {valuePairs.slice(1).map((pair) => (
        <Panel key={pair[0]!.title} label={pair.map((v) => v.title).join(', ')} tick={pair[0]!.title}>
          <Columns as="ul" className="rc-firm-vals">
            {pair.map((v) => (
              <Column as="li" key={v.title}>
                <h3 className="rc-t-head">{v.title}</h3>
                <p className="rc-t-body rc-firm-val-body">{v.body}</p>
              </Column>
            ))}
          </Columns>
        </Panel>
      ))}

      {/* 6. The people */}
      <Panel
        size="read"
        className="rc-firm-people"
        labelledBy="rc-firm-people-title"
        tick={t('hb-firm-people-eyebrow', { defaultValue: 'The people' })}
      >
        <h2 id="rc-firm-people-title" className="rc-firm-big">
          {t('hb-firm-people-title', {
            defaultValue: 'Decisions close to the client. Accountability across the firm.',
          })}
        </h2>
        <Prose className="rc-firm-foot">
          <p>
            {t('hb-firm-people-p1', {
              defaultValue:
                'Ten officers sit on the Executive Committee, chaired by Adaeze Okpara. Six business heads run the businesses with full ownership of their results, inside firm-wide risk and financial controls. Risk, Legal and Compliance answer to the Chief Executive and directly to the Board, and no business head can overrule them.',
            })}
          </p>
        </Prose>
      </Panel>
      <Panel
        className="rc-firm-onward"
        label={t('ax-firm-onward-label', { defaultValue: 'Where to read next' })}
        tick={t('ax-firm-tick-onward', { defaultValue: 'Read on' })}
      >
        <Columns as="ul" className="rc-firm-links">
          {onward.map((l) => (
            <Column as="li" key={l.to}>
              <CapLink to={l.to} className="rc-firm-link">
                <span className="rc-t-title rc-firm-link-title">{l.title}</span>
                <span className="rc-t-small rc-firm-link-line">{l.line}</span>
                <CtaArrow />
              </CapLink>
            </Column>
          ))}
        </Columns>
      </Panel>

      {/* 7. Close */}
      <Panel
        tone="tint"
        className="rc-firm-close"
        labelledBy="rc-firm-close-title"
        tick={t('ax-firm-tick-close', { defaultValue: 'Contact' })}
      >
        <h2 id="rc-firm-close-title" className="rc-t-display rc-firm-close-title">
          {t('cta-heading-firm-page', { defaultValue: 'Bring the whole firm to your next decision.' })}
        </h2>
        <p className="rc-t-body rc-firm-close-body rc-firm-foot">
          {t('cta-body-firm-page', {
            defaultValue:
              "Whether you're raising your first round or weighing a transformative acquisition, our teams are ready to help.",
          })}
        </p>
        <div className="rc-actions">
          <Cta to="/rmh-capital/contact">{t('cta-link', { defaultValue: 'Contact RMH Capital' })}</Cta>
        </div>
      </Panel>
    </Tape>
  );
}
