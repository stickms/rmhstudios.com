/**
 * RMH Capital, Governance: three screens and the end panel.
 *
 * 1. The lead: the h1, one paragraph, and the structure drawn as roles and bodies (no names): the Board and its Audit
 *    & Risk Committee, the Chief Executive, the Executive committee, the six business heads, and the lines of report,
 *    with Risk, Legal and Compliance reporting to the Chief Executive and directly to the Board's committee. The lines
 *    draw on once the drawing is on screen; pointing at a body lights its line of report.
 * 2. Three rules: who decides, who can say no, who they answer to.
 * 3. The roster: one column stack, one person to an item (name, role, what they answer for, who they report to, as a
 *    role). Its aside holds the same drawing, small, as the stack's index: each seat links to its person, the seat of
 *    the person at the top of the window is lit and so is that person's line of report. The links to read next close
 *    the last item.
 *
 * Each person is named exactly once on the page: in their item's heading. Ticks, the index and the drawing name roles,
 * functions and businesses. These people are fiction; titles are exactly as `docs/people.md` writes them.
 */
import { useEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { useAxes } from './chrome/axes';
import { BUSINESS_IDS, getBusiness } from './content/businesses';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Stack, StackItem } from './tape/Stack';
import { Tape } from './tape/Tape';
import { ITEM_LEAD } from './tape/tape-math';
import { tapeStore } from './tape/store';
import type { TapeState } from './tape/store';
import { CapLink } from './ui/CapLink';
import type { CapTo } from './ui/CapLink';
import { Cta } from './ui/Cta';

/** Where a seat reports: it decides which line of the drawing lights for it. */
type Line = 'board' | 'control' | 'exco' | 'heads';

/** One seat in the drawing: an item of the roster. */
interface Seat {
  id: string;
  /** The seat's label in the drawing and the index, and the item's tick: a function or a business, never a name. */
  seat: string;
  line: Line;
}

interface Person extends Seat {
  name: string;
  title: string;
  /** The role line links to a business page (business heads). */
  to?: CapTo;
  remit: string;
  reports: string;
}

/**
 * The structure, drawn with grid items: boxes for the bodies and seats, hairlines for the lines of report. `full` is
 * the lead's drawing; `index` is the roster's index in the stack's aside, where every seat links to its person. One
 * markup, two layouts (styles/governance.css).
 */
function Org({
  mode,
  ceo,
  exco,
  heads,
  orgRef,
}: {
  mode: 'full' | 'index';
  ceo: Seat;
  exco: Seat[];
  heads: Seat[];
  orgRef?: RefObject<HTMLDivElement | null>;
}) {
  const { t } = useTranslation('c-rmh-capital');
  const seat = (s: Seat, extra = '') => {
    const cls = `rc-gov-seat${s.line === 'control' ? ' rc-gov-seat--control' : ''}${extra}`;
    return mode === 'index' ? (
      <a href={`#${s.id}`} className={cls} data-line={s.line}>
        {s.seat}
      </a>
    ) : (
      <span className={cls}>{s.seat}</span>
    );
  };
  const g = mode === 'index' ? 'rc-gov-i' : 'rc-gov-f';
  return (
    <div ref={orgRef} className={`rc-gov-org rc-gov-org--${mode}`}>
      <span className="rc-gov-box rc-gov-org-board">{t('ax-gov-board', { defaultValue: 'The Board' })}</span>
      <span className="rc-gov-box rc-gov-box--control rc-gov-org-arc">
        {t('ax-gov-arc', { defaultValue: 'Audit & Risk Committee' })}
      </span>
      <i className="rc-gov-ln rc-gov-ln--arc" aria-hidden="true" />
      <i className="rc-gov-ln rc-gov-ln--ceo" aria-hidden="true" />
      <i className="rc-gov-ln rc-gov-ln--stem" aria-hidden="true" />
      <i className="rc-gov-ln rc-gov-ln--heads" aria-hidden="true" />
      <i className="rc-gov-ln rc-gov-ln--exco" aria-hidden="true" />
      <i className="rc-gov-ln rc-gov-ln--control" aria-hidden="true" />
      <div className="rc-gov-org-ceo">{seat(ceo, ' rc-gov-seat--ceo')}</div>
      <div className="rc-gov-group rc-gov-org-exco">
        <p id={`${g}-exco`} className="rc-gov-group-name">
          {t('ax-gov-exco', { defaultValue: 'Executive committee' })}
        </p>
        <ol className="rc-gov-seats rc-gov-seats--exco" aria-labelledby={`${g}-exco`}>
          {exco.map((s) => (
            <li key={s.id}>{seat(s)}</li>
          ))}
        </ol>
      </div>
      <div className="rc-gov-group rc-gov-org-heads">
        <p id={`${g}-heads`} className="rc-gov-group-name">
          {t('ax-gov-heads', { defaultValue: 'Business heads' })}
        </p>
        <ol className="rc-gov-seats rc-gov-seats--heads" aria-labelledby={`${g}-heads`}>
          {heads.map((s) => (
            <li key={s.id}>{seat(s)}</li>
          ))}
        </ol>
      </div>
    </div>
  );
}

/**
 * The lead's drawing draws on once half of it is on screen: `data-rc-on` on the figure (the CSS transition does the
 * rest, and only with motion allowed). Without the script it is simply whole.
 */
function useDrawOn(ref: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    if (typeof IntersectionObserver !== 'function') {
      el.setAttribute('data-rc-on', '');
      return;
    }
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
  }, [ref]);
}

/**
 * The roster's lit seat: the person at the top of the window, the item a Forward stop or an index click brings there.
 * The engine marks the item on its reading line, a third of the way down, which in a column of short items is the
 * next person; here the seat follows the stop instead. Written as `aria-current="step"` on the seat (over the
 * engine's own mark, every time the store changes) and as `data-at` on the drawing, which lights that person's line
 * of report. Native (unpinned) stacks light nothing, as the engine does.
 */
function useLitSeat(stackId: string, orgRef: RefObject<HTMLDivElement | null>) {
  useEffect(() => {
    const org = orgRef.current;
    const stack = document.getElementById(stackId);
    const frame = stack?.querySelector<HTMLElement>(':scope > .rc-stack-frame');
    const win = stack?.querySelector<HTMLElement>('.rc-stack-window');
    const col = stack?.querySelector<HTMLElement>('.rc-stack-col');
    if (!org || !frame || !win || !col) return;
    const seats = Array.from(org.querySelectorAll<HTMLAnchorElement>('a.rc-gov-seat'));
    let tops: number[] = [];
    let over = 0;
    let pinned = false;
    const measure = () => {
      tops = Array.from(col.querySelectorAll<HTMLElement>(':scope > [data-rc-item]')).map((it) => it.offsetTop);
      over = Math.max(0, col.offsetHeight - win.clientHeight);
      pinned = getComputedStyle(frame).position === 'sticky';
    };
    const apply = (s: TapeState) => {
      const st = s.stacks[stackId];
      let cur = -1;
      if (st && pinned) {
        const shown = st.p * over;
        cur = 0;
        tops.forEach((top, i) => {
          if (top - ITEM_LEAD <= shown + 2) cur = i;
        });
      }
      seats.forEach((a, i) => {
        if (i === cur) {
          if (a.getAttribute('aria-current') !== 'step') a.setAttribute('aria-current', 'step');
        } else if (a.hasAttribute('aria-current')) a.removeAttribute('aria-current');
      });
      const at = cur >= 0 ? (seats[cur]?.dataset.line ?? '') : '';
      if ((org.dataset.at ?? '') !== at) {
        if (at) org.dataset.at = at;
        else delete org.dataset.at;
      }
    };
    measure();
    apply(tapeStore.get());
    const ro = new ResizeObserver(() => {
      measure();
      apply(tapeStore.get());
    });
    ro.observe(col);
    ro.observe(win);
    const off = tapeStore.subscribe(apply);
    return () => {
      off();
      ro.disconnect();
    };
  }, [stackId, orgRef]);
}

export default function GovernancePage() {
  const { t } = useTranslation('c-rmh-capital');
  const axes = useAxes();
  const figureRef = useRef<HTMLElement>(null);
  const indexRef = useRef<HTMLDivElement>(null);
  useDrawOn(figureRef);
  useLitSeat('leadership', indexRef);

  const toCeo = t('ax-gov-to-ceo', { defaultValue: 'Reports to the Chief Executive' });
  const toBoard = t('ax-gov-to-control', {
    defaultValue: 'Reports to the Chief Executive, and directly to the Board’s Audit & Risk Committee',
  });

  const ceo: Person = {
    id: 'gov-ceo',
    seat: t('ax-gov-seat-ceo', { defaultValue: 'Chief Executive' }),
    line: 'board',
    name: t('person-okpara', { defaultValue: 'Adaeze Okpara' }),
    title: t('title-ceo', { defaultValue: 'Chair & Chief Executive Officer' }),
    remit: t('ax-gov-r-ceo', {
      defaultValue:
        'The platform thesis: one firm following a client across the whole arc. Chairs the Executive committee; the six business heads report to her.',
    }),
    reports: t('ax-gov-to-board', { defaultValue: 'Reports to the Board' }),
  };
  /** The control functions first: they sit on the top row of the drawing, on the line to the Board. */
  const exco: Person[] = [
    {
      id: 'gov-risk',
      seat: t('ax-gov-seat-risk', { defaultValue: 'Risk' }),
      line: 'control',
      name: t('person-iwasaki', { defaultValue: 'Hana Iwasaki' }),
      title: t('title-cro', { defaultValue: 'Chief Risk Officer' }),
      remit: t('hb-gov-r-iwasaki', {
        defaultValue: 'The single risk framework across advising, markets, lending and investing.',
      }),
      reports: toBoard,
    },
    {
      id: 'gov-legal',
      seat: t('ax-gov-seat-legal', { defaultValue: 'Legal' }),
      line: 'control',
      name: t('person-bhattacharya', { defaultValue: 'Priya Bhattacharya' }),
      title: t('title-gc', { defaultValue: 'General Counsel & Chief Legal Officer' }),
      remit: t('hb-gov-r-bhattacharya', {
        defaultValue: 'Legal, corporate governance and the ethics walls between businesses.',
      }),
      reports: toBoard,
    },
    {
      id: 'gov-compliance',
      seat: t('ax-gov-seat-compliance', { defaultValue: 'Compliance' }),
      line: 'control',
      name: t('person-haddad', { defaultValue: 'Nadia Haddad' }),
      title: t('title-cco-compliance', { defaultValue: 'Chief Compliance Officer' }),
      remit: t('hb-gov-r-haddad', {
        defaultValue:
          'Regulatory compliance, surveillance and the conflicts regime. Independent of the businesses by design.',
      }),
      reports: toBoard,
    },
    {
      id: 'gov-operations',
      seat: t('ax-gov-seat-operations', { defaultValue: 'Operations' }),
      line: 'exco',
      name: t('person-lindqvist', { defaultValue: 'Tomas Lindqvist' }),
      title: t('title-coo', { defaultValue: 'President & Chief Operating Officer' }),
      remit: t('hb-gov-r-lindqvist', {
        defaultValue: 'Runs the firm day to day: operations, the operating plan and the seams between businesses.',
      }),
      reports: toCeo,
    },
    {
      id: 'gov-finance',
      seat: t('ax-gov-seat-finance', { defaultValue: 'Finance' }),
      line: 'exco',
      name: t('person-castellanos', { defaultValue: 'Miriam Castellanos' }),
      title: t('title-cfo', { defaultValue: 'Chief Financial Officer' }),
      remit: t('hb-gov-r-castellanos', {
        defaultValue: 'Capital, liquidity, financial controls and the firm’s own balance sheet.',
      }),
      reports: toCeo,
    },
    {
      id: 'gov-clients',
      seat: t('ax-gov-seat-clients', { defaultValue: 'Clients' }),
      line: 'exco',
      name: t('person-barakat', { defaultValue: 'Yusuf Barakat' }),
      title: t('title-cclo', { defaultValue: 'Chief Client Officer' }),
      remit: t('hb-gov-r-barakat', { defaultValue: 'The single client record and the coverage model built on it.' }),
      reports: toCeo,
    },
    {
      id: 'gov-technology',
      seat: t('ax-gov-seat-technology', { defaultValue: 'Technology' }),
      line: 'exco',
      name: t('person-mwangi', { defaultValue: 'Samuel Mwangi' }),
      title: t('title-cto', { defaultValue: 'Chief Technology Officer' }),
      remit: t('hb-gov-r-mwangi', {
        defaultValue: 'The client-record platform, execution and risk systems, data and cyber security.',
      }),
      reports: toCeo,
    },
    {
      id: 'gov-strategy',
      seat: t('ax-gov-seat-strategy', { defaultValue: 'Strategy' }),
      line: 'exco',
      name: t('person-marchetti', { defaultValue: 'Giulia Marchetti' }),
      title: t('title-cso', { defaultValue: 'Chief Strategy Officer' }),
      remit: t('hb-gov-r-marchetti', {
        defaultValue: 'Where the platform goes next, and the case for each step. Owns the firm’s three regions.',
      }),
      reports: toCeo,
    },
    {
      id: 'gov-people',
      seat: t('ax-gov-seat-people', { defaultValue: 'People' }),
      line: 'exco',
      name: t('person-rahimi', { defaultValue: 'Farid Rahimi' }),
      title: t('title-cpo', { defaultValue: 'Chief People Officer' }),
      remit: t('hb-gov-r-rahimi', {
        defaultValue: 'Hiring, development and the incentive design that rewards bringing the whole firm to a client.',
      }),
      reports: toCeo,
    },
  ];
  const heads: Person[] = BUSINESS_IDS.map((id) => {
    const b = getBusiness(t, id);
    return {
      id: `gov-${id}`,
      seat: b.name,
      line: 'heads',
      name: b.leader.name,
      title: b.leader.title,
      to: `/rmh-capital/businesses/${id}`,
      remit: b.short,
      reports: toCeo,
    };
  });

  const rules = [
    {
      title: t('ax-gov-rule-decide-title', { defaultValue: 'Business heads decide for their businesses.' }),
      body: t('ax-gov-rule-decide-body', {
        defaultValue:
          'Decisions are made close to the client. Each business head owns the results of one business and decides how to compete, inside the firm’s risk and financial limits.',
      }),
    },
    {
      title: t('ax-gov-rule-no-title', { defaultValue: 'Risk, Legal and Compliance can say no.' }),
      body: t('ax-gov-rule-no-body', {
        defaultValue:
          'The control functions set the limits. A business head cannot overrule them, and nobody wins an argument against them by bringing in revenue.',
      }),
    },
    {
      title: t('ax-gov-rule-answer-title', { defaultValue: 'Everyone answers to the Board, on three measures.' }),
      body: t('ax-gov-rule-answer-body', {
        defaultValue:
          'Performance against plan, the strength of client relationships and a clean compliance record count in equal measure, for the Executive committee as for the businesses. One without the others is not the job done.',
      }),
    },
  ];

  const people = [ceo, ...exco, ...heads];
  const last = people[people.length - 1]!.id;
  const person = (p: Person) => (
    <StackItem
      key={p.id}
      id={p.id}
      tick={p.seat}
      labelledBy={`${p.id}-name`}
      className={`rc-gov-person${p.id === last ? ' rc-gov-person--last' : ''}`}
    >
      <div className="rc-gov-who">
        <h3 id={`${p.id}-name`} className="rc-gov-name">
          {p.name}
        </h3>
        <p className="rc-gov-role">
          {p.to ? (
            <CapLink to={p.to} className="rc-link">
              {p.title}
            </CapLink>
          ) : (
            p.title
          )}
        </p>
      </div>
      <div className="rc-gov-what">
        <p className="rc-t-body rc-gov-remit">{p.remit}</p>
        <p className="rc-gov-to">{p.reports}</p>
      </div>
      {p.id === last ? (
        <nav className="rc-gov-next" aria-label={t('ax-gov-next-label', { defaultValue: 'Read next' })}>
          <ul>
            <li>
              <Cta to="/rmh-capital/strategy" variant="text" className="rc-gov-next-link">
                {t('nav-strategy', { defaultValue: 'Strategy' })}
              </Cta>
            </li>
            <li>
              <Cta to="/rmh-capital/history" variant="text" className="rc-gov-next-link">
                {t('nav-history', { defaultValue: 'History' })}
              </Cta>
            </li>
            <li>
              <Cta
                to="/rmh-capital/contact"
                search={{ type: 'General Inquiry' }}
                variant="text"
                className="rc-gov-next-link"
              >
                {t('contact-us', { defaultValue: 'Contact us' })}
              </Cta>
            </li>
          </ul>
        </nav>
      ) : null}
    </StackItem>
  );

  return (
    <Tape axis={{ label: axes.governance }} className="rc-gov">
      {/* 1. The lead: the h1, the paragraph, the structure */}
      <Panel
        size="screen"
        className="rc-gov-lead"
        labelledBy="rc-gov-title"
        tick={t('ax-gov-tick-lead', { defaultValue: 'Overview' })}
      >
        <Ink as="h1" id="rc-gov-title" className="rc-t-display rc-gov-h1">
          {t('ax-gov-title', { defaultValue: 'Governance' })}
        </Ink>
        <p className="rc-t-body rc-gov-lede">
          {t('ax-gov-lede', {
            defaultValue:
              'A Board, a Chief Executive and an Executive committee of ten officers, each running one function across all six businesses. Decisions sit close to the client, with the business heads. The limits sit with Risk, Legal and Compliance, which answer to the Board as well as to the Chief Executive, so the limits never depend on the people they limit.',
          })}
        </p>
        <figure ref={figureRef} className="rc-gov-figure" aria-labelledby="rc-gov-figure-name">
          <figcaption id="rc-gov-figure-name" className="rc-visually-hidden">
            {t('ax-gov-figure', { defaultValue: 'How the firm is governed' })}
          </figcaption>
          <Org mode="full" ceo={ceo} exco={exco} heads={heads} />
        </figure>
      </Panel>

      {/* 2. Three rules */}
      <Panel
        size="screen"
        className="rc-gov-rules"
        labelledBy="rc-gov-rules-title"
        tick={t('ax-gov-tick-rules', { defaultValue: 'Three rules' })}
      >
        <Ink as="h2" id="rc-gov-rules-title" className="rc-t-display rc-gov-rules-h">
          {t('ax-gov-rules-title', { defaultValue: 'Three rules' })}
        </Ink>
        <ol className="rc-gov-rule-list">
          {rules.map((r, i) => (
            <li key={i} className="rc-gov-rule">
              <h3 className="rc-t-title rc-gov-rule-title">{r.title}</h3>
              <p className="rc-t-body rc-gov-rule-body">{r.body}</p>
            </li>
          ))}
        </ol>
      </Panel>

      {/* 3. The roster: one person to an item; the aside's drawing is its index */}
      <Stack
        id="leadership"
        className="rc-gov-roster"
        labelledBy="rc-gov-roster-title"
        tick={t('ax-gov-tick-roster', { defaultValue: 'Leadership' })}
        aside={
          <>
            <Ink as="h2" id="rc-gov-roster-title" className="rc-t-display rc-gov-roster-h">
              {t('ax-gov-roster-title', { defaultValue: 'Leadership' })}
            </Ink>
            <nav
              className="rc-stack-index rc-gov-index"
              aria-label={t('ax-gov-index-label', { defaultValue: 'Leadership by seat' })}
            >
              <Org mode="index" ceo={ceo} exco={exco} heads={heads} orgRef={indexRef} />
            </nav>
          </>
        }
      >
        {people.map(person)}
      </Stack>
    </Tape>
  );
}
