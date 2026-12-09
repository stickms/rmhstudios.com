/**
 * RMH Capital, one business (`/rmh-capital/businesses/$id`). Three stretches, then the end panel:
 *
 * 1. The lead: the name in ink (it must never be cut: it sets itself by the width of its own column), one line on
 *    what the business is (it carries the house brand as its subject, so the brand is printed once), the leader's
 *    one-line quotation with name and title under it, and the business's picture. Every position is the same on all
 *    six pages: the name has two lines' room whether it uses them or not.
 * 2. "What we do": one column stack. The aside holds the heading, level with the list's first rule; the items are
 *    the capabilities, one line each.
 * 3. "With the rest of the firm": on a desktop, one 12-column grid on a screen of its own: the title across the top,
 *    the three hand-off sentences as ruled rows in columns 1 to 7 and the business before and after it as two large
 *    blocks in columns 8 to 12 (none past either end). "What we do" before it holds the services in columns 1 to 7 and
 *    "Transactions" over one to three tickets, or, for a business with none, a block of the same shell and size as a
 *    ticket with "Contact us" where a ticket's link sits. On a phone the same pieces run in one order over
 *    two screens: the words, then the transactions with Previous and Next.
 *
 * The page has no scene and no figures: the stack's lines draw on as each item arrives (CSS only,
 * styles/business.css).
 */
import { useSyncExternalStore } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { DEAL_AMOUNT_USD } from './content/amounts';
import { getBusiness } from './content/businesses';
import type { BusinessId } from './content/businesses';
import { getDeal } from './content/deals';
import type { DealId } from './content/deals';
import type { CapT } from './content/t';
import { Ink } from './ink/Ink';
import { Panel } from './tape/Panel';
import { Stack, StackItem } from './tape/Stack';
import { Tape } from './tape/Tape';
import { CapLink } from './ui/CapLink';
import { Cta } from './ui/Cta';
import { Plate } from './ui/Plate';
import type { PlateName } from './ui/plates';
import { Ticket } from './ui/Ticket';

/** The order a company usually meets the businesses: first cheque to last sale. Identical to the businesses chapter. */
const STAGES: readonly BusinessId[] = [
  'venture-capital',
  'corporate-banking',
  'investment-banking',
  'markets',
  'management-consulting',
  'private-equity',
];

/**
 * The transactions each business is named on in the deal records: the tombstone's own firm (RMHCombinator,
 * RMHcKinsey) or a role of the same name on the NvidiAMD mandate. Corporate Banking is named on none. A business page
 * shows one to three tickets (three use the compact form). All three of Private Equity, Investment Banking and
 * Management Consulting act on RMH PMC (its roles list); each shows it, with its own role line (`pmcRole`).
 */
const DEALS_OF: Record<BusinessId, DealId[]> = {
  'venture-capital': ['rmh-studios'],
  'corporate-banking': [],
  'investment-banking': ['tibetan-buddhism', 'nvidiamd', 'rmh-pmc'],
  markets: ['nvidiamd'],
  'management-consulting': ['university-of-minnesota', 'nvidiamd', 'rmh-pmc'],
  'private-equity': ['rmh-pmc', 'nvidiamd'],
};

/** On RMH PMC's ticket, the business's own firm and role (Private Equity keeps the tombstone's own). */
function pmcRole(t: CapT, id: BusinessId): { firm: string; role: string } | null {
  if (id === 'investment-banking')
    return {
      firm: 'RMHan Stanley',
      role: t('ax-business-pmc-role-ib', { defaultValue: 'Lead financial advisor', ns: 'c-rmh-capital' }),
    };
  if (id === 'management-consulting')
    return {
      firm: 'RMHcKinsey',
      role: t('ax-business-pmc-role-mc', { defaultValue: 'Commercial due diligence', ns: 'c-rmh-capital' }),
    };
  return null;
}

/** What each business's picture shows (public/rmh-capital/plates/CREDITS.md). */
function plateAlt(t: CapT, id: BusinessId): string {
  switch (id) {
    case 'venture-capital':
      return t('ax-businesses-plate-venture-capital', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Investors and founders around a table in a glass meeting room while one founder presents a chart on a screen.',
      });
    case 'corporate-banking':
      return t('ax-businesses-plate-corporate-banking', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Bankers in suits meeting clients at desks and talking in small groups in an open office with glass partitions.',
      });
    case 'investment-banking':
      return t('ax-businesses-plate-investment-banking', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Bankers and lawyers around a boardroom table covered in papers, two of them shaking hands across it, with a city skyline behind the glass.',
      });
    case 'markets':
      return t('ax-businesses-plate-markets', {
        ns: 'c-rmh-capital',
        defaultValue:
          'A crowded trading floor: traders at rows of screens, several on the phone, two standing with their arms raised.',
      });
    case 'management-consulting':
      return t('ax-businesses-plate-management-consulting', {
        ns: 'c-rmh-capital',
        defaultValue:
          'Four consultants standing at a whiteboard of charts, one pointing, with colleagues at laptops behind them.',
      });
    case 'private-equity':
      return t('ax-businesses-plate-private-equity', {
        ns: 'c-rmh-capital',
        defaultValue: 'Four investors in suits and hard hats walking through a factory with the plant manager.',
      });
  }
}

/** A phone (under 820px) rests on every screenful, so the last stretch is two panels there and one grid on a desktop.
 *  The server renders the desktop's. */
const PHONE = '(max-width: 819px)';
const subscribePhone = (cb: () => void) => {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return () => {};
  const q = window.matchMedia(PHONE);
  q.addEventListener('change', cb);
  return () => q.removeEventListener('change', cb);
};
const isPhone = () => typeof window !== 'undefined' && typeof window.matchMedia === 'function' && window.matchMedia(PHONE).matches;
const never = () => false;

export function BusinessPage({ id }: { id: BusinessId }) {
  const { t } = useTranslation('c-rmh-capital');
  const phone = useSyncExternalStore(subscribePhone, isPhone, never);
  const b = getBusiness(t, id);
  const stages = STAGES.map((s) => getBusiness(t, s));
  const i = STAGES.indexOf(id);
  // The row does not wrap: the first business has no Previous and the last no Next.
  const prev = stages[i - 1];
  const next = stages[i + 1];
  const own = pmcRole(t, id);
  const deals = DEALS_OF[id]
    .map((d) => getDeal(t, d))
    .map((d) => (d.id === 'rmh-pmc' && own ? { ...d, tomb: { ...d.tomb, ...own } } : d))
    .sort((a, c) => DEAL_AMOUNT_USD[a.id] - DEAL_AMOUNT_USD[c.id]);
  const howName = t('ax-business-how-title-r3', { defaultValue: 'What we do' });
  const handName = t('ax-business-hand-title-r3', { defaultValue: 'With the rest of the firm' });

  const dealsHead =
    deals.length > 0
      ? t('ax-business-deals-heading', { defaultValue: 'Transactions' })
      : t('ax-business-contact-head-r5', { defaultValue: 'Contact' });

  const handTitle = (
    <Ink as="h2" id="rc-biz-around-title" className="rc-t-section rc-biz-around-title">
      {handName}
    </Ink>
  );
  const dealsHeadEl = (
    <h3 id="rc-biz-deals-h" className="rc-t-head rc-biz-deals-head">
      {dealsHead}
    </h3>
  );
  const handList = (
    <ul className="rc-biz-hand" aria-labelledby="rc-biz-around-title">
      {b.handoffs.map((h) => (
        <li key={h} className={phone ? undefined : 'rc-t-title'}>
          {h}
        </li>
      ))}
    </ul>
  );
  const dealsList = (
    <ul className={`rc-biz-deals${deals.length > 2 ? ' rc-biz-deals--three' : ''}`} aria-labelledby="rc-biz-deals-h">
      {deals.length > 0 ? (
        deals.map((d) => (
          <li key={d.id}>
            <Ticket deal={d} heading="h4" />
          </li>
        ))
      ) : (
        <li>
          <div className="rc-ticket rc-biz-contact">
            <p className="rc-ticket-parties rc-t-head rc-biz-contact-line">
              {t('ax-business-contact-line', { defaultValue: 'Speak to the {{name}} team.', name: b.name })}
            </p>
            <span className="rc-ticket-go rc-t-small">
              <Cta to="/rmh-capital/contact" variant="text">
                {t('contact-us', { defaultValue: 'Contact us' })}
              </Cta>
            </span>
          </div>
        </li>
      )}
    </ul>
  );
  const neigh = (
    <nav className="rc-biz-neigh" aria-label={t('hb-bp-neighbours', { defaultValue: 'Other businesses' })}>
      {prev ? (
        <CapLink to={`/rmh-capital/businesses/${prev.id}`} className="rc-biz-neighbour" rel="prev">
          <span className="rc-t-axis rc-biz-neighbour-k">{t('hb-bp-prev', { defaultValue: 'Previous' })}</span>
          <span className="rc-t-title rc-biz-neighbour-name">{prev.name}</span>
        </CapLink>
      ) : null}
      {next ? (
        <CapLink to={`/rmh-capital/businesses/${next.id}`} className="rc-biz-neighbour" rel="next">
          <span className="rc-t-axis rc-biz-neighbour-k">{t('hb-bp-next', { defaultValue: 'Next' })}</span>
          <span className="rc-t-title rc-biz-neighbour-name">{next.name}</span>
        </CapLink>
      ) : null}
    </nav>
  );

  return (
    <Tape axis={{ label: b.name }} className="rc-biz">
      {/* 1. The lead: the name and its line, the leader, the picture. One template for all six. */}
      <Panel
        size="lead"
        className="rc-biz-lead"
        labelledBy="rc-biz-title"
        tick={t('ax-business-tick-lead', { defaultValue: 'Overview' })}
      >
        <div className="rc-biz-id">
          <Ink
            as="h1"
            id="rc-biz-title"
            className="rc-t-display rc-biz-h1"
            style={{ viewTransitionName: `rc-biz-${b.id}` } as CSSProperties}
          >
            {b.name}
          </Ink>
          <p className="rc-biz-short">{b.short}</p>
        </div>
        <div className="rc-biz-pic">
          <Plate
            name={`gen-${b.id}` as PlateName}
            alt={plateAlt(t, b.id)}
            loading="eager"
            sizes="(min-width: 820px) 40vw, 92vw"
          />
        </div>
        <div className="rc-biz-leader">
          {/* The quotation is in the record's language, which may not be the page's: the paragraph takes its direction from
              its letters (so its quotation marks are the Latin pair on the right sides in Arabic too) and the words are
              isolated as well. */}
          <figure className="rc-quote rc-quote--medium">
            <blockquote className="rc-quote-text">
              <p dir="auto" lang={/[؀-ۿ]/.test(b.leader.quote) ? undefined : 'en'}>
                <bdi dir={/[؀-ۿ]/.test(b.leader.quote) ? 'rtl' : 'ltr'}>{b.leader.quote}</bdi>
              </p>
            </blockquote>
            <figcaption className="rc-quote-by rc-t-small">
              <span className="rc-quote-name">{b.leader.name}</span>
              <span className="rc-quote-role">{b.leader.title}</span>
            </figcaption>
          </figure>
        </div>
      </Panel>

      {/* 2. What we do. A phone keeps one stack that scrolls natively (the heading in the aside, one capability to an
          item). A desktop has no stack here: the services stand under their title on the left and the business's
          transactions on the right, one screen; then "With the rest of the firm" with its sentences under its title
          and the neighbours at the foot. A business with no transactions shows a Contact block in the shell of a
          ticket. */}
      {phone ? (
        <>
          <Stack
            id="rc-biz-how"
            className="rc-biz-how"
            labelledBy="rc-biz-how-title"
            tick={howName}
            aside={
              <Ink as="h2" id="rc-biz-how-title" className="rc-t-section">
                {howName}
              </Ink>
            }
          >
            {b.capabilities.map((c, k) => (
              <StackItem
                key={c.name}
                id={`rc-biz-cap-${k}`}
                tick={c.name}
                labelledBy={`rc-biz-cap-${k}-h`}
                className="rc-biz-cap rc-stack-item--plain"
              >
                <h3 id={`rc-biz-cap-${k}-h`} className="rc-t-title">
                  {c.name}
                </h3>
                <p className="rc-biz-cap-line">{c.line}</p>
              </StackItem>
            ))}
          </Stack>
          <Panel size="screen" className="rc-biz-hand-panel" labelledBy="rc-biz-around-title" tick={handName}>
            {handTitle}
            {handList}
          </Panel>
          <Panel size="screen" className="rc-biz-deals-panel" labelledBy="rc-biz-deals-h" tick={dealsHead}>
            {dealsHeadEl}
            {dealsList}
            {neigh}
          </Panel>
        </>
      ) : (
        <>
          <Panel size="screen" className="rc-biz-do" labelledBy="rc-biz-how-title" tick={howName}>
            <Ink as="h2" id="rc-biz-how-title" className="rc-t-section rc-biz-do-title">
              {howName}
            </Ink>
            {dealsHeadEl}
            <ul className="rc-biz-caps" aria-labelledby="rc-biz-how-title">
              {b.capabilities.map((c) => (
                <li key={c.name} className="rc-biz-cap">
                  <h3 className="rc-t-title">{c.name}</h3>
                  <p className="rc-biz-cap-line">{c.line}</p>
                </li>
              ))}
            </ul>
            {dealsList}
          </Panel>
          <Panel size="screen" className="rc-biz-around" labelledBy="rc-biz-around-title" tick={handName}>
            {handTitle}
            {handList}
            {neigh}
          </Panel>
        </>
      )}
    </Tape>
  );
}
