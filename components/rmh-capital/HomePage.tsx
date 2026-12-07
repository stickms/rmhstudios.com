/**
 * RMH Capital — the front hall of the Palazzo.
 *
 * The hero is a pinned scene: two porphyry doors part on load, a medallion is
 * struck, the headline rises out of its masks, and scrolling tips the coffered
 * vault overhead back into view. Then the thesis on marble, the six businesses
 * as an arcade you walk along (pinned, sideways), the figures, the
 * transactions as gilded tombstones, the latest letters, the three doors to
 * the firm (strategy, history, governance) and careers.
 *
 * Server HTML is the whole page, readable, with the doors open and nothing
 * hidden; motion is added on top and never under reduced motion.
 */
import { useTranslation } from 'react-i18next';
import { AcanthusRule, Coffers, Emblem, Frame, Medallion, roman } from './ornament';
import type { EmblemKind } from './ornament';
import { Genie, LiquidReveal, Tunnel } from '@/components/venture-fx';
import { Page } from './motion/Page';
import { Arcade } from './motion/Arcade';
import { useGsapScope } from './motion/useGsapScope';
import { PIN_QUERY } from './motion/prefers';
import { CapLink, Cta, Figures, SatireNotice, SectionHead, Tombstone } from './shared';
import { BUSINESS_IDS, getBusiness } from './content/businesses';
import { DEAL_IDS, getDeal } from './content/deals';
import { INSIGHT_SLUGS, categoryLabel, getInsight } from './content/insights';

function PalazzoHero() {
  const { t } = useTranslation('c-rmh-capital');
  const heading = t('hero-heading', {
    defaultValue: 'Capital, advisory, and intelligence across the full company arc',
  });
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    // The doors are a CSS animation that is already running in the server
    // HTML; the medal and the words are struck behind them as they part.
    // If the page hydrated late and the doors have already parted, skip the
    // intro rather than hide what the visitor is reading.
    const q = gsap.utils.selector(root);
    const door = root.parentElement?.querySelector('.ph-door');
    const elapsed = Number(door?.getAnimations?.()[0]?.currentTime ?? 0);
    if (elapsed < 900) {
      gsap
        .timeline({ defaults: { ease: 'power3.out' } })
        .from(q('.ph-medal'), { scale: 1.6, rotation: -50, autoAlpha: 0, duration: 1.4, ease: 'back.out(1.5)' }, 0.5)
        .from(q('.ph-word > span'), { yPercent: 115, duration: 1.1, stagger: 0.06, ease: 'power4.out' }, 0.7)
        .from(q('.ph-after'), { y: 22, autoAlpha: 0, duration: 0.9, stagger: 0.12 }, 1.2);
    }
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: { trigger: root, start: 'top top', end: '+=85%', scrub: 0.6, pin: true, anticipatePin: 1 },
      });
      tl.fromTo(q('.ph-ceiling'), { rotateX: 58 }, { rotateX: 18, yPercent: -6 }, 0)
        .to(q('.ph-medal'), { rotation: 140, scale: 0.72, yPercent: -24 }, 0)
        .to(q('.ph-copy'), { yPercent: -14, autoAlpha: 0.2 }, 0)
        .fromTo(q('.ph-col'), { yPercent: 0 }, { yPercent: 8 }, 0);
    });
    return () => mm.revert();
  });

  // The doors sit beside the pinned section, not in it: pinning wraps the
  // section in a spacer, and moving the doors would restart their animation.
  return (
    <div className="ph-hall">
      <section ref={ref} className="ph" aria-labelledby="ph-title">
        <div className="ph-vault" aria-hidden="true">
          <div className="ph-ceiling">
            <Coffers />
          </div>
        </div>
        <div className="ph-col ph-col--s" aria-hidden="true" />
        <div className="ph-col ph-col--e" aria-hidden="true" />
        <div className="ph-stage wrap">
          <Medallion
            className="ph-medal"
            emblem="hexagon"
            legend={t('hb-legend-default', { defaultValue: 'RMH · CAPITAL · PATIENTIA · MMXXVI' })}
          />
          <div className="ph-copy">
            <p className="ph-script ph-after script">{t('hb-home-script', { defaultValue: 'Anno MMXXVI' })}</p>
            <h1 className="t-display ph-title" id="ph-title">
              {heading.split(' ').map((w, i, arr) => (
                <span className="ph-word" key={i}>
                  <span>{w}</span>
                  {i < arr.length - 1 ? ' ' : null}
                </span>
              ))}
            </h1>
            <p className="t-lede ph-lede ph-after">
              {t('home-hero-lede', {
                defaultValue:
                  'Investment banking, markets, corporate banking, venture, consulting and private equity. One platform for every stage a company moves through.',
              })}
            </p>
            <div className="actions ph-after">
              <Cta to="/rmh-capital/firm">{t('hero-cta-firm', { defaultValue: 'Explore our firm' })}</Cta>
              <Cta to="/rmh-capital/deals" variant="line">
                {t('home-hero-cta-deals', { defaultValue: 'Recent transactions' })}
              </Cta>
            </div>
          </div>
        </div>
      </section>
      <div className="ph-doors" aria-hidden="true">
        <div className="ph-door ph-door--a">
          <Frame className="ph-door-panel">
            <span />
          </Frame>
        </div>
        <div className="ph-door ph-door--b">
          <Frame className="ph-door-panel">
            <span />
          </Frame>
        </div>
      </div>
    </div>
  );
}

const DOORS: {
  to: '/rmh-capital/strategy' | '/rmh-capital/history' | '/rmh-capital/governance';
  emblem: EmblemKind;
}[] = [
  { to: '/rmh-capital/strategy', emblem: 'dividers' },
  { to: '/rmh-capital/history', emblem: 'column' },
  { to: '/rmh-capital/governance', emblem: 'shield' },
];

export default function HomePage() {
  const { t } = useTranslation('c-rmh-capital');
  const businesses = BUSINESS_IDS.map((id) => getBusiness(t, id));
  const deals = DEAL_IDS.map((id) => getDeal(t, id));
  const latest = INSIGHT_SLUGS.map((s) => getInsight(t, s))
    .sort((a, b) => b.iso.localeCompare(a.iso))
    .slice(0, 4);
  const doorText = [
    {
      title: t('nav-strategy', { defaultValue: 'Strategy' }),
      line: t('hb-home-door-strategy', { defaultValue: 'Five theses we hold, and what each one commits us to.' }),
    },
    {
      title: t('nav-history', { defaultValue: 'History' }),
      line: t('hb-home-door-history', {
        defaultValue: 'From the Medici branches to one ledger: the idea, and our part of it.',
      }),
    },
    {
      title: t('nav-governance', { defaultValue: 'Governance' }),
      line: t('hb-home-door-governance', { defaultValue: 'Who decides, who can say no, and who they answer to.' }),
    },
  ];

  return (
    <Page className="home">
      <PalazzoHero />

      <section className="sala sala--marble">
        <div className="wrap thesis">
          <SectionHead
            eyebrow={t('hb-home-thesis-eyebrow', { defaultValue: 'The platform thesis' })}
            title={t('firm-heading', { defaultValue: 'One firm, organized around the client — not the product.' })}
          />
          <div className="prose prose--initial" data-rise="">
            <p>
              {t('firm-p1', {
                defaultValue:
                  'Most financial institutions are built as a federation of product lines. RMH Capital is built the other way around: a single platform that follows a client through every stage of their growth, from the first venture round to large-cap M&A, from a revolving credit line to a public listing.',
              })}
            </p>
            <p>
              {t('firm-p2', {
                defaultValue:
                  'That structure lets us bring the whole firm to a single relationship — advisory, capital, and intelligence — with the judgment and discretion our clients expect.',
              })}
            </p>
            <Cta to="/rmh-capital/firm" variant="line">
              {t('firm-cta', { defaultValue: 'Read about our firm' })}
            </Cta>
          </div>
        </div>
        {/* Effect 1: a decaying trail of liquid under the pointer wipes the marble away to the ledger beneath it. */}
        <div className="wrap">
          <LiquidReveal
            className="cap-liquid"
            base="/rmh-capital/marble.svg"
            reveal="/rmh-capital/ledger.svg"
            alt={t('fx-liquid-alt', {
              defaultValue: 'A slab of veined marble. Drawn across, it gives way to a gold-ruled double-entry ledger.',
            })}
            tint="#d9b25a"
            drift
          >
            <p className="cap-liquid-cap">
              {t('fx-liquid-cap', { defaultValue: 'Draw a hand across the marble. The ledger is underneath.' })}
            </p>
          </LiquidReveal>
        </div>
      </section>

      <section className="sala sala--porphyry arc-sala">
        <div className="wrap">
          <SectionHead
            eyebrow={t('hb-home-arc-eyebrow', { defaultValue: 'The full company arc' })}
            title={t('businesses-heading', { defaultValue: 'Six businesses. One continuous relationship.' })}
            lede={t('businesses-lede', {
              defaultValue:
                'Each business is a leader in its discipline. Together, they let a client raise, grow, advise, transact, and own — without ever leaving the platform.',
            })}
          />
        </div>
        <Arcade className="home-arcade" label={t('hb-home-arc-label', { defaultValue: 'The six businesses' })}>
          {businesses.map((b) => (
            <CapLink key={b.id} to={`/rmh-capital/businesses/${b.id}`} className="niche">
              <span className="niche-arch" aria-hidden="true">
                <Emblem kind={b.emblem} className="niche-emblem" />
              </span>
              <span className="niche-num">{roman(b.ordinal)}</span>
              <span className="niche-name">{b.name}</span>
              {b.alias ? <span className="niche-alias script">{b.alias}</span> : null}
              <span className="niche-motto">{b.motto}</span>
              <span className="niche-short">{b.short}</span>
            </CapLink>
          ))}
        </Arcade>
      </section>

      <section className="sala sala--ledger">
        <div className="wrap">
          <Figures
            figures={[
              { value: '6', label: t('stat-1', { defaultValue: 'Integrated businesses under one platform' }) },
              {
                value: '20+',
                label: t('stat-3', { defaultValue: 'Markets served across the Americas, Europe, and Asia' }),
              },
              {
                value: '$955',
                unit: t('tomb-unit-billion', { defaultValue: 'billion' }),
                label: t('home-fig-nvidiamd', { defaultValue: 'AMD and Nvidia, combined to form NvidiAMD' }),
              },
              {
                value: '$35',
                unit: t('tomb-unit-million', { defaultValue: 'million' }),
                label: t('home-fig-acquisition', {
                  defaultValue: "Facility for Bain Capital's acquisition of Tibetan Buddhism",
                }),
              },
            ]}
          />
        </div>
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap">
          <SectionHead
            eyebrow={t('hb-home-deals-eyebrow', { defaultValue: 'The deal book' })}
            title={t('home-deals-heading', { defaultValue: 'Recent transactions.' })}
            lede={t('hb-home-deals-line', {
              defaultValue: 'Four announcements this autumn. One of them is a matter of karma.',
            })}
          />
          {/* Effect 5: the four tombstones are poured in from a point below the fold, like a genie. */}
          <Genie className="cap-genie">
            <div className="tombs">
              {deals.map((d) => (
                <Tombstone key={d.id} deal={d} />
              ))}
            </div>
          </Genie>
          <div className="after">
            <Cta to="/rmh-capital/deals" variant="line">
              {t('home-deals-all', { defaultValue: 'All transactions' })}
            </Cta>
            <SatireNotice />
          </div>
        </div>
      </section>

      <section className="sala sala--marble">
        <div className="wrap">
          <SectionHead
            eyebrow={t('hb-home-letters-eyebrow', { defaultValue: 'Letters and insights' })}
            title={t('insights-heading', { defaultValue: 'Intelligence from across the platform.' })}
            lede={t('insights-lede-home-page', {
              defaultValue:
                'Research and commentary from the teams advising on the deals, markets, and companies shaping the year ahead.',
            })}
          />
          <ol className="folios" data-rise-group="">
            {latest.map((a) => (
              <li key={a.slug}>
                <CapLink to={`/rmh-capital/insights/${a.slug}`} className="folio">
                  <span className="folio-meta">
                    {categoryLabel(t, a.category)} <span aria-hidden="true">·</span>{' '}
                    <time dateTime={a.iso}>{a.date}</time>
                  </span>
                  <span className="folio-title">{a.title}</span>
                  <span className="folio-dek">{a.dek}</span>
                </CapLink>
              </li>
            ))}
          </ol>
          <div className="after">
            <Cta to="/rmh-capital/insights" variant="line">
              {t('all-insights', { defaultValue: 'All insights' })}
            </Cta>
          </div>
        </div>
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap">
          <SectionHead
            eyebrow={t('hb-home-doors-eyebrow', { defaultValue: 'Inside the Palazzo' })}
            title={t('hb-home-doors-title', { defaultValue: 'Three doors to the firm.' })}
          />
          <div className="doors" data-rise-group="">
            {DOORS.map((d, i) => (
              <CapLink key={d.to} to={d.to} className="door">
                <span className="door-arch" aria-hidden="true">
                  <Emblem kind={d.emblem} className="door-emblem" />
                </span>
                <span className="door-title">{doorText[i]!.title}</span>
                <span className="door-line">{doorText[i]!.line}</span>
              </CapLink>
            ))}
          </div>
        </div>
      </section>

      {/* Effect 7: the foot of the hall pulls you down a tunnel of gilt streaks that resolves into the close. */}
      <Tunnel colors={['#4a1a26', '#d9b25a', '#f6e3a1']} background="#1a0a10" className="cap-tunnel">
        <section className="sala sala--close">
          <div className="wrap close">
            <AcanthusRule />
            <h2 className="t-section">
              {t('careers-heading', { defaultValue: 'Build a career across the whole company arc.' })}
            </h2>
            <p className="t-lede">
              {t('careers-desc', {
                defaultValue:
                  'From analyst programs to engineering and senior advisory roles, RMH Capital is a place to do the most interesting work in finance — and to grow with a platform built for the long term.',
              })}
            </p>
            <div className="actions">
              <Cta to="/rmh-capital/careers">{t('careers-cta', { defaultValue: 'Explore careers' })}</Cta>
              <Cta to="/rmh-capital/contact" variant="line">
                {t('contact-us', { defaultValue: 'Contact us' })}
              </Cta>
            </div>
          </div>
        </section>
      </Tunnel>
    </Page>
  );
}
