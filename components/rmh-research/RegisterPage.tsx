/**
 * /rmh-research/authors, the register: a concept page (kind F(ξ)), "researchers with a measured r-index". Its
 * condition tree states the concept; the field condition is a branch on the existing `field` parameter, chosen in
 * the reader's pencil and dropped with Drop. Under the 4px rule, its number first, then each researcher as a function
 * line r( name ) = value with h and the institution as found, its value drawn on one linear scale. The register call
 * orders by r and takes no other order, so the order is stated and not offered.
 */
import type { CSSProperties } from 'react';
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { registerQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { useFieldNames } from './labels';
import { Branch, formatFigure, KindMark, Measure, Tee, Tree } from './notation';
import { useArrival } from './arrive';
import { LedgerSkeleton, Pager, SourceError } from './rows';
import { Composer } from './Composer';
import { Plate } from './Plate';

const route = getRouteApi('/rmh-research/authors/');

export default function RegisterPage() {
  const { t, i18n } = useTranslation('c-rmh-research');
  const s = route.useSearch();
  const navigate = useNavigate();
  const names = useFieldNames();
  const fig = (n: number) => formatFigure(n, i18n.language);
  const page = s.page ?? 1;
  const reg = useQuery(registerQueryOptions(s.field, page));
  const arrive = useArrival(!reg.isPending);
  const pages = reg.data ? Math.min(50, Math.ceil(reg.data.total / reg.data.perPage)) : 0;
  const fieldName = s.field ? names.field(s.field) : '';
  const base = Math.max(1, ...(reg.data?.entries ?? []).map((e) => e.r));
  const total = reg.data?.total ?? 0;

  const setField = (v: number | undefined) =>
    void navigate({ to: '/rmh-research/authors', search: v && v >= 11 && v <= 36 ? { field: v } : {} });

  const fieldSelect = (
    <select
      id="rg-field"
      className="rr-arg rg-field-arg"
      value={s.field ?? ''}
      onChange={(e) => setField(Number(e.target.value) || undefined)}
    >
      <option value="">{t('rr-sr-any-field', { defaultValue: 'Any field' })}</option>
      {DOMAINS.map((d) => (
        <optgroup key={d.id} label={names.domain(d.id)}>
          {fieldsInDomain(d.id).map((f) => (
            <option key={f.id} value={f.id}>
              {names.field(f.id)}
            </option>
          ))}
        </optgroup>
      ))}
    </select>
  );

  return (
    <div className="rg">
      <header className="rr-wrap rg-top">
        <KindMark kind="concept" detail={t('rr-rg-kind', { defaultValue: 'the register' })} />
        <h1 className="rr-h1 rg-title">{t('rr-rg-h1', { defaultValue: 'The register' })}</h1>
        <div className="rg-concept">
          <p className="rg-concept-head">
            <Tee />
            <span>{t('rr-rg-concept', { defaultValue: 'researchers' })}</span>
          </p>
          <Tree className="rg-conds" aria-label={t('rr-rg-conds', { defaultValue: 'Its conditions' })}>
            <Branch>
              <span className="rg-cond">
                <span className="rg-cond-lab">{t('rr-rg-cond-measured', { defaultValue: 'with a measured r-index' })}</span>
              </span>
            </Branch>
            <Branch pending={!s.field}>
              <span className="rg-cond">
                <span className="rg-cond-lab">
                  <label htmlFor="rg-field" className="rg-pre">
                    {t('rr-rg-cond-in', { defaultValue: 'in' })}
                  </label>
                  {fieldSelect}
                </span>
                {s.field ? (
                  <button
                    type="button"
                    className="rg-drop"
                    aria-label={t('rr-rg-drop-field', { defaultValue: 'Drop the condition in {{field}}', field: fieldName })}
                    onClick={() => setField(undefined)}
                  >
                    {t('rr-rg-drop', { defaultValue: 'Drop' })}
                  </button>
                ) : null}
              </span>
            </Branch>
          </Tree>
        </div>
        <div className="rg-find">
          <p className="rr-label">{t('rr-rg-find', { defaultValue: 'Find someone to measure' })}</p>
          <Composer keep={{ kind: 'authors' }} />
        </div>
        <Plate placement="register" className="rg-plate" />
      </header>

      <section className="rr-wrap rg-ext" aria-labelledby="rg-n" aria-busy={reg.isPending}>
        <header className="rg-ext-head">
          <h2 id="rg-n" className="rr-h2">
            {reg.isPending || reg.isError
              ? t('rr-rg-n-pending', { defaultValue: 'Researchers that fall under it' })
              : total === 1
                ? t('rr-rg-n-one', { defaultValue: '1 researcher falls under it' })
                : t('rr-rg-n', { defaultValue: '{{n}} researchers fall under it', n: fig(total) })}
          </h2>
          <p className="rg-order">{t('rr-rg-order', { defaultValue: 'ordered by r, highest first' })}</p>
        </header>

        {reg.isPending ? (
          <LedgerSkeleton rows={6} />
        ) : reg.isError ? (
          <SourceError onRetry={() => void reg.refetch()} />
        ) : reg.data.entries.length === 0 ? (
          <div className="rr-empty">
            <p className="rr-empty-title">{t('rr-rg-empty-2', { defaultValue: 'Nobody here yet.' })}</p>
            <p className="rr-mute">{t('rr-rg-empty-help-2', { defaultValue: 'Open a researcher and measure them.' })}</p>
            <Link to="/rmh-research/r-index" hash="rx-arg" className="rr-link rg-empty-link">
              {t('rr-rg-empty-cta', { defaultValue: 'Measure someone' })}
            </Link>
          </div>
        ) : (
          <>
            <ol className={`rg-list rr-draw ${arrive}`} start={(page - 1) * reg.data.perPage + 1}>
              {reg.data.entries.map((e, i) => {
                const rank = (page - 1) * reg.data.perPage + i + 1;
                return (
                  <li key={e.id} className="rg-line" style={{ '--i': String(i) } as CSSProperties}>
                    <span className="rg-rank rr-num" aria-hidden="true">
                      {fig(rank)}
                    </span>
                    <p className="rg-fn" dir="ltr">
                      <span className="rr-formula rg-sym" aria-hidden="true">
                        r(
                      </span>
                      <span className="rr-vh">{t('rr-rg-line-of', { defaultValue: 'r-index of' })} </span>
                      <Link to="/rmh-research/r-index" search={{ id: e.id }} className="rg-name">
                        <bdi dir="auto">{e.name}</bdi>
                      </Link>
                      <span className="rr-formula rg-sym" aria-hidden="true">
                        ) =
                      </span>
                      <span className="rr-vh"> {t('rr-rg-line-is', { defaultValue: 'is' })} </span>
                      <span className="rg-r rr-num">{fig(e.r)}</span>
                    </p>
                    <Measure value={e.r} base={base} label={e.name} showValue={false} order={i} className="rg-measure" />
                    <p className="rg-meta">
                      {e.h != null ? (
                        <bdi dir="ltr" className="rg-nowrap">
                          <span className="rr-formula">h</span> = <span className="rr-num">{fig(e.h)}</span>
                        </bdi>
                      ) : null}
                      {e.institution ? <bdi dir="auto">{e.institution}</bdi> : null}
                      {e.field ? <span>{names.field(e.field)}</span> : null}
                      <Link to="/rmh-research/authors/$authorId" params={{ authorId: e.id }} className="rr-link">
                        {t('rr-rg-their-page', { defaultValue: 'Their page' })}
                      </Link>
                    </p>
                  </li>
                );
              })}
            </ol>
            <Pager
              page={page}
              pages={pages}
              prev={
                page > 1 ? (
                  <Link to="/rmh-research/authors" search={{ ...s, page: page - 1 > 1 ? page - 1 : undefined }} className="rr-btn">
                    {t('rr-prev', { defaultValue: 'Previous' })}
                  </Link>
                ) : (
                  <span />
                )
              }
              next={
                page < pages ? (
                  <Link to="/rmh-research/authors" search={{ ...s, page: page + 1 }} className="rr-btn">
                    {t('rr-next', { defaultValue: 'Next' })}
                  </Link>
                ) : (
                  <span />
                )
              }
            />
          </>
        )}
      </section>
    </div>
  );
}
