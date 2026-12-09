/**
 * HistoryLedger: the answers of this session, printed on tape newest first (spec docs/superpowers/specs/2026-12-09-
 * rmhcalculator-redesign.md section 5.5). Kept in memory only: twenty, successful answers only.
 *
 * From 1024px it is the tape's `ledger` slot, under the tear line beside the readout; below that it is its own tape
 * under the reasoning strip (`asTape`). Each row is a kit `ListRow` whose accessible name is its visible text (the
 * expression, `= answer`, the model and the seconds), so a voice-control user can say what they read; activating one
 * puts the expression back in the field. A new row lands with the wash.
 */
import { useId } from 'react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';
import { ListRow } from '@/components/ui/list-row';
import type { CalcModel } from '@/lib/rmhcalculator/types';
import { Caps } from '@/components/rmhcalculator/Caps';

export interface LedgerItem {
  id: number;
  expression: string;
  result: string;
  model: CalcModel;
  /** Seconds from sending to the answer. */
  seconds: number;
}

export function HistoryLedger({
  items,
  onPick,
  freshId,
  asTape = false,
  className,
}: {
  items: readonly LedgerItem[];
  onPick: (item: LedgerItem) => void;
  /** The row that has just landed. */
  freshId?: number | null;
  /** Draw it as its own tape (below 1024px), with its own head. */
  asTape?: boolean;
  className?: string;
}) {
  const { t } = useTranslation('c-rmhcalculator');
  const titleId = useId();

  const list =
    items.length === 0 ? (
      <p className="rmhcalc-ledger__empty rmhcalc-t-prose">
        {t('history-empty', { defaultValue: 'Your calculations will appear here.' })}
      </p>
    ) : (
      <ul className="rmhcalc-ledger">
        {items.map((item) => (
          <li key={item.id}>
            <ListRow
              className="rmhcalc-ledger__row"
              data-fresh={item.id === freshId ? '' : undefined}
              onClick={() => onPick(item)}
            >
              <bdi dir="ltr" className="rmhcalc-ledger__expr">
                {item.expression}
              </bdi>
              {/* A no-break space: a long value breaks inside itself, never between the `=` and its first digit. */}
              <bdi dir="ltr" className="rmhcalc-ledger__res">
                ={'\u00a0'}
                {item.result}
              </bdi>
              <span className="rmhcalc-ledger__tag rmhcalc-t-label">
                <Caps>
                  {item.model === 'reasoner'
                    ? t('model-reasoner', { defaultValue: 'Reasoner' })
                    : t('model-chat', { defaultValue: 'Chat' })}{' '}
                  <bdi>{t('run-elapsed', { defaultValue: '{{seconds}} s', seconds: item.seconds.toFixed(1) })}</bdi>
                </Caps>
              </span>
            </ListRow>
          </li>
        ))}
      </ul>
    );

  if (!asTape) return list;
  return (
    <section className={cn('rmhcalc-tape rmhcalc-ledger-tape', className)} aria-labelledby={titleId}>
      <div className="rmhcalc-tape__head">
        <h2 id={titleId} className="rmhcalc-tape__title rmhcalc-t-label">
          <Caps>{t('history', { defaultValue: 'History' })}</Caps>
        </h2>
      </div>
      {list}
    </section>
  );
}
