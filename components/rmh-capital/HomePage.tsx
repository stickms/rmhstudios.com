/**
 * RMH Capital, the first page. x is the company arc: the first cheque on the left, the last sale on the right.
 *
 * 1. The lead. On a wide screen the headline is one line of expanded type in the colour-shifting ink, running for
 *    several screens; the firm's statement, the two ways in and four figures sit beneath it, spaced along the same
 *    stretch. On a narrow screen the headline wraps on its own screen and the rest follow it as columns.
 * 2. The arc: the six businesses in stage order, one station per panel, one line rising through all six.
 * 3. The transactions as slips, smallest to largest, so the figures widen as they grow.
 * 4. The latest four letters and insights. 5. How the firm is run. 6. Careers. Then the footer.
 *
 * Server HTML is the whole page, finished and readable. The only script motion is the headline's words rising
 * once on load (wide screens, motion allowed); everything else is scroll-driven CSS (styles/motion.css).
 */
import { Fragment, useEffect, useRef } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { DEAL_IDS, getDeal } from './content/deals';
import { DEAL_AMOUNT_USD } from './content/amounts';
import { INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';
import { gsap } from './tape/gsap';
import { Panel } from './tape/Panel';
import { Tape } from './tape/Tape';
import { WIDE_QUERY, matches, prefersReducedMotion, session } from './tape/prefers';
import { ArcSegment } from './ui/ArcSegment';
import { CapLink } from './ui/CapLink';
import { Column, Columns } from './ui/Columns';
import { Cta, CtaArrow } from './ui/Cta';
import { Figure } from './ui/Figure';
import { Prose } from './ui/Prose';
import { SatireNotice } from './ui/SatireNotice';
import { Ticket } from './ui/Ticket';

/** The order a company usually meets the businesses: first cheque to last sale. */
const STAGES: BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

/** The headline's words rise out of their line, once, when the page first appears. */
function useRise() {
  const ref = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    const h1 = ref.current;
    if (!h1 || prefersReducedMotion() || !matches(WIDE_QUERY) || document.visibilityState !== 'visible') return;
    // On a first load only while the server's headline has barely been seen; always on an in-site arrival.
    if (!session.live && performance.now() > 2000) return;
    const words = h1.querySelectorAll<HTMLElement>('.rc-word > span');
    h1.classList.add('is-rising');
    const tween = gsap.from(words, {
      yPercent: 108,
      duration: 0.9,
      ease: 'power4.out',
      stagger: 0.06,
      clearProps: 'transform',
      onComplete: () => h1.classList.remove('is-rising'),
    });
    return () => {
      tween.kill();
      gsap.set(words, { clearProps: 'transform' });
      h1.classList.remove('is-rising');
    };
  }, []);
  return ref;
}

export default function HomePage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const businesses = STAGES.map((id) => getBusiness(t, id));
  const deals = DEAL_IDS.map((id) => getDeal(t, id)).sort((a, b) => DEAL_AMOUNT_USD[a.id] - DEAL_AMOUNT_USD[b.id]);
  const latest = INSIGHT_SLUGS.map((s) => getInsight(t, s))
    .sort((a, b) => b.iso.localeCompare(a.iso))
    .slice(0, 4);
  const h1 = useRise();

  const heading = t('hero-heading', { defaultValue: 'Capital, advisory, and intelligence across the full company arc' });
  const words = heading.split(' ');
  const last = businesses.length - 1;
  const stationName = (x: number) => businesses[Math.min(last, Math.max(0, Math.floor(x + 1e-6)))]!.name;

  const firmLinks = [
    {
      to: '/rmh-capital/strategy' as const,
      title: t('nav-strategy', { defaultValue: 'Strategy' }),
      line: t('hb-home-door-strategy', { defaultValue: 'Five theses we hold, and what each one commits us to.' }),
    },
    {
      to: '/rmh-capital/history' as const,
      title: t('nav-history', { defaultValue: 'History' }),
      line: t('hb-home-door-history', {
        defaultValue: 'From the Medici branches to one ledger: the idea, and our part of it.',
      }),
    },
    {
      to: '/rmh-capital/governance' as const,
      title: t('nav-governance', { defaultValue: 'Governance' }),
      line: t('hb-home-door-governance', { defaultValue: 'Who decides, who can say no, and who they answer to.' }),
    },
  ];

  return (
    <Tape axis={{ label: axes.home, readout: stationName }}>
      <Panel
        size="lead"
        className="rc-home-lead"
        labelledBy="rc-home-title"
        tick={t('ax-home-tick-lead', { defaultValue: 'Overview' })}
      >
        <h1 ref={h1} id="rc-home-title" className="rc-t-mega rc-shift rc-home-h1">
          {words.map((w, i) => (
            <Fragment key={i}>
              <span className="rc-word">
                <span>{w}</span>
              </span>
              {i < words.length - 1 ? ' ' : null}
            </Fragment>
          ))}
        </h1>
        <div className="rc-home-under">
          <div className="rc-home-statement">
            <h2 className="rc-t-title">
              {t('firm-heading', { defaultValue: 'One firm, organized around the client — not the product.' })}
            </h2>
            <div className="rc-actions">
              <Cta to="/rmh-capital/firm">{t('hero-cta-firm', { defaultValue: 'Explore our firm' })}</Cta>
              <Cta to="/rmh-capital/deals" variant="line">
                {t('home-hero-cta-deals', { defaultValue: 'Recent transactions' })}
              </Cta>
            </div>
          </div>
          <Prose className="rc-home-para">
            <p>
              {t('firm-p1', {
                defaultValue:
                  'Most financial institutions are built as a federation of product lines. RMH Capital is built the other way around: a single platform that follows a client through every stage of their growth, from the first venture round to large-cap M&A, from a revolving credit line to a public listing.',
              })}
            </p>
          </Prose>
          <Prose className="rc-home-para rc-home-para--short">
            <p>
              {t('home-hero-lede', {
                defaultValue:
                  'Investment banking, markets, corporate banking, venture, consulting and private equity. One platform for every stage a company moves through.',
              })}
            </p>
            <p>
              {t('firm-p2', {
                defaultValue:
                  'That structure lets us bring the whole firm to a single relationship — advisory, capital, and intelligence — with the judgment and discretion our clients expect.',
              })}
            </p>
          </Prose>
          <Columns as="ul" className="rc-home-figures">
            <Column as="li" size="narrow">
              <Figure
                value="6"
                amount={6}
                label={t('stat-1', { defaultValue: 'Integrated businesses under one platform' })}
              />
            </Column>
            <Column as="li" size="narrow">
              <Figure
                value="20+"
                amount={20}
                label={t('stat-3', { defaultValue: 'Markets served across the Americas, Europe, and Asia' })}
              />
            </Column>
            <Column as="li" size="narrow">
              <Figure
                value="$955"
                unit={t('tomb-unit-billion', { defaultValue: 'billion' })}
                amount={955e9}
                shift
                label={t('home-fig-nvidiamd', { defaultValue: 'AMD and Nvidia, combined to form NvidiAMD' })}
              />
            </Column>
            <Column as="li" size="narrow">
              <Figure
                value="$35"
                unit={t('tomb-unit-million', { defaultValue: 'million' })}
                amount={35e6}
                label={t('home-fig-acquisition', {
                  defaultValue: "Facility for Bain Capital's acquisition of Tibetan Buddhism",
                })}
              />
            </Column>
          </Columns>
        </div>
      </Panel>

      <Panel
        size="read"
        className="rc-home-arc-intro"
        labelledBy="rc-home-arc-title"
        tick={t('hb-home-arc-eyebrow', { defaultValue: 'The full company arc' })}
      >
        <h2 id="rc-home-arc-title" className="rc-t-display">
          {t('businesses-heading', { defaultValue: 'Six businesses. One continuous relationship.' })}
        </h2>
        <p className="rc-t-body rc-home-arc-lede">
          {t('businesses-lede', {
            defaultValue:
              'Each business is a leader in its discipline. Together, they let a client raise, grow, advise, transact, and own — without ever leaving the platform.',
          })}
        </p>
      </Panel>
      {businesses.map((b, i) => (
        <Panel
          key={b.id}
          size="col"
          className="rc-home-station rc-arc-host"
          labelledBy={`rc-home-st-${b.id}`}
          tick={b.motto}
          x={i}
        >
          <ArcSegment index={i} count={businesses.length} />
          <div className="rc-home-st-text">
            <h3
              id={`rc-home-st-${b.id}`}
              className="rc-t-title rc-home-st-name"
              style={{ viewTransitionName: `rc-biz-${b.id}` } as CSSProperties}
            >
              {b.name}
            </h3>
            {b.alias ? <p className="rc-t-small rc-home-st-alias">{b.alias}</p> : null}
            <p className="rc-t-small rc-home-st-short">{b.short}</p>
            <Cta to={`/rmh-capital/businesses/${b.id}`} variant="text">
              {t('hb-biz-enter', { defaultValue: 'Enter {{name}}', name: b.name })}
            </Cta>
          </div>
        </Panel>
      ))}

      <Panel className="rc-home-deals" labelledBy="rc-home-deals-title" tick={t('nav-deals', { defaultValue: 'Deals' })}>
        <div className="rc-home-row">
          <div className="rc-home-intro">
            <h2 id="rc-home-deals-title" className="rc-t-title">
              {t('home-deals-heading', { defaultValue: 'Recent transactions.' })}
            </h2>
            <p className="rc-t-body">
              {t('hb-home-deals-line', {
                defaultValue: 'Four announcements this autumn. One of them is a matter of karma.',
              })}
            </p>
            <Cta to="/rmh-capital/deals" variant="line">
              {t('ax-home-deals-cta', { defaultValue: 'See them to scale' })}
            </Cta>
            <SatireNotice />
          </div>
          <ul className="rc-home-tickets">
            {deals.map((d) => (
              <li key={d.id}>
                <Ticket deal={d} />
              </li>
            ))}
          </ul>
        </div>
      </Panel>

      <Panel
        tone="tint"
        className="rc-home-insights"
        labelledBy="rc-home-insights-title"
        tick={t('nav-insights', { defaultValue: 'Insights' })}
      >
        <div className="rc-home-row">
          <div className="rc-home-intro">
            <h2 id="rc-home-insights-title" className="rc-t-title">
              {t('insights-heading', { defaultValue: 'Intelligence from across the platform.' })}
            </h2>
            <p className="rc-t-body">
              {t('insights-lede-home-page', {
                defaultValue:
                  'Research and commentary from the teams advising on the deals, markets, and companies shaping the year ahead.',
              })}
            </p>
            <Cta to="/rmh-capital/insights" variant="line">
              {t('all-insights', { defaultValue: 'All insights' })}
            </Cta>
          </div>
          <Columns as="ol" className="rc-home-letters">
            {latest.map((a) => (
              <Column as="li" key={a.slug}>
                <p className="rc-home-letter-meta rc-t-axis">
                  <span>{categoryLabel(t, a.category)}</span>
                  <time dateTime={a.iso}>{a.date}</time>
                </p>
                <h3 className="rc-t-head">
                  <CapLink to={`/rmh-capital/insights/${a.slug}`} className="rc-home-letter-link">
                    {a.title}
                  </CapLink>
                </h3>
                <p className="rc-t-small rc-home-letter-dek">{a.dek}</p>
                <p className="rc-t-small rc-home-letter-by">{a.author.name}</p>
              </Column>
            ))}
          </Columns>
        </div>
      </Panel>

      <Panel
        className="rc-home-firm"
        labelledBy="rc-home-firm-title"
        tick={t('nav-the-firm', { defaultValue: 'The firm' })}
      >
        <div className="rc-home-row">
          <div className="rc-home-intro">
            <h2 id="rc-home-firm-title" className="rc-t-title">
              {t('ax-home-firm-title', { defaultValue: 'How the firm is run, in three pages.' })}
            </h2>
          </div>
          <Columns as="ul">
            {firmLinks.map((l) => (
              <Column as="li" key={l.to}>
                <CapLink to={l.to} className="rc-home-page-link">
                  <span className="rc-t-title rc-home-page-title">{l.title}</span>
                  <span className="rc-t-small rc-home-page-line">{l.line}</span>
                  <CtaArrow />
                </CapLink>
              </Column>
            ))}
          </Columns>
        </div>
      </Panel>

      <Panel className="rc-home-careers" labelledBy="rc-home-careers-title" tick={t('nav-careers', { defaultValue: 'Careers' })}>
        <h2 id="rc-home-careers-title" className="rc-t-display rc-home-careers-title">
          {t('careers-heading', { defaultValue: 'Build a career across the whole company arc.' })}
        </h2>
        <p className="rc-t-body rc-home-careers-desc">
          {t('careers-desc', {
            defaultValue:
              'From analyst programs to engineering and senior advisory roles, RMH Capital is a place to do the most interesting work in finance — and to grow with a platform built for the long term.',
          })}
        </p>
        <div className="rc-actions">
          <Cta to="/rmh-capital/careers">{t('careers-cta', { defaultValue: 'Explore careers' })}</Cta>
          <Cta to="/rmh-capital/contact" variant="line">
            {t('contact-us', { defaultValue: 'Contact us' })}
          </Cta>
        </div>
      </Panel>
    </Tape>
  );
}
