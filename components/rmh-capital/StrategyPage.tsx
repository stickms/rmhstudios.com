/**
 * RMH Capital, Strategy. Four screens and the end panel:
 *
 * 1. The lead: the page's name in ink with what the page holds beside it, and the claim across the foot.
 * 2. Our five theses: one stack of cards, one card at a time. The aside names the stack and shows the title of the thesis on the reading
 *    line in ink, with the numbered index; each card in the column pairs the claim with what it commits the firm to,
 *    and its deep lower half says what would prove the thesis wrong. Where the stack is not pinned (touch, phones,
 *    short screens, before the script runs) each card carries its own title.
 * 3. How the firm's capital is allocated: a treemap, every block's area to scale, sized to its half of the screen,
 *    with the same figures as a table beside it. Its blocks grow in, largest first, as the panel arrives.
 * 4. What we will not do: the list, and what to read next beside it.
 */
import { useEffect, useRef } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { businessName } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Stack, StackItem } from './tape/Stack';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import type { CapTo } from './ui/CapLink';
import { arcColor } from './ui/arc-math';

/** Share of the firm's own equity capital allocated to each business, end of 2026 (sums to 100). Largest first. */
export const ALLOCATION: { id: BusinessId; pct: number }[] = [
  { id: 'corporate-banking', pct: 34 },
  { id: 'private-equity', pct: 28 },
  { id: 'markets', pct: 22 },
  { id: 'investment-banking', pct: 8 },
  { id: 'venture-capital', pct: 6 },
  { id: 'management-consulting', pct: 2 },
];

/** A block of the treemap, in percent of the map's width (x, w) and height (y, h). */
export interface Block {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * A squarified treemap (Bruls, Huizing and van Wijk) of `values`, largest first, in a box `width` by `height`.
 * Returns each value's block in percent of the box, so the map can be drawn at any size: stretching a box along one
 * axis scales every block's area by the same factor, so the areas stay to scale.
 */
export function treemap(values: number[], width: number, height: number): Block[] {
  const total = values.reduce((s, v) => s + v, 0);
  const out: Block[] = [];
  let x = 0;
  let y = 0;
  let w = width;
  let h = height;
  // Areas in the box's own units.
  const areas = values.map((v) => (v / total) * width * height);
  const worst = (row: number[], side: number) => {
    const s = row.reduce((a, b) => a + b, 0);
    const max = Math.max(...row);
    const min = Math.min(...row);
    return Math.max((side * side * max) / (s * s), (s * s) / (side * side * min));
  };
  const place = (row: number[]) => {
    const s = row.reduce((a, b) => a + b, 0);
    if (w >= h) {
      // A column along the left of what is left.
      const cw = s / h;
      let cy = y;
      for (const a of row) {
        const ch = a / cw;
        out.push({ x, y: cy, w: cw, h: ch });
        cy += ch;
      }
      x += cw;
      w -= cw;
    } else {
      // A row along the top.
      const rh = s / w;
      let cx = x;
      for (const a of row) {
        const rw = a / rh;
        out.push({ x: cx, y, w: rw, h: rh });
        cx += rw;
      }
      y += rh;
      h -= rh;
    }
  };
  let row: number[] = [];
  for (const a of areas) {
    const side = Math.min(w, h);
    if (row.length === 0 || worst([...row, a], side) <= worst(row, side)) {
      row.push(a);
    } else {
      place(row);
      row = [a];
    }
  }
  if (row.length) place(row);
  const pct = (n: number, of: number) => Math.round((n / of) * 10000) / 100;
  return out.map((b) => ({ x: pct(b.x, width), y: pct(b.y, height), w: pct(b.w, width), h: pct(b.h, height) }));
}

/** The map's proportions on a wide screen (its half of the content box); a phone stretches it, areas still to scale. */
const MAP_W = 7;
const MAP_H = 6;

/**
 * Marks an element `data-rc-on` once half of it is on screen, so its drawing plays once as it arrives
 * (styles/strategy.css). Its own observer: the engine's `.rc-draw` clips the element it observes.
 */
function useArrival<T extends Element>() {
  const ref = useRef<T>(null);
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
  return ref;
}

export default function StrategyPage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const theses = [
    {
      id: 'thesis-relationship',
      tick: t('ax-strategy-tick-1', { defaultValue: 'The client' }),
      title: t('hb-st-1-title', { defaultValue: 'The client outlives the transaction.' }),
      claim: t('hb-st-1-claim', {
        defaultValue:
          'A company will need advice, credit, markets and capital many times over its life. The firm that is present for all of it learns more and serves each need at lower cost than six specialists who each meet the client once.',
      }),
      commits: t('hb-st-1-commits', {
        defaultValue:
          'Paying people on the relationship across all six businesses; declining mandates that would damage it.',
      }),
      wrong: t('hb-st-1-wrong', {
        defaultValue:
          'If clients keep choosing a specialist for each product even where we are as good, the premium for one relationship is smaller than we think.',
      }),
    },
    {
      id: 'thesis-walls',
      tick: t('ax-strategy-tick-2', { defaultValue: 'The walls' }),
      title: t('hb-st-2-title', { defaultValue: 'Walls belong in the ledger, not the corridor.' }),
      claim: t('hb-st-2-claim', {
        defaultValue:
          'Integration used to mean everyone knowing everything, which is why regulators distrusted it. A shared client record that enforces ethics walls itself lets six businesses see one client without seeing what they must not.',
      }),
      commits: t('hb-st-2-commits', {
        defaultValue:
          'One client record for the whole firm, owned by the Chief Client Officer and audited by Compliance.',
      }),
      wrong: t('hb-st-2-wrong', {
        defaultValue:
          'A single breach of a wall through the record would show that software alone does not hold. We would rebuild the separation by hand.',
      }),
    },
    {
      id: 'thesis-patience',
      tick: t('ax-strategy-tick-3', { defaultValue: 'Patience' }),
      title: t('hb-st-3-title', { defaultValue: 'Patience is a property of the balance sheet.' }),
      claim: t('hb-st-3-claim', {
        defaultValue:
          'Investors who can wait are paid for waiting. Whether a firm can wait is decided by how it is funded, long before it is decided by anyone’s judgement.',
      }),
      commits: t('hb-st-3-commits', {
        defaultValue:
          'Funding matched to the term of our lending, long-dated private equity funds, and more liquidity than the rules require.',
      }),
      wrong: t('hb-st-3-wrong', {
        defaultValue:
          'If long funding costs more than patience earns, we would be paying to wait. We check that sum every quarter.',
      }),
    },
    {
      id: 'thesis-middle',
      tick: t('ax-strategy-tick-4', { defaultValue: 'The middle' }),
      title: t('hb-st-4-title', { defaultValue: 'The overlooked middle is the best-served opportunity.' }),
      claim: t('hb-st-4-claim', {
        defaultValue:
          'Institutions and companies just below the largest banks’ threshold are served last by everyone. Served first, they are loyal, and they sit next to the clients the rest of the firm banks.',
      }),
      commits: t('hb-st-4-commits', {
        defaultValue:
          'RMH Street built for managers of one to twenty billion; Corporate Banking built for companies on their first facility.',
      }),
      wrong: t('hb-st-4-wrong', {
        defaultValue:
          'If the largest banks automate their way down-market, the middle stops being overlooked. We would compete on judgement alone.',
      }),
    },
    {
      id: 'thesis-own',
      tick: t('ax-strategy-tick-5', { defaultValue: 'Ownership' }),
      title: t('hb-st-5-title', { defaultValue: 'Own what you know, and nothing you advise on.' }),
      claim: t('hb-st-5-claim', {
        defaultValue:
          'A decade of banking a company is the best due diligence there is. Owning alongside the companies we know closes the arc, provided ownership never touches a mandate.',
      }),
      commits: t('hb-st-5-commits', {
        defaultValue:
          'RMHstone invests where the firm has history, never buys what another RMH business is selling, and takes a second fairness opinion on any sale.',
      }),
      wrong: t('hb-st-5-wrong', {
        defaultValue:
          'If the conflicts committee ever has to choose between a client and RMHstone, the rule has failed. It has not had to yet.',
      }),
    },
  ];
  const nots = [
    t('hb-st-not-1', {
      defaultValue:
        'Trade for our own account. The Volcker Rule forbids it to the bank; we forbid it to the whole firm.',
    }),
    t('hb-st-not-2', {
      defaultValue: 'Set cross-selling targets, or pay anyone for introducing one business to another.',
    }),
    t('hb-st-not-3', { defaultValue: 'Write rights to future mandates into a founder’s terms.' }),
    t('hb-st-not-4', { defaultValue: 'Publish forecasts of markets, rates or returns.' }),
    t('hb-st-not-5', { defaultValue: 'Open a seventh business before the six are one firm.' }),
  ];
  const reads: { to: CapTo; title: string; line: string }[] = [
    {
      to: '/rmh-capital/insights/letter-to-partners-2026',
      title: t('hb-st-close-letter', { defaultValue: 'The 2026 letter' }),
      line: t('ax-strategy-read-letter', { defaultValue: 'How the five theses held up this year, in numbers.' }),
    },
    {
      to: '/rmh-capital/governance',
      title: t('nav-governance', { defaultValue: 'Governance' }),
      line: t('ax-strategy-read-governance', {
        defaultValue: 'Who decides, and the committees that keep these rules.',
      }),
    },
    {
      to: '/rmh-capital/history',
      title: t('nav-history', { defaultValue: 'History' }),
      line: t('ax-strategy-read-history', {
        defaultValue: 'Six centuries of the argument over one house for every need.',
      }),
    },
  ];
  const commitsLabel = t('hb-st-commits', { defaultValue: 'It commits us to' });
  const wrongLabel = t('hb-st-wrong', { defaultValue: 'It would be wrong if' });
  const blocks = treemap(
    ALLOCATION.map((a) => a.pct),
    MAP_W,
    MAP_H,
  );
  const inkOf = (i: number) => arcColor(i, ALLOCATION.length - 1);
  const mapRef = useArrival<HTMLOListElement>();

  return (
    <Tape axis={{ label: axes.strategy }} className="rc-st">
      {/* 1. The lead */}
      <Panel
        size="screen"
        className="rc-st-lead"
        labelledBy="rc-st-title"
        tick={t('ax-strategy-tick-lead', { defaultValue: 'Overview' })}
      >
        <div className="rc-st-lead-top">
          <Ink as="h1" id="rc-st-title" className="rc-t-mega rc-st-h1">
            {t('ax-strategy-title', { defaultValue: 'Strategy' })}
          </Ink>
          <p className="rc-st-lead-body">
            {t('ax-strategy-lede-body', {
              defaultValue:
                'These are the five beliefs the firm is built on, what each one commits us to, and the evidence that would change our minds. After them: how the firm’s own capital is allocated across the six businesses, and what we will not do.',
            })}
          </p>
        </div>
        <p className="rc-t-display rc-st-lead-claim rc-end">
          {t('ax-strategy-lede-claim', { defaultValue: 'A strategy that cannot be wrong is not a strategy.' })}
        </p>
      </Panel>

      {/* 2. Our five theses */}
      <Stack
        id="theses"
        variant="cards"
        className="rc-st-theses"
        labelledBy="rc-st-theses-h"
        tick={t('ax-strategy-tick-theses', { defaultValue: 'Our five theses' })}
        axis={t('ax-strategy-axis-theses', { defaultValue: 'Theses' })}
        aside={
          <>
            <h2 id="rc-st-theses-h" className="rc-t-title">
              {t('ax-strategy-theses-title', { defaultValue: 'Our five theses' })}
            </h2>
            <div className="rc-st-now" aria-hidden="true">
              {theses.map((th) => (
                <Ink key={th.id} as="p" className="rc-st-now-t">
                  {th.title}
                </Ink>
              ))}
            </div>
          </>
        }
      >
        {theses.map((th) => (
          <StackItem key={th.id} id={th.id} tick={th.tick} labelledBy={`${th.id}-h`} className="rc-st-card">
            <div className="rc-st-card-top">
              <h3 id={`${th.id}-h`} className="rc-t-title rc-st-card-h">
                {th.title}
              </h3>
              <p className="rc-t-body rc-st-claim">{th.claim}</p>
              <dl className="rc-st-commits">
                <dt className="rc-t-small">{commitsLabel}</dt>
                <dd className="rc-t-body">{th.commits}</dd>
              </dl>
            </div>
            <dl className="rc-st-wrong rc-tone-deep">
              <dt className="rc-t-small">{wrongLabel}</dt>
              <dd className="rc-st-wrong-dd">{th.wrong}</dd>
            </dl>
          </StackItem>
        ))}
      </Stack>

      {/* 3. How the firm's capital is allocated: the treemap and the table, one screen */}
      <Panel
        id="capital"
        size="screen"
        className="rc-st-alloc"
        labelledBy="rc-st-alloc-h"
        tick={t('ax-strategy-tick-capital', { defaultValue: 'Capital allocation' })}
      >
        <div className="rc-st-grid">
          <div className="rc-st-alloc-text">
            <h2 id="rc-st-alloc-h" className="rc-t-title">
              {t('ax-strategy-alloc-title', { defaultValue: 'How the firm’s capital is allocated' })}
            </h2>
            <p className="rc-t-body rc-st-alloc-lede">
              {t('hb-st-alloc-lede', {
                defaultValue:
                  'Each business holds capital for its own risk. The lending and owning businesses take the most because they take the longest risks; advice takes almost none.',
              })}
            </p>
            <table className="rc-st-table">
              <caption className="rc-visually-hidden">
                {t('hb-st-alloc-caption', { defaultValue: 'Share of equity capital by business, end of 2026' })}
              </caption>
              <thead>
                <tr>
                  <th scope="col" className="rc-t-small">
                    {t('hb-st-alloc-col-biz', { defaultValue: 'Business' })}
                  </th>
                  <th scope="col" className="rc-t-small rc-num">
                    {t('ax-strategy-alloc-col-share', { defaultValue: 'Share of equity, end of 2026' })}
                  </th>
                </tr>
              </thead>
              <tbody>
                {ALLOCATION.map((a, i) => (
                  <tr key={a.id}>
                    <th scope="row">
                      <span
                        className="rc-st-swatch"
                        aria-hidden="true"
                        style={{ '--rc-seg': inkOf(i) } as CSSProperties}
                      />
                      <CapLink to={`/rmh-capital/businesses/${a.id}`} className="rc-link">
                        {businessName(t, a.id)}
                      </CapLink>
                    </th>
                    <td className="rc-num">{a.pct}%</td>
                  </tr>
                ))}
              </tbody>
              <tfoot>
                <tr>
                  <th scope="row">{t('hb-st-alloc-total', { defaultValue: 'Total' })}</th>
                  <td className="rc-num">100%</td>
                </tr>
              </tfoot>
            </table>
          </div>
          <ol ref={mapRef} className="rc-st-map" aria-hidden="true">
            {ALLOCATION.map((a, i) => {
              const b = blocks[i]!;
              return (
                <li
                  key={a.id}
                  className="rc-st-block"
                  style={
                    {
                      '--rc-seg': inkOf(i),
                      '--i': i,
                      insetInlineStart: `${b.x}%`,
                      insetBlockStart: `${b.y}%`,
                      inlineSize: `${b.w}%`,
                      blockSize: `${b.h}%`,
                    } as CSSProperties
                  }
                >
                  <span className="rc-st-block-in">
                    <span className="rc-st-block-n">{a.pct}%</span>
                    <span className="rc-st-block-name">{businessName(t, a.id)}</span>
                  </span>
                </li>
              );
            })}
          </ol>
        </div>
      </Panel>

      {/* 4. What we will not do, and what to read next */}
      <Panel
        id="limits"
        size="screen"
        className="rc-st-nots"
        labelledBy="rc-st-not-h"
        tick={t('ax-strategy-tick-limits', { defaultValue: 'What we will not do' })}
      >
        <div className="rc-st-grid">
          <div className="rc-st-not-main">
            <h2 id="rc-st-not-h" className="rc-t-title">
              {t('ax-strategy-not-title', { defaultValue: 'What we will not do' })}
            </h2>
            <ul className="rc-st-not-list">
              {nots.map((n, i) => (
                <li key={i} className="rc-st-not">
                  {n}
                </li>
              ))}
            </ul>
          </div>
          <nav className="rc-st-read" aria-labelledby="rc-st-read-h">
            <h2 id="rc-st-read-h" className="rc-t-small rc-st-read-h">
              {t('ax-strategy-read-title', { defaultValue: 'Read next' })}
            </h2>
            <ul className="rc-st-read-list">
              {reads.map((r) => (
                <li key={r.to}>
                  <CapLink to={r.to} className="rc-st-read-link">
                    <span className="rc-st-read-t">{r.title}</span>
                    <span className="rc-t-small rc-st-read-line">{r.line}</span>
                  </CapLink>
                </li>
              ))}
            </ul>
          </nav>
        </div>
      </Panel>
    </Tape>
  );
}
