/**
 * RMH Capital — Our Firm. The mission on marble, the platform thesis in a
 * cartouche, then the firm's books: a pinned double-entry scene in which the
 * three structural connectors are entered line by line, the columns are summed
 * and the page is sealed. Then the six principles and the way to the people.
 */
import { useTranslation } from 'react-i18next';
import { Frame, Medallion, Rosette, roman } from './ornament';
import { AgenticBuild, ClipReveal } from '@/components/venture-fx';
import { Page } from './motion/Page';
import { useGsapScope } from './motion/useGsapScope';
import { PIN_QUERY } from './motion/prefers';
import { Cta, PageHero, Quote, SectionHead } from './shared';

function BalanceScene() {
  const { t } = useTranslation('c-rmh-capital');
  const rows = [
    {
      k: t('card1-title', { defaultValue: 'One client record' }),
      v: t('card1-body', {
        defaultValue:
          'A shared view of every relationship across all businesses, so the firm always sees the whole client — not one transaction at a time.',
      }),
      who: t('hb-firm-owner-record', { defaultValue: 'Yusuf Barakat, Chief Client Officer' }),
    },
    {
      k: t('card2-title', { defaultValue: 'One risk framework' }),
      v: t('card2-body', {
        defaultValue:
          'A unified approach to risk and compliance keeps exposures coherent and ethics walls intact as a client moves between advisory, markets, and lending.',
      }),
      who: t('hb-firm-owner-risk', { defaultValue: 'Hana Iwasaki, Chief Risk Officer' }),
    },
    {
      k: t('card3-title', { defaultValue: 'One incentive' }),
      v: t('card3-body', {
        defaultValue:
          'We reward collaboration over territory. Teams are measured on the value they create for the client across the platform, over the life of the relationship.',
      }),
      who: t('hb-firm-owner-incentive', { defaultValue: 'Farid Rahimi, Chief People Officer' }),
    },
  ];
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const root = ref.current;
    if (!root || reduced) return;
    const q = gsap.utils.selector(root);
    const rtl = getComputedStyle(root).direction === 'rtl';
    const mm = gsap.matchMedia();
    mm.add(PIN_QUERY, () => {
      const tl = gsap.timeline({
        defaults: { ease: 'none' },
        scrollTrigger: { trigger: root, start: 'top top', end: '+=160%', scrub: 0.6, pin: true, anticipatePin: 1 },
      });
      q('.bal-row').forEach((row, i) => {
        tl.fromTo(
          row,
          { clipPath: rtl ? 'inset(0 0 0 100%)' : 'inset(0 100% 0 0)' },
          { clipPath: 'inset(0 0% 0 0%)', duration: 1 },
          i * 0.9,
        );
      });
      tl.fromTo(
        q('.bal-sum-rule'),
        { scaleX: 0 },
        { scaleX: 1, duration: 0.6, transformOrigin: rtl ? 'right' : 'left' },
        '>',
      )
        .from(q('.bal-sum'), { autoAlpha: 0, y: 16, duration: 0.5 }, '>-0.1')
        .from(q('.bal-seal'), { scale: 2.2, rotation: -60, autoAlpha: 0, duration: 0.8, ease: 'back.out(1.6)' }, '>');
    });
    return () => mm.revert();
  });

  return (
    <section ref={ref} className="balance sala sala--porphyry" aria-labelledby="bal-title">
      <div className="wrap balance-inner">
        <SectionHead
          id="bal-title"
          eyebrow={t('hb-firm-books-eyebrow', { defaultValue: 'Venice, 1494: every entry has two sides' })}
          title={t('platform-heading', { defaultValue: 'How the platform compounds.' })}
          lede={t('platform-lede', {
            defaultValue:
              'Integration is engineered, not hoped for. Three structural connectors turn six businesses into one advantage.',
          })}
        />
        <Frame tone="marble" className="bal-book">
          <div className="bal-head" aria-hidden="true">
            <span>{t('hb-firm-dare', { defaultValue: 'Dare' })}</span>
            <span>{t('hb-firm-avere', { defaultValue: 'Avere' })}</span>
          </div>
          <ol className="bal-rows">
            {rows.map((r, i) => (
              <li className="bal-row" key={i}>
                <span className="bal-folio" aria-hidden="true">
                  {roman(i + 1)}
                </span>
                <span className="bal-k">{r.k}</span>
                <span className="bal-v">{r.v}</span>
                <span className="bal-who">{r.who}</span>
              </li>
            ))}
          </ol>
          <span className="bal-sum-rule" aria-hidden="true" />
          <p className="bal-sum">
            <span>{t('hb-firm-sum-l', { defaultValue: 'Six businesses' })}</span>
            <span className="bal-eq" aria-hidden="true">
              =
            </span>
            <span>{t('hb-firm-sum-r', { defaultValue: 'One relationship' })}</span>
          </p>
          <Medallion
            className="bal-seal"
            emblem="scales"
            legend={t('hb-firm-seal', { defaultValue: 'SALDO · BALANCED · SALDO · BALANCED ·' })}
          />
        </Frame>
      </div>
    </section>
  );
}

export default function FirmPage() {
  const { t } = useTranslation('c-rmh-capital');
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

  return (
    <Page className="firm">
      <PageHero
        eyebrow={t('nav-our-firm', { defaultValue: 'Our Firm' })}
        title={t('hero-heading-firm-page', { defaultValue: 'A firm built around the client, not the product.' })}
        lede={t('hero-lede-firm-page', {
          defaultValue:
            'RMH Capital is an integrated investment bank and financial platform. We bring advisory, capital, and intelligence to a single relationship — and we stay with our clients through every stage of their growth.',
        })}
      />

      <section className="sala sala--marble">
        <div className="wrap split">
          <SectionHead
            title={t('mission-heading', { defaultValue: 'Serve a client across the full arc of their journey.' })}
          />
          <div className="prose prose--initial" data-rise="">
            <p>
              {t('mission-p1', {
                defaultValue:
                  "Most financial institutions are organized as a federation of product lines, each optimizing for its own mandate. The result is a client experience that fragments at exactly the moments that matter most — a financing that doesn't talk to an acquisition, advice that ends where capital begins.",
              })}
            </p>
            <p>
              {t('mission-p2', {
                defaultValue:
                  'We built RMH Capital the other way around. One platform follows a company from its first venture round to large-cap M&A, from a revolving credit line to a public listing and beyond. Every interaction deepens what we know, and lowers the cost of serving the next need.',
              })}
            </p>
            <p>
              {t('mission-p3', {
                defaultValue:
                  'Our mission is simple to state and demanding to live: be the firm a client can rely on at every stage, and earn that trust through judgment, discretion, and results.',
              })}
            </p>
          </div>
        </div>
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap">
          {/* Effect 8: the pull-quote opens through a clip-path wipe from the inline start, never a fade. */}
          <ClipReveal shape="wipe" zoom={1} className="cap-clip">
            <Quote
              text={`${t('durable-advantage', { defaultValue: 'Durable advantage' })} ${t('pullquote-body', {
                defaultValue:
                  'belongs to the firm that serves a client across the full arc of their journey — not the firm that sells one product and walks away.',
              })}`}
              by={t('firm-pullquote-attrib', { defaultValue: 'The RMH Capital platform thesis' })}
            />
          </ClipReveal>
        </div>
      </section>

      <BalanceScene />

      <section className="sala sala--marble">
        <div className="wrap">
          {/* Effect 10: a swarm of labelled cursors flies in and assembles the principles, piece by piece. */}
          <AgenticBuild
            className="cap-build"
            agents={[
              { name: t('fx-agent-clerk', { defaultValue: 'Clerk' }), color: '#8a1c33' },
              { name: t('fx-agent-engraver', { defaultValue: 'Engraver' }), color: '#1f3a6b' },
              { name: t('fx-agent-auditor', { defaultValue: 'Auditor' }), color: '#7a561a' },
            ]}
          >
            <div data-fx-build="">
              <SectionHead title={t('values-heading', { defaultValue: 'The principles behind every decision.' })} />
            </div>
            <ol className="cartouches">
              {values.map((v, i) => (
                <li key={i} className="cartouche" data-fx-build="">
                  <Rosette className="cartouche-rosette" />
                  <span className="cartouche-num" aria-hidden="true">
                    {roman(i + 1)}
                  </span>
                  <h3 className="t-heading">{v.title}</h3>
                  <p>{v.body}</p>
                </li>
              ))}
            </ol>
          </AgenticBuild>
        </div>
      </section>

      <section className="sala sala--porphyry">
        <div className="wrap split">
          <SectionHead
            eyebrow={t('hb-firm-people-eyebrow', { defaultValue: 'The people' })}
            title={t('hb-firm-people-title', {
              defaultValue: 'Decisions close to the client. Accountability across the firm.',
            })}
          />
          <div className="prose" data-rise="">
            <p>
              {t('hb-firm-people-p1', {
                defaultValue:
                  'Ten officers sit on the Executive Committee, chaired by Adaeze Okpara. Six business heads run the businesses with full ownership of their results, inside firm-wide risk and financial controls. Risk, Legal and Compliance answer to the Chief Executive and directly to the Board, and no business head can overrule them.',
              })}
            </p>
            <div className="actions">
              <Cta to="/rmh-capital/governance">
                {t('hb-firm-people-cta', { defaultValue: 'Governance and leadership' })}
              </Cta>
              <Cta to="/rmh-capital/history" variant="line">
                {t('hb-firm-history-cta', { defaultValue: 'Our history' })}
              </Cta>
            </div>
          </div>
        </div>
      </section>

      <section className="sala sala--close">
        <div className="wrap close">
          <h2 className="t-section">
            {t('cta-heading-firm-page', { defaultValue: 'Bring the whole firm to your next decision.' })}
          </h2>
          <p className="t-lede">
            {t('cta-body-firm-page', {
              defaultValue:
                "Whether you're raising your first round or weighing a transformative acquisition, our teams are ready to help.",
            })}
          </p>
          <div className="actions">
            <Cta to="/rmh-capital/contact">{t('cta-link', { defaultValue: 'Contact RMH Capital' })}</Cta>
          </div>
        </div>
      </section>
    </Page>
  );
}
