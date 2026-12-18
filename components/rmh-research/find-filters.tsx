/**
 * The filters beside the results, on paper: what is shown (papers or researchers), the order, the years with a figure
 * of their counts, the type, the field, open access, the institutions the papers are from, and the index. Each is a
 * choice that is an address (a link, so it works before the page hydrates and Back undoes it) or a field that writes
 * one. What is on is said in words and weight, and each count says what it is of.
 */
import { useEffect, useState, type FormEvent } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import type { FindResponse } from '@/lib/rmh-research/find.contract';
import type { ResearchSearch, ResearchType } from '@/lib/rmh-research/params';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { INDEX_IDS, SORTS_BY_SOURCE, SOURCES, TYPES_BY_SOURCE, typeFor, type SearchSource, type TypeFilter } from '@/lib/rmh-research/scholar/sources';
import type { WorkSearchResult, WorkSort } from '@/lib/rmh-research/scholar/types';
import { useFig } from './fig';
import {
  clearFilters,
  inferredOf,
  removeFilter,
  setFilter,
  sortsFor,
  sortSearch,
  toPapers,
  toResearchers,
  withKey,
  withSource,
  yearBuckets,
  yearsSearch,
  type FacetGroup,
  type FilterView,
} from './find-view';
import { useFindTypeNames, useSortNames } from './find-read';
import { useFieldNames } from './labels';
import { Act, Check, Choice, Field, Pick } from './paper/controls';
import { Bars } from './paper/lists';

const NS = 'c-rmh-research';
const SEARCH = '/rmh-research/search';
/** Options shown before the rest fold away. */
const SHOWN = 6;
const YEAR_MIN = 1500;
const YEAR_MAX = 2100;

const link = (search: ResearchSearch) => ({ to: SEARCH, search });

function group(groups: readonly FacetGroup[], key: FacetGroup['key']): FacetGroup | undefined {
  return groups.find((g) => g.key === key);
}

/** A year typed in a number field: a whole year in range, or nothing. */
function yearOf(raw: string): number | undefined {
  const n = Number(raw.trim());
  return raw.trim() !== '' && Number.isInteger(n) && n >= YEAR_MIN && n <= YEAR_MAX ? n : undefined;
}

/** From and To, applied on Enter or when the field is left, with the counts of the years under them. */
/** A phone or a touch screen: fewer, wider year bars, so each link is a 44px target. */
function useFewBars(): boolean {
  const [few, setFew] = useState(false);
  useEffect(() => {
    const query = window.matchMedia('(max-width: 640px), (pointer: coarse)');
    const read = () => setFew(query.matches);
    read();
    query.addEventListener('change', read);
    return () => query.removeEventListener('change', read);
  }, []);
  return few;
}

function Years({ s, find, filters, data }: { s: ResearchSearch; find: FindResponse | null; filters: FilterView | null; data: WorkSearchResult | null }) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate();
  const fig = useFig();
  const values = filters ? filters.years.values : (data?.years ?? []);
  const from = find ? (find.filters.from ?? undefined) : s.from;
  const to = find ? (find.filters.to ?? undefined) : s.to;
  const scope = filters ? filters.years.scope : data?.yearsScope === 'results' ? 'results' : 'index';
  const inWords = filters?.years.inWords ?? false;
  const [text, setText] = useState({ from: from == null ? '' : String(from), to: to == null ? '' : String(to) });
  const buckets = yearBuckets(values, new Date().getUTCFullYear(), useFewBars() ? 6 : undefined);
  if (buckets.length < 2 && from == null && to == null) return null;

  const apply = (next: { from: string; to: string }) => {
    let a = yearOf(next.from);
    let b = yearOf(next.to);
    if (a != null && b != null && a > b) [a, b] = [b, a];
    if (a === from && b === to) return;
    void navigate({ to: SEARCH, search: find ? yearsSearch(s, find.filters, a, b, inWords) : withKey(s, { from: a, to: b }) });
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    apply(text);
  };
  const barSearch = (a: number, b: number) => (find ? setFilter(s, 'years', { from: a, to: b }) : withKey(s, { from: a, to: b }));
  const caption =
    scope === 'index'
      ? t('pp-sr-years-cap-index', { defaultValue: 'Papers by year, counted over all results.' })
      : t('pp-sr-years-cap-results', { defaultValue: 'Papers by year, counted over the papers shown.' });
  return (
    <fieldset className="pp-sr-group">
      <legend className="pp-sr-legend">{t('rr-find-k-years', { defaultValue: 'Years' })}</legend>
      <form className="pp-sr-years" onSubmit={submit}>
        <Field
          label={t('pp-sr-from', { defaultValue: 'From' })}
          look="short"
          type="number"
          inputMode="numeric"
          min={YEAR_MIN}
          max={YEAR_MAX}
          value={text.from}
          onChange={(e) => setText({ ...text, from: e.target.value })}
          onBlur={() => apply(text)}
        />
        <Field
          label={t('pp-sr-to', { defaultValue: 'To' })}
          look="short"
          type="number"
          inputMode="numeric"
          min={YEAR_MIN}
          max={YEAR_MAX}
          value={text.to}
          onChange={(e) => setText({ ...text, to: e.target.value })}
          onBlur={() => apply(text)}
        />
        <button type="submit" className="pp-vh">
          {t('pp-sr-apply-years', { defaultValue: 'Apply years' })}
        </button>
      </form>
      {buckets.length >= 2 ? (
        <Bars
          layout="up"
          unit={t('pp-sr-papers', { defaultValue: 'Papers' })}
          labelHeading={t('rr-find-k-years', { defaultValue: 'Years' })}
          caption={caption}
          format={fig}
          series={[
            {
              name: t('pp-sr-papers', { defaultValue: 'Papers' }),
              values: buckets.map((b) => ({ label: b.label, value: b.count, link: link(barSearch(b.from, b.to)) })),
            },
          ]}
        />
      ) : null}
      {from != null || to != null ? (
        <div>
          <Act to={SEARCH} search={find ? yearsSearch(s, find.filters, undefined, undefined, inWords) : withKey(s, { from: undefined, to: undefined })}>
            {t('pp-sr-clear-years', { defaultValue: 'Clear years' })}
          </Act>
        </div>
      ) : null}
    </fieldset>
  );
}

/** A list of checks from one group of the answer's facets, six first and the rest on request. */
function Facets({ g, label, name }: { g: FacetGroup; label: string; name: (id: string, given: string | null) => string }) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate();
  const fig = useFig();
  const [all, setAll] = useState(false);
  const shown = all ? g.options : g.options.slice(0, SHOWN);
  const hidden = g.options.length - shown.length;
  return (
    <fieldset className="pp-sr-group">
      <legend className="pp-sr-legend">{label}</legend>
      {g.scope ? (
        <p className="pp-sr-scope">
          {g.scope === 'index'
            ? t('rr-find-scope-index', { defaultValue: 'Counts of all results' })
            : t('rr-find-scope-results', { defaultValue: 'Counts of the papers shown' })}
        </p>
      ) : null}
      <div className="pp-sr-checklist">
        {shown.map((o) => (
          <Check
            key={o.id}
            checked={o.on}
            onChange={() => void navigate({ to: SEARCH, search: o.search })}
            label={
              <bdi dir="auto" className="pp-sr-part">
                {name(o.id, o.name)}
              </bdi>
            }
            count={o.count != null ? fig(o.count) : undefined}
          />
        ))}
      </div>
      {hidden > 0 ? (
        <div>
          <Act onClick={() => setAll(true)}>{t('rr-find-co-more', { defaultValue: '{{n}} more', n: hidden })}</Act>
        </div>
      ) : null}
    </fieldset>
  );
}

export interface FindFiltersProps {
  s: ResearchSearch;
  /** The understood answer; null when the plain search answered instead. */
  find: FindResponse | null;
  filters: FilterView | null;
  data: WorkSearchResult | null;
  /** The index can be chosen only for a search by words: a list filtered by a researcher or an institution is OpenAlex's. */
  byWords: boolean;
}

export function FindFilters({ s, find, filters, data, byWords }: FindFiltersProps) {
  const { t } = useTranslation(NS);
  const navigate = useNavigate();
  const fig = useFig();
  const sortNames = useSortNames();
  const typeName = useFindTypeNames();
  const fieldNames = useFieldNames();
  const papers = s.kind !== 'authors';
  const source: SearchSource = find?.filters.source ?? s.source ?? 'all';
  const inferred = find ? inferredOf(find) : [];
  const go = (search: ResearchSearch) => void navigate({ to: SEARCH, search });
  const yearsFrom = find ? find.filters.from : s.from;
  const yearsTo = find ? find.filters.to : s.to;

  const show = (
    <Choice
      label={t('pp-sr-show', { defaultValue: 'Show' })}
      layout="column"
      value={papers ? 'works' : 'authors'}
      options={[
        { value: 'works', label: t('rr-sr-papers', { defaultValue: 'Papers' }), link: link(toPapers(s)) },
        { value: 'authors', label: t('rr-sr-people', { defaultValue: 'Researchers' }), link: link(toResearchers(s)) },
      ]}
    />
  );
  if (!papers) return <div className="pp-sr-filters-in">{show}</div>;

  const sort: WorkSort = find ? find.filters.sort : (s.sort ?? 'relevance');
  const sorts = find ? sortsFor(find.filters) : SORTS_BY_SOURCE[source];
  const typeGroup = filters ? group(filters.groups, 'type') : undefined;
  const plainTypes = TYPES_BY_SOURCE[source];
  const currentField = find ? (find.filters.field?.id ?? 0) : (s.field ?? 0);
  const oaOn = find ? find.filters.oa : s.oa === '1';
  const institutions = filters ? group(filters.groups, 'institution') : undefined;
  const author = filters ? group(filters.groups, 'author') : undefined;
  const venue = filters ? group(filters.groups, 'venue') : undefined;
  const any = (filters?.on ?? 0) > 0 || sort !== 'relevance' || source !== 'all' || (!find && (!!s.type || !!s.field || !!s.oa || s.from != null || s.to != null));

  return (
    <div className="pp-sr-filters-in">
      {show}
      <Choice
        label={t('pp-sr-sort', { defaultValue: 'Sort' })}
        layout="column"
        value={sort}
        options={sorts.map((o) => ({
          value: o,
          label: sortNames[o],
          link: link(find ? sortSearch(s, find.filters, o) : withKey(s, { sort: o === 'relevance' ? undefined : o })),
        }))}
      />
      <Years key={`${yearsFrom ?? ''}-${yearsTo ?? ''}`} s={s} find={find} filters={filters} data={data} />
      {typeGroup ? (
        <Choice
          label={t('rr-sr-type', { defaultValue: 'Type' })}
          layout="column"
          value={typeGroup.options.find((o) => o.on)?.id ?? 'any'}
          options={typeGroup.options.map((o) => ({ value: o.id, label: typeName(o.id), link: link(o.search), count: o.count != null ? fig(o.count) : undefined }))}
        />
      ) : !find && plainTypes.length > 1 ? (
        <Choice
          label={t('rr-sr-type', { defaultValue: 'Type' })}
          layout="column"
          value={s.type === 'review' ? 'any' : typeFor(source, s.type ?? 'any')}
          options={plainTypes.map((ty: TypeFilter) => ({
            value: ty,
            label: typeName(ty),
            link: link(withKey(s, { type: ty === 'any' ? undefined : (ty as ResearchType) })),
          }))}
        />
      ) : null}
      {source === 'all' || source === 'openalex' ? (
        <Pick
          label={t('rr-sr-field', { defaultValue: 'Field' })}
          value={currentField}
          onChange={(e) => {
            const id = Number(e.target.value);
            go(id ? setFilter(s, 'field', { field: id }) : removeFilter(s, 'field', inferred));
          }}
        >
          <option value={0}>{t('rr-sr-any-field', { defaultValue: 'Any field' })}</option>
          {DOMAINS.map((d) => (
            <optgroup key={d.id} label={fieldNames.domain(d.id)}>
              {fieldsInDomain(d.id).map((f) => (
                <option key={f.id} value={f.id}>
                  {fieldNames.field(f.id)}
                </option>
              ))}
            </optgroup>
          ))}
        </Pick>
      ) : null}
      <fieldset className="pp-sr-group">
        <legend className="pp-sr-legend">{t('pp-sr-open-access', { defaultValue: 'Open access' })}</legend>
        <Check
          checked={oaOn}
          onChange={() => go(oaOn ? removeFilter(s, 'oa', inferred) : setFilter(s, 'oa', { oa: '1' }))}
          label={t('pp-sr-free-only', { defaultValue: 'Free to read only' })}
        />
      </fieldset>
      {institutions ? (
        <Facets
          g={institutions}
          label={t('rr-find-k-institution', { defaultValue: 'Institution' })}
          name={(id, given) => given ?? id}
        />
      ) : null}
      {author ? <Facets g={author} label={t('rr-find-k-person', { defaultValue: 'Researcher' })} name={(id, given) => given ?? id} /> : null}
      {venue ? <Facets g={venue} label={t('rr-find-k-venue', { defaultValue: 'Journal' })} name={(id, given) => given ?? id} /> : null}
      {byWords ? (
        <Choice
          label={t('pp-sr-index', { defaultValue: 'Index' })}
          layout="column"
          value={source}
          options={[
            { value: 'all' as SearchSource, label: t('rr-src-all', { defaultValue: 'All indexes' }), link: link(withSource(s, 'all')) },
            ...INDEX_IDS.map((id) => ({ value: id as SearchSource, label: SOURCES[id].name, link: link(withSource(s, id)) })),
          ]}
        />
      ) : null}
      {any ? (
        <div>
          <Act to={SEARCH} search={clearFilters(s, find)}>
            {t('pp-sr-clear-filters', { defaultValue: 'Clear filters' })}
          </Act>
        </div>
      ) : null}
    </div>
  );
}
