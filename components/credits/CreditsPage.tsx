import { useDeferredValue, useId, useMemo, useState } from 'react';
import { ArrowUpRight } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { EmptyState } from '@/components/ui/empty-state';
import { FilterChips } from '@/components/ui/filter-chips';
import { SearchField } from '@/components/ui/search-field';
import { CREDIT_KINDS, licencePage, type CreditKind, type CreditRow } from './credit-types';
import { CREDIT_RECORDS, CREDIT_ROWS } from './credits.gen';
import './credits.css';

const REPO = 'https://github.com/stickms/rmhstudios.com/blob/main/';

/** Lower case, accents off, so "ramon" finds "Ramón". */
function fold(text: string): string {
  return text.normalize('NFKD').replace(/\p{M}/gu, '').toLowerCase();
}

const INDEX = CREDIT_ROWS.map((row) => fold(`${row.n} ${row.a} ${row.l}`));

/**
 * /credits: every third-party work the site ships, by kind, from the provenance records beside the assets
 * (`credits.gen.ts`, written by `scripts/gen-credits.ts`). A search over the name, author and licence, a filter by kind,
 * and the records themselves at the foot for the dates and changes a row leaves out.
 */
export function CreditsPage() {
  const { t, i18n } = useTranslation('pages');
  const [query, setQuery] = useState('');
  const [kind, setKind] = useState<'all' | CreditKind>('all');
  const deferred = useDeferredValue(query);
  const countId = useId();
  const number = useMemo(() => new Intl.NumberFormat(i18n.language), [i18n.language]);

  const kindLabel: Record<CreditKind, string> = {
    pictures: t('credits-kind-pictures', { defaultValue: 'Pictures' }),
    fonts: t('credits-kind-fonts', { defaultValue: 'Fonts' }),
    models: t('credits-kind-models', { defaultValue: '3D models' }),
    sounds: t('credits-kind-sounds', { defaultValue: 'Sounds' }),
    code: t('credits-kind-code', { defaultValue: 'Code' }),
    data: t('credits-kind-data', { defaultValue: 'Data and maps' }),
  };

  const totals = useMemo(() => {
    const out = new Map<CreditKind, number>();
    for (const row of CREDIT_ROWS) out.set(row.k, (out.get(row.k) ?? 0) + 1);
    return out;
  }, []);
  const kinds = CREDIT_KINDS.filter((k) => (totals.get(k) ?? 0) > 0);

  const matches = useMemo(() => {
    const terms = fold(deferred.trim()).split(/\s+/).filter(Boolean);
    const groups = new Map<CreditKind, CreditRow[]>();
    CREDIT_ROWS.forEach((row, i) => {
      if (kind !== 'all' && row.k !== kind) return;
      if (terms.length && !terms.every((term) => INDEX[i].includes(term))) return;
      groups.set(row.k, [...(groups.get(row.k) ?? []), row]);
    });
    return groups;
  }, [deferred, kind]);
  const shown = [...matches.values()].reduce((sum, rows) => sum + rows.length, 0);

  return (
    <PageLayout
      title={t('credits-title', { defaultValue: 'Credits' })}
      description={t('credits-description', {
        defaultValue:
          'The pictures, fonts, sounds and code by other people that this site uses, with their authors and licences.',
      })}
    >
      <div className="credits" data-slot="credits">
        <div className="credits__controls">
          <SearchField
            value={query}
            onValueChange={setQuery}
            aria-label={t('credits-search-label', { defaultValue: 'Search credits' })}
            aria-describedby={countId}
            placeholder={t('credits-search-hint', { defaultValue: 'Work, author or licence' })}
            containerClassName="credits__search"
            className="credits__search-input"
          />
          <p id={countId} className="credits__count" aria-live="polite">
            <bdi>
              {t('credits-count', {
                count: shown,
                n: number.format(shown),
                defaultValue_one: '{{n}} work',
                defaultValue: '{{n}} works',
              })}
            </bdi>
          </p>
        </div>

        <FilterChips
          aria-label={t('credits-kind-filter', { defaultValue: 'Kind of work' })}
          value={kind}
          onChange={(id) => setKind(id as 'all' | CreditKind)}
          className="credits__kinds"
          chips={[
            {
              id: 'all',
              label: t('credits-kind-all', { defaultValue: 'All' }),
              count: CREDIT_ROWS.length,
            },
            ...kinds.map((k) => ({ id: k, label: kindLabel[k], count: totals.get(k) })),
          ]}
        />

        {shown === 0 ? (
          <EmptyState
            title={t('credits-empty-title', { defaultValue: 'No credits match' })}
            description={t('credits-empty-body', {
              defaultValue: 'Try a shorter word, or a different kind of work.',
            })}
          />
        ) : (
          kinds
            .filter((k) => matches.has(k))
            .map((k) => {
              const rows = matches.get(k) ?? [];
              return (
                <section key={k} className="credits__group" aria-labelledby={`credits-${k}`}>
                  <h2 id={`credits-${k}`} className="credits__group-title">
                    <span>{kindLabel[k]}</span>
                    <span className="credits__group-count">{number.format(rows.length)}</span>
                  </h2>
                  <ul className="credits__list">
                    {rows.map((row) => (
                      <CreditItem key={`${row.r}:${row.n}:${row.a}:${row.u ?? ''}`} row={row} />
                    ))}
                  </ul>
                </section>
              );
            })
        )}

        <section className="credits__records" aria-labelledby="credits-records">
          <h2 id="credits-records" className="credits__group-title">
            {t('credits-records-title', { defaultValue: 'The records' })}
          </h2>
          <p className="credits__note">
            {t('credits-records-body', {
              defaultValue:
                'Each row comes from a record kept beside the files, with the date it was taken and what was changed. Some records are written as prose and are only here in full.',
            })}
          </p>
          <ul className="credits__record-list">
            {CREDIT_RECORDS.map((record) => (
              <li key={record}>
                <a href={`${REPO}${record}`} className="credits__record" rel="noopener" target="_blank">
                  <bdi>{record}</bdi>
                </a>
              </li>
            ))}
          </ul>
        </section>
      </div>
    </PageLayout>
  );
}

function CreditItem({ row }: { row: CreditRow }) {
  const { t } = useTranslation('pages');
  const licenceUrl = licencePage(row);
  return (
    <li className="credits__row rule-row">
      <p className="credits__name" dir="auto">
        {row.n}
      </p>
      <div className="credits__meta">
        {row.a ? (
          <span className="credits__author" dir="auto">
            {row.a}
          </span>
        ) : null}
        <span className="credits__links">
          {licenceUrl ? (
            <a href={licenceUrl} className="credits__link" rel="noopener license" target="_blank">
              <bdi>{row.l}</bdi>
            </a>
          ) : (
            <span className="credits__licence">
              <bdi>{row.l}</bdi>
            </span>
          )}
          {row.u ? (
            <a
              href={row.u}
              className="credits__link"
              rel="noopener"
              target="_blank"
              aria-label={t('credits-source-label', { defaultValue: 'Source of {{name}}', name: row.n })}
            >
              {t('credits-source', { defaultValue: 'Source' })}
              <ArrowUpRight aria-hidden className="credits__arrow" />
            </a>
          ) : null}
        </span>
      </div>
    </li>
  );
}
