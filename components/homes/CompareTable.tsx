/**
 * RMHHomes, compare: the specification sheet. A real `<table>` (one column per home, one row per fact, the row names
 * as row headers) with a tape in every numeric cell: a bar as long as the value is large against the other homes, the
 * best value marked by a glyph and hidden text, and the row's definition of "best" printed under its name. At phone
 * width the sheet can be read column by column (columns snap) or "row by row", each fact a block with the homes
 * stacked. Every cell arrives as data (`lib/homes/compare.ts`); the words, money and dates are made here.
 */
import { Link } from '@tanstack/react-router';
import { Check, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { TFunction } from 'i18next';
import { useEffect, useState } from 'react';
import { Button } from '@/components/ui/button';
import { Tabs, type TabItem } from '@/components/ui/tabs';
import { FramePhoto } from '@/components/homes/listing/FilmRoll';
import { LOT_CODES } from '@/lib/homes/lot';
import { tapeFor, type Tape } from '@/lib/homes/compare-sheet';
import { formatDistance, type DistanceUnit } from '@/lib/homes/distance';
import type { CompareCell, CompareRowKey, ComparisonModel } from '@/lib/homes/compare';
import type { Listing, PropertyType } from '@/lib/homes/types';

interface CompareTableProps {
  model: ComparisonModel;
  unit: DistanceUnit;
  /** The label of the place distances are measured to (shown in the distance row's name). */
  placeLabel?: string;
  /** Take a listing out of the comparison. */
  onRemove?: (id: string) => void;
}

function money(value: number, locale: string, fractionDigits: number): string {
  try {
    return new Intl.NumberFormat(locale, {
      style: 'currency',
      currency: 'USD',
      minimumFractionDigits: fractionDigits,
      maximumFractionDigits: fractionDigits,
    }).format(value);
  } catch {
    return `$${value.toFixed(fractionDigits)}`;
  }
}

function plain(value: number, locale: string): string {
  try {
    return new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(value);
  } catch {
    return String(value);
  }
}

function percent(value: number, locale: string): string {
  try {
    return new Intl.NumberFormat(locale, {
      style: 'percent',
      maximumFractionDigits: 1,
      signDisplay: 'exceptZero',
    }).format(value / 100);
  } catch {
    return `${value}%`;
  }
}

function day(iso: string, locale: string): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return '';
  try {
    return new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(at);
  } catch {
    return iso.slice(0, 10);
  }
}

function typeName(t: TFunction, type: PropertyType): string {
  switch (type) {
    case 'APARTMENT':
      return t('type-apartment', { defaultValue: 'Apartment' });
    case 'HOUSE':
      return t('type-house', { defaultValue: 'House' });
    case 'CONDO':
      return t('type-condo', { defaultValue: 'Condo' });
    case 'TOWNHOUSE':
      return t('type-townhouse', { defaultValue: 'Townhouse' });
    case 'ROOM':
      return t('type-room', { defaultValue: 'Room' });
    case 'OTHER':
      return t('type-other', { defaultValue: 'Other' });
  }
}

function rowName(t: TFunction, key: CompareRowKey, placeLabel: string | undefined): string {
  switch (key) {
    case 'price':
      return t('row-price', { defaultValue: 'Price' });
    case 'perSqft':
      return t('row-per-sqft', { defaultValue: 'Per square foot' });
    case 'lastChange':
      return t('row-last-change', { defaultValue: 'Last price change' });
    case 'beds':
      return t('row-beds', { defaultValue: 'Bedrooms' });
    case 'baths':
      return t('row-baths', { defaultValue: 'Bathrooms' });
    case 'sqft':
      return t('row-sqft', { defaultValue: 'Square feet' });
    case 'type':
      return t('row-type', { defaultValue: 'Type' });
    case 'pets':
      return t('row-pets', { defaultValue: 'Pets allowed' });
    case 'available':
      return t('row-available', { defaultValue: 'Available from' });
    case 'distance':
      return placeLabel
        ? t('row-distance-to', { defaultValue: 'Distance to {{place}}, straight line', place: placeLabel })
        : t('row-distance', { defaultValue: 'Distance, straight line' });
    case 'afford':
      return t('row-afford', { defaultValue: 'Against your budget' });
    case 'note':
      return t('row-note', { defaultValue: 'Your note' });
  }
}

function Cell({
  rowKey,
  cell,
  listing,
  unit,
  locale,
  t,
}: {
  rowKey: CompareRowKey;
  cell: CompareCell;
  listing: Listing;
  unit: DistanceUnit;
  locale: string;
  t: TFunction;
}) {
  switch (cell.kind) {
    case 'none':
      return (
        <>
          <span aria-hidden>{'—'}</span>
          <span className="sr-only">{t('cell-none', { defaultValue: 'Not given' })}</span>
        </>
      );
    case 'money': {
      // A price per square foot is always shown to the cent; a price is whole currency units.
      const perSqft = rowKey === 'perSqft';
      return (
        <>
          <span className="cs-nw">{money(cell.value, locale, perSqft ? 2 : 0)}</span>
          {!perSqft && listing.listingType === 'RENT' && (
            <span className="t-meta ms-1 whitespace-nowrap">{t('cell-per-month', { defaultValue: 'a month' })}</span>
          )}
        </>
      );
    }
    case 'number':
      return <span className="whitespace-nowrap">{plain(cell.value, locale)}</span>;
    case 'type':
      return <span>{typeName(t, cell.value)}</span>;
    case 'yesno':
      return <span>{cell.value ? t('cell-yes', { defaultValue: 'Yes' }) : t('cell-no', { defaultValue: 'No' })}</span>;
    case 'date':
      return <time dateTime={cell.iso}>{day(cell.iso, locale)}</time>;
    case 'change':
      return (
        <>
          <span className="whitespace-nowrap">
            {money(cell.change.oldPrice, locale, 0)} {'→'} {money(cell.change.newPrice, locale, 0)}
          </span>{' '}
          <span className="t-meta whitespace-nowrap">{percent(cell.change.percent, locale)}</span>
          <br />
          <time className="t-meta" dateTime={cell.change.changedAt}>
            {day(cell.change.changedAt, locale)}
          </time>
        </>
      );
    case 'distance':
      return <span className="whitespace-nowrap">{formatDistance(cell.km, unit)}</span>;
    case 'afford':
      return (
        <>
          <span>
            {cell.affordable
              ? t('cell-within-budget', { defaultValue: 'Within your budget' })
              : t('cell-over-budget', {
                  defaultValue: '{{amount}} over your budget',
                  amount: money(cell.overBy, locale, 0),
                })}
          </span>
          <br />
          <span className="t-meta">
            {t('cell-monthly-cost', {
              defaultValue: '{{amount}} a month',
              amount: money(cell.monthlyCost, locale, 0),
            })}
          </span>
        </>
      );
    case 'text':
      return (
        <p dir="auto" className="whitespace-pre-wrap break-words">
          {cell.value}
        </p>
      );
  }
}

function useNarrow(): boolean {
  const [narrow, setNarrow] = useState(false);
  useEffect(() => {
    const mq = window.matchMedia('(max-width: 719px)');
    const on = () => setNarrow(mq.matches);
    on();
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  }, []);
  return narrow;
}

/** The bar and, for the best value, the glyph and its hidden words. */
function Tapebar({ tape, i }: { tape: Tape; i: number }) {
  const { t } = useTranslation('homes-compare');
  const pct = tape.pct[i];
  if (pct == null) return null;
  const best = tape.best[i];
  return (
    <>
      <span className={`cs-bar${best ? ' is-best' : ''}`} style={{ ['--v' as string]: pct, ['--c' as string]: i }} aria-hidden="true">
        <i />
      </span>
      {best && (
        <>
          <span className="cs-best" aria-hidden="true" />
          <span className="sr-only">{t('best-in-row', { defaultValue: 'Best in this row' })}</span>
        </>
      )}
    </>
  );
}

function noteFor(t: TFunction, tape: Tape | null): string | null {
  if (!tape) return null;
  return tape.better === 'low' ? t('note-low', { defaultValue: 'lower is better' }) : t('note-high', { defaultValue: 'higher is better' });
}

export function CompareTable({ model, unit, placeLabel, onRemove }: CompareTableProps) {
  const { t, i18n } = useTranslation('homes-compare');
  const locale = i18n.language || 'en';
  const { columns, rows, amenities } = model;
  const span = columns.length + 1;
  const narrow = useNarrow();
  // A phone reads the transposed sheet first (one home's column is wider than the screen); the strip switches it.
  const [chosen, setView] = useState<'columns' | 'rows' | null>(null);
  const view = chosen ?? (narrow ? 'rows' : 'columns');
  const byRow = narrow && view === 'rows';
  const tapes = rows.map((r) => tapeFor(r));
  const views: TabItem[] = [
    { id: 'columns', label: t('view-columns', { defaultValue: 'By home' }) },
    { id: 'rows', label: t('view-rows', { defaultValue: 'Row by row' }) },
  ];

  const homeTag = (i: number) => t('home-n', { defaultValue: 'Home {{n}}', n: i + 1 });

  return (
    <div className="cs" style={{ ['--n' as string]: columns.length }}>
      {narrow && (
        <div className="cs-view">
          <Tabs tabs={views} value={view} onChange={(v) => setView(v === 'rows' ? 'rows' : 'columns')} size="sm" aria-label={t('view-label', { defaultValue: 'How to read the sheet' })} />
        </div>
      )}
      {byRow ? (
        <div className="cs-rows">
          {rows.map((row, ri) => {
            const tape = tapes[ri] ?? null;
            const note = noteFor(t, tape);
            return (
              <section key={row.key} className="cs-block" aria-labelledby={`cs-r-${row.key}`}>
                <h3 id={`cs-r-${row.key}`} className="cs-rowname">
                  {rowName(t, row.key, placeLabel)}
                  {note && <small>{note}</small>}
                </h3>
                <ul>
                  {row.cells.map((cell, i) => {
                    const column = columns[i];
                    if (!column) return null;
                    return (
                      <li key={column.id}>
                        <span className="cs-who">
                          <b>{homeTag(i)}</b> <span dir="auto">{column.listing.title}</span>
                        </span>
                        <span className="cs-val">
                          <Cell rowKey={row.key} cell={cell} listing={column.listing} unit={unit} locale={locale} t={t} />
                        </span>
                        {tape && <Tapebar tape={tape} i={i} />}
                      </li>
                    );
                  })}
                </ul>
              </section>
            );
          })}
          {amenities.length > 0 && (
            <section className="cs-block" aria-labelledby="cs-r-amen">
              <h3 id="cs-r-amen" className="cs-rowname">{t('amenities', { defaultValue: 'Amenities' })}</h3>
              {amenities.map((a) => (
                <div key={a.name} className="cs-amen">
                  <span dir="auto">{a.name}</span>
                  <span>
                    {a.has.map((has, i) => (has ? homeTag(i) : null)).filter(Boolean).join(', ') || '—'}
                  </span>
                </div>
              ))}
            </section>
          )}
        </div>
      ) : (
        <div role="region" tabIndex={0} aria-label={t('table-region', { defaultValue: 'Saved homes side by side' })} className="cs-scroll overflow-x-auto">
          <table className="cs-table">
            <caption className="sr-only">{t('table-caption', { defaultValue: 'Saved homes side by side' })}</caption>
            <thead>
              <tr>
                <th scope="col" className="cs-corner sticky start-0">
                  <span className="sr-only">{t('col-fact', { defaultValue: 'Fact' })}</span>
                </th>
                {columns.map((c, i) => {
                  const code = LOT_CODES[c.listing.propertyType];
                  return (
                    <th key={c.id} scope="col" className={`cs-head hm-lot-${code.fill}`}>
                      <div className="cs-type">
                        <span>{homeTag(i)}</span>
                        <span className="cs-lot">
                          <i className="cs-chip" aria-hidden="true">{code.letter}</i>
                          {typeName(t, c.listing.propertyType)}
                        </span>
                      </div>
                      <div className="cs-photo">
                        <FramePhoto
                          src={c.listing.images[0] ?? ''}
                          alt=""
                          eager
                          type={c.listing.propertyType}
                          fallbackLabel=""
                          empty={c.listing.images.length === 0}
                        />
                      </div>
                      <div className="cs-title">
                        <Link to="/homes/listing/$id" params={{ id: c.id }}>
                          <span dir="auto">{c.listing.title}</span>
                        </Link>
                        {onRemove && (
                          <Button
                            type="button"
                            variant="ghost"
                            size="icon-xs"
                            aria-label={t('remove-column', { defaultValue: 'Remove {{title}} from the comparison', title: c.listing.title })}
                            onClick={() => onRemove(c.id)}
                          >
                            <X aria-hidden />
                          </Button>
                        )}
                      </div>
                      <p className="cs-city" dir="auto">
                        {[c.listing.city, c.listing.state].filter(Boolean).join(', ')}
                      </p>
                      {c.noLongerListed && <p className="cs-gone">{t('no-longer-listed', { defaultValue: 'No longer listed' })}</p>}
                    </th>
                  );
                })}
              </tr>
            </thead>
            <tbody>
              {rows.map((row, ri) => {
                const tape = tapes[ri] ?? null;
                const note = noteFor(t, tape);
                return (
                  <tr key={row.key}>
                    <th scope="row" className="cs-label sticky start-0">
                      {rowName(t, row.key, placeLabel)}
                      {note && <small>{note}</small>}
                    </th>
                    {row.cells.map((cell, i) => {
                      const column = columns[i];
                      if (!column) return null;
                      return (
                        <td key={column.id} className={tape?.best[i] ? 'cs-win' : undefined}>
                          <span className="cs-val">
                            <Cell rowKey={row.key} cell={cell} listing={column.listing} unit={unit} locale={locale} t={t} />
                          </span>
                          {tape && <Tapebar tape={tape} i={i} />}
                        </td>
                      );
                    })}
                  </tr>
                );
              })}
            </tbody>
            {amenities.length > 0 && (
              <tbody>
                <tr>
                  <th scope="colgroup" colSpan={span} className="cs-group sticky start-0">
                    {t('amenities', { defaultValue: 'Amenities' })}
                  </th>
                </tr>
                {amenities.map((a) => (
                  <tr key={a.name}>
                    <th scope="row" className="cs-label cs-plain sticky start-0">
                      <span dir="auto">{a.name}</span>
                    </th>
                    {a.has.map((has, i) => {
                      const column = columns[i];
                      if (!column) return null;
                      return (
                        <td key={column.id}>
                          {has ? (
                            <>
                              <Check className="size-4" aria-hidden />
                              <span className="sr-only">{t('amenity-yes', { defaultValue: 'Has it' })}</span>
                            </>
                          ) : (
                            <>
                              <span aria-hidden>{'—'}</span>
                              <span className="sr-only">{t('amenity-no', { defaultValue: 'Does not have it' })}</span>
                            </>
                          )}
                        </td>
                      );
                    })}
                  </tr>
                ))}
              </tbody>
            )}
          </table>
        </div>
      )}
    </div>
  );
}
