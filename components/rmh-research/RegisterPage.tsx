/**
 * /rmh-research/authors: the researchers whose r-index has been measured here, highest first, on paper. A field in the
 * placard finds anyone (it is the search with `kind=authors`), a pick narrows the measured list to one field, and each
 * row opens the researcher's own sheet. The list calls order by r and take no other order, so the order is stated and
 * not offered.
 */
import { getRouteApi, useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { registerQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { Act, Pick } from './paper/controls';
import { AskField } from './paper/AskField';
import { Empty, Failed, Loading, Pager, PersonRow, Rows } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { useFig } from './fig';
import { useFieldNames } from './labels';

const route = getRouteApi('/rmh-research/authors/');

export default function RegisterPage() {
  const { t } = useTranslation('c-rmh-research');
  const s = route.useSearch();
  const navigate = useNavigate();
  const names = useFieldNames();
  const fig = useFig();
  const page = s.page ?? 1;
  const reg = useQuery(registerQueryOptions(s.field, page));
  const pages = reg.data ? Math.min(50, Math.ceil(reg.data.total / reg.data.perPage)) : 0;
  const fieldName = s.field ? names.field(s.field) : '';

  const setField = (v: number | undefined) =>
    void navigate({ to: '/rmh-research/authors', search: v && v >= 11 && v <= 36 ? { field: v } : {} });
  const find = (
    <Act to="/rmh-research/search" search={{ kind: 'authors' }}>
      {t('pp-rg-find-act', { defaultValue: 'Find a researcher' })}
    </Act>
  );

  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-rg-kind', { defaultValue: 'Researchers' })}
        title={t('pp-rg-title', { defaultValue: 'Researchers' })}
        typed={reg.data ? t('pp-rg-typed', { defaultValue: '{{n}} measured', n: fig(reg.data.total) }) : undefined}
      />
      <div className="pp-rg-find">
        <AskField variant="page" authors hash="r-index" label={t('pp-rg-find', { defaultValue: 'Find a researcher' })} />
      </div>

      <Part label={t('pp-rg-field', { defaultValue: 'Field' })} id="field">
        <Pick
          label={t('pp-rg-field-label', { defaultValue: 'Measured researchers in' })}
          hideLabel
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
        </Pick>
      </Part>

      <Part label={t('pp-rg-measured', { defaultValue: 'Measured' })} id="measured" wide>
        <p className="pp-note">{t('pp-rg-order', { defaultValue: 'Highest r-index first.' })}</p>
        {reg.isPending ? (
          <Loading lines={6} />
        ) : reg.isError ? (
          <Failed onRetry={() => void reg.refetch()}>{t('pp-rg-failed', { defaultValue: 'The list of researchers did not load.' })}</Failed>
        ) : reg.data.entries.length === 0 ? (
          <Empty act={find}>
            {s.field
              ? t('pp-rg-empty-field', { defaultValue: 'Nobody measured in {{field}} yet.', field: fieldName })
              : t('pp-rg-empty', { defaultValue: 'Nobody measured in this field yet.' })}
          </Empty>
        ) : (
          <>
            <Rows ordered numbered label={t('pp-rg-measured', { defaultValue: 'Measured' })}>
              {reg.data.entries.map((e, i) => (
                <PersonRow
                  key={e.id}
                  n={fig((page - 1) * reg.data.perPage + i + 1)}
                  name={e.name}
                  link={{ to: '/rmh-research/authors/$authorId', params: { authorId: e.id }, hash: 'r-index' }}
                  institution={e.institution}
                  line={[
                    `r ${fig(e.r)}`,
                    e.h != null ? `h ${fig(e.h)}` : null,
                    t('pp-works-count', { defaultValue: '{{n}} works', n: fig(e.works) }),
                    e.field ? names.field(e.field) : null,
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                />
              ))}
            </Rows>
            {pages > 1 ? (
              <Pager
                page={page}
                pages={pages}
                previous={page > 1 ? { to: '/rmh-research/authors', search: { ...s, page: page - 1 > 1 ? page - 1 : undefined } } : null}
                next={page < pages ? { to: '/rmh-research/authors', search: { ...s, page: page + 1 } } : null}
              />
            ) : null}
          </>
        )}
      </Part>
    </SheetBody>
  );
}
