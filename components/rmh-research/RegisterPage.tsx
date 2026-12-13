/**
 * /rmh-research/authors: find any researcher, and the register of everyone whose r-index has been measured here,
 * highest first, filterable by field. A row joins the register when a reader measures someone.
 */
import { getRouteApi, Link, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { registerQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { Trail } from './chrome';
import { ArrowIcon } from './icons';
import { useFieldNames } from './labels';
import { FieldChip, LedgerSkeleton, Pager, SourceError } from './rows';
import { useArrival } from './arrive';
import { SearchBox } from './SearchBox';
import { useNumber } from './shared';

const route = getRouteApi('/rmh-research/authors/');

export default function RegisterPage() {
  const { t } = useTranslation('c-rmh-research');
  const s = route.useSearch();
  const navigate = useNavigate();
  const names = useFieldNames();
  const num = useNumber();
  const page = s.page ?? 1;
  const reg = useQuery(registerQueryOptions(s.field, page));
  const arrive = useArrival(!reg.isPending);
  const pages = reg.data ? Math.min(50, Math.ceil(reg.data.total / reg.data.perPage)) : 0;

  return (
    <div className="rr-wrap">
      <header className="rr-pagehead">
        <Trail steps={[{ label: t('rr-nav-researchers', { defaultValue: 'Researchers' }) }]} />
        <h1 className="rr-h1">
          {t('rr-rg-title', { defaultValue: 'Researchers' })} <span className="rr-tone">{t('rr-rg-title-2', { defaultValue: 'in every field' })}</span>
        </h1>
        <p className="rr-lede">
          {t('rr-rg-lede', {
            defaultValue: 'Find anyone who has published, by name or ORCID. Open them to read their papers and measure their r‑index.',
          })}
        </p>
        <SearchBox keep={{ kind: 'authors' }} />
      </header>

      <section className="rr-section--tight" aria-labelledby="rg-register">
        <header className="rg-head">
          <div>
            <p className="rr-label">{t('rr-rg-label', { defaultValue: 'The register' })}</p>
            <h2 id="rg-register" className="rr-h2">
              {t('rr-rg-register', { defaultValue: 'Everyone measured here, by r‑index' })}
            </h2>
          </div>
          <label className="rr-field rg-filter">
            <span className="rr-label">{t('rr-sr-field', { defaultValue: 'Field' })}</span>
            <select
              className="rr-select"
              value={s.field ?? ''}
              onChange={(e) => {
                const v = Number(e.target.value);
                void navigate({ to: '/rmh-research/authors', search: v >= 11 && v <= 36 ? { field: v } : {} });
              }}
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
          </label>
        </header>

        {reg.isPending ? (
          <LedgerSkeleton rows={6} />
        ) : reg.isError ? (
          <SourceError onRetry={() => void reg.refetch()} />
        ) : reg.data.entries.length === 0 ? (
          <div className="rr-empty">
            <p className="rr-empty-title">{t('rr-rg-empty', { defaultValue: 'Nobody here yet.' })}</p>
            <p className="rr-mute">
              {t('rr-rg-empty-help', { defaultValue: 'Open any researcher and measure their r‑index; they join the register when it finishes.' })}
            </p>
            <Link to="/rmh-research/r-index" className="rr-btn">
              {t('rr-home-r-cta', { defaultValue: 'Measure someone' })}
              <ArrowIcon />
            </Link>
          </div>
        ) : (
          <>
            <div className={`rr-table-wrap ${arrive}`} role="region" tabIndex={0} aria-label={t('rr-rg-title', { defaultValue: 'Researchers' })}>
              <table className="rg-table">
                <thead>
                  <tr>
                    <th scope="col" className="rg-rank">#</th>
                    <th scope="col">{t('rr-rg-name', { defaultValue: 'Researcher' })}</th>
                    <th scope="col" className="rg-field">{t('rr-sr-field', { defaultValue: 'Field' })}</th>
                    <th scope="col" className="rg-n">r</th>
                    <th scope="col" className="rg-n">h</th>
                    <th scope="col" className="rg-n rg-cites">{t('rr-unit-citations', { defaultValue: 'citations' })}</th>
                  </tr>
                </thead>
                <tbody>
                  {reg.data.entries.map((e, i) => (
                    <tr key={e.id} data-rr-in style={{ ['--i' as string]: i }}>
                      <td className="rg-rank rr-num">{(page - 1) * reg.data.perPage + i + 1}</td>
                      <th scope="row">
                        <Link to="/rmh-research/authors/$authorId" params={{ authorId: e.id }} className="rg-name rr-src">
                          {e.name}
                        </Link>
                        {e.institution ? <span className="rr-meta rr-src">{e.institution}</span> : null}
                      </th>
                      <td className="rg-field">
                        <FieldChip field={e.field} />
                      </td>
                      <td className="rg-n rg-r">{num(e.r)}</td>
                      <td className="rg-n">{e.h != null ? num(e.h) : '–'}</td>
                      <td className="rg-n rg-cites">{num(e.citations)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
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
                    <ArrowIcon />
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
