/**
 * The filters beside the results, from `filterView`: type, open access, field, institution, and the researcher and
 * journal when one is applied. Each option is a link to the address with it applied (or, when it is on, removed), so
 * the lists work before the page hydrates. An option that is on says so in words and weight, and each list says what
 * its counts are of: every matching work, or only the papers on the page.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { FacetGroup, FacetOption } from './find-view';
import { useFindTypeNames } from './find-read';
import { useFieldNames } from './labels';
import { formatFigure } from './notation';

const NS = 'c-rmh-research';
/** Options shown before the rest fold away. */
const SHOWN = 6;

function useGroupNames(): Record<FacetGroup['key'], string> {
  const { t } = useTranslation(NS);
  return {
    type: t('rr-sr-type', { defaultValue: 'Type' }),
    oa: t('rr-find-k-oa', { defaultValue: 'Access' }),
    field: t('rr-sr-field', { defaultValue: 'Field' }),
    institution: t('rr-find-k-institution', { defaultValue: 'Institution' }),
    author: t('rr-find-k-person', { defaultValue: 'Researcher' }),
    venue: t('rr-find-k-venue', { defaultValue: 'Journal' }),
  };
}

function Option({ group, o }: { group: FacetGroup['key']; o: FacetOption }) {
  const { t, i18n } = useTranslation(NS);
  const typeName = useFindTypeNames();
  const fields = useFieldNames();
  const name =
    group === 'type'
      ? typeName(o.id)
      : group === 'oa'
        ? t('rr-oa', { defaultValue: 'Open access' })
        : group === 'field'
          ? fields.field({ id: Number(o.id), name: o.name ?? o.id })
          : (o.name ?? o.id);
  // "Any type" is the list's off position: when it is on there is nothing to remove.
  const fixed = group === 'type' && o.id === 'any' && o.on;
  const count = o.count != null ? <span className="sr-fc-n rr-num">{formatFigure(o.count, i18n.language)}</span> : null;
  if (fixed) {
    return (
      <li className="sr-fc-row" data-on="">
        <span className="sr-fc-a" aria-current="true">
          <span className="sr-fc-name">{name}</span>
        </span>
      </li>
    );
  }
  return (
    <li className="sr-fc-row" data-on={o.on ? '' : undefined}>
      <Link
        to="/rmh-research/search"
        search={o.search}
        // Exact: a link that removes a filter is a part of this address, and must not be marked as the current page.
        activeOptions={{ exact: true }}
        className="sr-fc-a"
        aria-current={o.on ? 'true' : undefined}
        aria-label={o.on ? t('rr-find-remove-x', { defaultValue: 'Remove {{name}}', name }) : undefined}
      >
        <bdi dir="auto" className="sr-fc-name rr-src">
          {name}
        </bdi>
        {o.on ? <span className="sr-fc-x">{t('rr-find-remove', { defaultValue: 'Remove' })}</span> : count}
      </Link>
    </li>
  );
}

export function FindFilters({ groups }: { groups: readonly FacetGroup[] }) {
  const { t } = useTranslation(NS);
  const names = useGroupNames();
  if (!groups.length) return null;
  return (
    <div className="sr-fc">
      {groups.map((g) => {
        const first = g.options.slice(0, SHOWN);
        const rest = g.options.slice(SHOWN);
        return (
          <section key={g.key} className="sr-fc-group" aria-labelledby={`sr-fc-${g.key}`}>
            <h3 className="sr-legend" id={`sr-fc-${g.key}`}>
              {names[g.key]}
            </h3>
            {g.scope ? (
              <p className="sr-fc-scope">
                {g.scope === 'index'
                  ? t('rr-find-scope-index', { defaultValue: 'Counts of all results' })
                  : t('rr-find-scope-results', { defaultValue: 'Counts of the papers shown' })}
              </p>
            ) : null}
            <ul className="sr-fc-list">
              {first.map((o) => (
                <Option key={o.id} group={g.key} o={o} />
              ))}
            </ul>
            {rest.length ? (
              <details className="sr-fc-more">
                <summary className="rr-xword">{t('rr-find-co-more', { defaultValue: '{{n}} more', n: rest.length })}</summary>
                <ul className="sr-fc-list">
                  {rest.map((o) => (
                    <Option key={o.id} group={g.key} o={o} />
                  ))}
                </ul>
              </details>
            ) : null}
          </section>
        );
      })}
    </div>
  );
}
