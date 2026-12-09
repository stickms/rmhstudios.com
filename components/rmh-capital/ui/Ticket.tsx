/**
 * A transaction slip, built from a deal's tomb record, top to bottom on one column: the date, the parties, the amount
 * (the largest thing on it; width by magnitude), what it was, the firm and its role, and the way in. The whole slip is
 * one link to the deal's page. A rim drawn in CSS (a hairline and a light top edge, no glass); lifts 2px on hover.
 * `id` keeps an old `#<dealId>` address working where the slip is the deal's place on a page.
 *
 * The link is named by its heading (the parties) alone, with the date, the amount, what it was and the role as its
 * description, so a list of slips reads as a list of transactions instead of a list of whole cards. The parties keep
 * two lines' room, so the amounts of slips side by side sit on one line.
 */
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import type { Deal } from '../content/deals';
import { DEAL_AMOUNT_USD } from '../content/amounts';
import { CapLink } from './CapLink';
import { Figure } from './Figure';

export interface TicketProps {
  deal: Deal;
  id?: string;
  heading?: 'h2' | 'h3' | 'h4';
  /** Carry `rc-deal-<id>` on the amount so it travels to the deal's page. Default true; once per page. */
  travel?: boolean;
  className?: string;
  /** Roll the amount in the first time it is seen (Figure `roll`); a page that stages its slips sets it. */
  roll?: boolean;
}

export function Ticket({ deal, id, heading: H = 'h3', travel = true, className = '', roll = false }: TicketProps) {
  const { t } = useTranslation('c-rmh-capital');
  const tb = deal.tomb;
  const uid = `rc-tk-${useId().replace(/[^a-zA-Z0-9_-]/g, '')}`;
  return (
    <CapLink
      to={`/rmh-capital/deals/${deal.id}`}
      id={id}
      className={`rc-ticket ${className}`.trim()}
      aria-labelledby={`${uid}-name`}
      aria-describedby={`${uid}-date ${uid}-amount ${uid}-what ${uid}-role`}
    >
      <time id={`${uid}-date`} className="rc-ticket-date rc-t-axis" dateTime={deal.iso}>
        {tb.date}
      </time>
      <H id={`${uid}-name`} className="rc-ticket-parties rc-t-head">
        {tb.parties}
      </H>
      <Figure
        id={`${uid}-amount`}
        className="rc-ticket-amount"
        size="medium"
        roll={roll}
        value={tb.amount.value}
        unit={tb.amount.unit}
        amount={DEAL_AMOUNT_USD[deal.id]}
        transitionName={travel ? `rc-deal-${deal.id}` : undefined}
      />
      <span id={`${uid}-what`} className="rc-ticket-what rc-t-small">
        {tb.what}
      </span>
      <span id={`${uid}-role`} className="rc-ticket-role rc-t-small">
        <span className="rc-ticket-firm">{tb.firm}</span>
        <span>{tb.role}</span>
      </span>
      <span className="rc-ticket-go rc-t-small">
        <span>{t('tomb-read', { defaultValue: 'Read the transaction' })}</span>
      </span>
    </CapLink>
  );
}
