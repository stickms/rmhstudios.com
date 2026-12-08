/**
 * The journey's firm chapter (Journey.tsx), at /rmh-capital/firm: how the firm is built. Four screens, each composed
 * on the content box's 12 columns.
 *
 * 1. The firm: the claim in ink and the mission as one paragraph, beside a picture of people at work.
 * 2. The platform: a pinned stack (tape/Stack.tsx, the working example to copy). Its heading, lede and one drawing
 *    stay put while the three connectors scroll up through the window: three wires in the three inks (emerald, teal,
 *    cobalt) that draw on as the stack arrives, the current connector's wire in full colour; at the last item the
 *    wires join into one, and one sentence says what that gives a client. The items themselves are text only.
 * 3. Our principles: the six on one screen, three by two.
 * 4. How the firm is run: one heading and one paragraph on how decisions are made, beside the journey's only
 *    links to Governance, History, Strategy, Careers and Insights, each once.
 *
 * It neither lists nor counts the businesses (the next chapter does) and has no contact call (Deals ends on it).
 * On a phone the first, third and fourth screens become two screens each; the stack scrolls down natively.
 */
import { useEffect, useRef } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from '../chrome/axes';
import { Ink } from '../ink/Ink';
import { Chapter } from '../tape/Chapter';
import { Panel } from '../tape/Panel';
import { Stack, StackItem } from '../tape/Stack';
import { CapLink } from '../ui/CapLink';
import type { CapStaticTo } from '../ui/CapLink';
import { Plate } from '../ui/Plate';

export function FirmChapter() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();

  const connectors = [
    {
      id: 'record',
      title: t('card1-title', { defaultValue: 'One client record' }),
      body: t('ax-firm-card1-body-whole', {
        defaultValue: 'A shared view of every relationship across the firm, so it sees the whole client.',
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
      body: t('ax-firm-card3-body-measured', {
        defaultValue:
          'Teams are measured on the value they create for the client across the platform, over the life of the relationship.',
      }),
      who: t('hb-firm-owner-incentive', { defaultValue: 'Farid Rahimi, Chief People Officer' }),
    },
  ];

  const values = [
    {
      id: 'clients',
      title: t('value-clients-first-title', { defaultValue: 'Clients first' }),
      body: t('ax-firm-value-clients-first-body', {
        defaultValue:
          "We measure ourselves on the client's outcome, not the revenue of a single transaction.",
      }),
    },
    {
      id: 'risk',
      title: t('value-risk-discipline-title', { defaultValue: 'Risk discipline' }),
      body: t('ax-firm-value-risk-discipline-body', {
        defaultValue:
          'We protect the firm and our clients by understanding exposure before we take it.',
      }),
    },
    {
      id: 'rigor',
      title: t('value-intellectual-rigor-title', { defaultValue: 'Intellectual rigor' }),
      body: t('ax-firm-value-rigor-body', {
        defaultValue: 'We hire people who think for themselves and argue for the right answer.',
      }),
    },
    {
      id: 'integrity',
      title: t('ax-firm-value-integrity', { defaultValue: 'Integrity' }),
      body: t('ax-firm-value-integrity-conf', {
        defaultValue: 'Confidentiality is non-negotiable.',
      }),
    },
    {
      id: 'one-firm',
      title: t('value-one-firm-title', { defaultValue: 'One firm' }),
      body: t('ax-firm-value-one-firm-body', {
        defaultValue:
          'Bankers here are advisors first and product specialists second.',
      }),
    },
    {
      id: 'long-term',
      title: t('value-long-term-title', { defaultValue: 'The long term' }),
      body: t('ax-firm-value-long-term-last', {
        defaultValue: 'We build relationships, businesses, and careers to last.',
      }),
    },
  ];

  const reading: { to: CapStaticTo; title: string }[] = [
    { to: '/rmh-capital/governance', title: t('nav-governance', { defaultValue: 'Governance' }) },
    { to: '/rmh-capital/history', title: t('nav-history', { defaultValue: 'History' }) },
    { to: '/rmh-capital/strategy', title: t('nav-strategy', { defaultValue: 'Strategy' }) },
    { to: '/rmh-capital/careers', title: t('nav-careers', { defaultValue: 'Careers' }) },
    { to: '/rmh-capital/insights', title: t('nav-insights', { defaultValue: 'Insights' }) },
  ];

  return (
    <Chapter
      id="firm"
      path="/rmh-capital/firm"
      label={t('nav-the-firm', { defaultValue: 'The firm' })}
      axis={{ label: axes.firm }}
      className="rc-firm"
    >
      {/* 1. The firm: the claim and the mission, beside a picture */}
      <Panel
        size="screen"
        className="rc-firm-lead"
        labelledBy="rc-firm-title"
        tick={t('ax-firm-tick-firm', { defaultValue: 'The firm' })}
      >
        <div className="rc-firm-grid">
          <div className="rc-firm-pic">
            <Plate
              name="gen-corporate-banking"
              sizes="(min-width: 820px) 46vw, 92vw"
              alt={t('ax-firm-plate-alt', {
                defaultValue:
                  'Bankers in suits meeting clients at desks and talking in small groups in an open office with glass partitions.',
              })}
            />
          </div>
          <div className="rc-firm-text">
            <Ink as="h2" id="rc-firm-title" className="rc-firm-big">
              {t('ax-firm-h-client', { defaultValue: 'A firm built around the client.' })}
            </Ink>
            <p className="rc-firm-para">
              {t('ax-firm-mission-seams', {
                defaultValue:
                  'Most financial institutions are a federation of product lines, each serving its own mandate, and the client feels the seams: a financing that does not talk to an acquisition, advice that ends where capital begins. We built RMH Capital the other way around.',
              })}
            </p>
          </div>
        </div>
      </Panel>

      {/* 2. The platform: one pinned stack. The heading and lede stay put while the three connectors and their join
          scroll up through the window; each connector rides its own wire, and the wires join at the last item. */}
      <Stack
        id="platform"
        className="rc-firm-platform"
        labelledBy="rc-firm-platform-title"
        tick={t('ax-firm-tick-platform', { defaultValue: 'The platform' })}
        aside={
          <>
            <Ink as="h2" id="rc-firm-platform-title" className="rc-firm-big">
              {t('ax-firm-platform-title', { defaultValue: 'The platform' })}
            </Ink>
            <p className="rc-firm-para rc-firm-plat-lede">
              {t('ax-firm-platform-lede-officers', {
                defaultValue:
                  'Three connectors run through every part of the firm, and each has an officer who answers for it.',
              })}
            </p>
            <PlatformWires />
          </>
        }
      >
        {connectors.map((c) => (
          <StackItem
            key={c.id}
            id={`connector-${c.id}`}
            tick={c.title}
            labelledBy={`rc-firm-conn-${c.id}`}
            className="rc-firm-conn-item"
          >
            <h3 id={`rc-firm-conn-${c.id}`} className="rc-firm-mid">
              {c.title}
            </h3>
            <p className="rc-firm-para rc-firm-conn-body">{c.body}</p>
            <p className="rc-t-small rc-firm-owner">{c.who}</p>
          </StackItem>
        ))}
        <StackItem
          id="connector-sum"
          tick={t('ax-firm-sum-tick', { defaultValue: 'The three together' })}
          className="rc-firm-sum-item"
        >
          <p className="rc-firm-mid rc-firm-sum">
            {t('ax-firm-sum-joined', {
              defaultValue:
                'Joined, the three let a client move from a loan to a listing to a sale without starting again. The firm already knows it, has already weighed the risk, and is paid to see it through.',
            })}
          </p>
        </StackItem>
      </Stack>

      {/* 3. Our principles: six on one screen */}
      <Panel
        size="screen"
        className="rc-firm-values"
        labelledBy="rc-firm-values-title"
        tick={t('ax-firm-tick-values', { defaultValue: 'Our principles' })}
      >
        <div className="rc-firm-vgrid">
          <Ink as="h2" id="rc-firm-values-title" className="rc-firm-big rc-firm-vhead">
            {t('ax-firm-values-title', { defaultValue: 'Our principles' })}
          </Ink>
          <ul className="rc-firm-vals">
            {values.map((v) => (
              <li key={v.id} className="rc-firm-val">
                <h3 className="rc-firm-mid">{v.title}</h3>
                <p className="rc-firm-para">{v.body}</p>
              </li>
            ))}
          </ul>
        </div>
      </Panel>

      {/* 4. People and further reading: the heading and how decisions are made on the left six columns, the five
          links on the right six, from one top line to one foot line */}
      <Panel
        size="screen"
        className="rc-firm-people"
        labelledBy="rc-firm-people-title"
        tick={t('ax-firm-tick-run', { defaultValue: 'How the firm is run' })}
      >
        <div className="rc-firm-grid rc-firm-pgrid">
          <div className="rc-firm-people-text">
            <Ink as="h2" id="rc-firm-people-title" className="rc-firm-big">
              {t('ax-firm-run-heading', { defaultValue: 'How the firm is run' })}
            </Ink>
            <p className="rc-firm-mid rc-firm-statement">
              {t('ax-firm-people-statement', {
                defaultValue:
                  'Ten officers sit on the Executive Committee, chaired by the Chief Executive, Adaeze Okpara. Each business head owns the results of a business, inside firm-wide risk and financial controls. Risk, Legal and Compliance answer to the Chief Executive and directly to the Board, and no business head can overrule them.',
              })}
            </p>
          </div>
          <nav className="rc-firm-reading" aria-labelledby="rc-firm-reading-title">
            <h3 id="rc-firm-reading-title" className="rc-firm-mid rc-firm-reading-title">
              {t('ax-firm-reading-title', { defaultValue: 'Further reading' })}
            </h3>
            <ul className="rc-firm-rows">
              {reading.map((l) => (
                <li key={l.to} className="rc-firm-row">
                  <CapLink to={l.to} className="rc-firm-link">
                    <span className="rc-firm-mid rc-firm-link-title">{l.title}</span>
                  </CapLink>
                </li>
              ))}
            </ul>
          </nav>
        </div>
      </Panel>
    </Chapter>
  );
}

/**
 * The platform's one drawing, in the stack's aside: three wires in the three inks (emerald, teal, cobalt), one per
 * connector. The three runs draw on, one after another, once half the drawing is on screen (`data-rc-on`, set here by
 * an IntersectionObserver on the drawing's box: the engine's `.rc-draw` clips the very element it observes, which
 * Chromium then never reports as visible). While the stack is pinned, the wire of the item on the reading line is in
 * full colour and the others recede, a bead on each wire rides the run (`--rc-sp`), and at the last item the three
 * bend into one line out (styles/firm.css). Without the script, natively, under reduced motion and under Still it is
 * the finished drawing: three wires, joined.
 */
function PlatformWires() {
  const ys = [48, 120, 192];
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof IntersectionObserver !== 'function') return;
    const io = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        el.setAttribute('data-rc-on', '');
        io.disconnect();
      },
      { threshold: 0.5 },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return (
    <div ref={ref} className="rc-firm-wires">
      <svg className="rc-firm-wires-svg" viewBox="0 0 640 240" preserveAspectRatio="xMinYMid meet" aria-hidden="true" focusable="false">
        {ys.map((y, i) => (
          <g key={y} className={`rc-firm-wire rc-firm-wire-${i}`}>
            <path className="rc-firm-wire-run" pathLength={1} d={`M0 ${y}H400`} />
            <path
              className="rc-firm-wire-join"
              pathLength={1}
              d={y === 120 ? 'M400 120H560' : `M400 ${y}C480 ${y} 480 120 560 120`}
            />
            <circle className="rc-firm-wire-bead" cx="0" cy={y} r="7" />
          </g>
        ))}
        <path className="rc-firm-wire-out" pathLength={1} d="M560 120H640" />
        <circle className="rc-firm-wire-node" cx="560" cy="120" r="8" />
      </svg>
    </div>
  );
}
