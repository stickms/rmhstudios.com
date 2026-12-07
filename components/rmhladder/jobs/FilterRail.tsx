/**
 * The ledger's filter rail: desks (presets), programme types, city, search, sort, pay floor and highest pay first.
 * Everything the old chip bar did, in a 15rem column that sticks beside the table; under 60rem it folds behind a
 * "Filters (n)" button. Search is debounced 300 ms into the URL; cities commit on blur or Enter.
 */
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { ArrowDownWideNarrow, SlidersHorizontal } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import type { ListJobsFilters } from '@/lib/rmhladder/server/queries';
import { Button } from '@/components/rmhladder/ui/button';
import { Checkbox } from '@/components/rmhladder/ui/checkbox';
import { Input } from '@/components/rmhladder/ui/input';
import { Select } from '@/components/rmhladder/ui/select';
import { PROGRAM_TYPES, programLabel } from './labels';

const PRESETS = ['new', 'finance', 'consulting', 'tech', 'expiring', 'remote', 'saved', 'ignored'] as const;
const FLOORS = [40_000, 60_000, 80_000, 100_000, 150_000];

function activeCount(search: ListJobsFilters): number {
  return (
    (search.preset ? 1 : 0) +
    (search.programTypes?.length ?? 0) +
    (search.cities?.length ? 1 : 0) +
    (search.q ? 1 : 0) +
    (search.minPay ? 1 : 0) +
    (search.sort && search.sort !== 'relevance' ? 1 : 0)
  );
}

export function FilterRail({
  search,
  onUpdate,
  showPersonalPresets,
  children,
}: {
  search: ListJobsFilters;
  onUpdate: (patch: Partial<ListJobsFilters>) => void;
  showPersonalPresets: boolean;
  /** The save-search control, shown to members under the filters. */
  children?: ReactNode;
}) {
  const { t } = useTranslation(['c-rmhladder', 'site', 'f-ladder-homes']);
  const panelId = useId();
  const [open, setOpen] = useState(false);

  // ── Search box (debounced) ────────────────────────────────────────
  const [inputValue, setInputValue] = useState(search.q ?? '');
  const isUserTypingRef = useRef(false);
  const isMountedRef = useRef(false);
  const onUpdateRef = useRef(onUpdate);
  useEffect(() => {
    onUpdateRef.current = onUpdate;
  });
  useEffect(() => {
    if (!isUserTypingRef.current) setInputValue(search.q ?? '');
  }, [search.q]);
  useEffect(() => {
    if (!isMountedRef.current) {
      isMountedRef.current = true;
      return;
    }
    if (!isUserTypingRef.current) return;
    const id = setTimeout(() => {
      isUserTypingRef.current = false;
      onUpdateRef.current({ q: inputValue || undefined });
    }, 300);
    return () => clearTimeout(id);
  }, [inputValue]);

  // ── City input (commit on blur / Enter) ───────────────────────────
  const [cityInput, setCityInput] = useState((search.cities ?? []).join(', '));
  useEffect(() => {
    setCityInput((search.cities ?? []).join(', '));
  }, [search.cities]);
  function commitCities(raw: string) {
    const cities = raw
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);
    onUpdate({ cities: cities.length ? cities : undefined });
  }

  function toggleProgramType(pt: string) {
    const current = search.programTypes ?? [];
    const next = current.includes(pt) ? current.filter((v) => v !== pt) : [...current, pt];
    onUpdate({ programTypes: next.length ? next : undefined });
  }

  const presetLabel = (value: (typeof PRESETS)[number]) => {
    switch (value) {
      case 'new':
        return t('jobs.preset.new', { ns: 'c-rmhladder', defaultValue: 'New this week' });
      case 'finance':
        return t('jobs.preset.finance', { ns: 'c-rmhladder', defaultValue: 'Finance' });
      case 'consulting':
        return t('jobs.preset.consulting', { ns: 'c-rmhladder', defaultValue: 'Consulting' });
      case 'tech':
        return t('jobs.preset.tech', { ns: 'c-rmhladder', defaultValue: 'Technology' });
      case 'expiring':
        return t('jobs.preset.expiring', { ns: 'c-rmhladder', defaultValue: 'Closing soon' });
      case 'remote':
        return t('jobs.preset.remote', { ns: 'c-rmhladder', defaultValue: 'Remote' });
      case 'saved':
        return t('jobs.preset.saved', { ns: 'c-rmhladder', defaultValue: 'Saved' });
      case 'ignored':
        return t('jobs.preset.ignored', { ns: 'c-rmhladder', defaultValue: 'Ignored' });
    }
  };

  const byPay = search.sort === 'pay';
  const n = activeCount(search);

  return (
    <aside className="lxl-rail" aria-label={t('ladder.jobFilters', { ns: 'site', defaultValue: 'Job filters' })}>
      <Button
        type="button"
        variant="default"
        className="lxl-rail__toggle"
        aria-expanded={open}
        aria-controls={panelId}
        onClick={() => setOpen((v) => !v)}
      >
        <SlidersHorizontal aria-hidden />
        {t('jobs.filtersButton', { ns: 'c-rmhladder', defaultValue: 'Filters ({{count}})', count: n })}
      </Button>

      <div id={panelId} className="lxl-rail__panel" data-open={open ? 'true' : 'false'} role="search">
        <fieldset className="lxl-set">
          <legend className="lxl-set__head">{t('jobs.desks', { ns: 'c-rmhladder', defaultValue: 'Desks' })}</legend>
          <div className="lxl-desks">
            {PRESETS.filter((value) => showPersonalPresets || (value !== 'saved' && value !== 'ignored')).map((value) => (
              <Button
                key={value}
                type="button"
                size="xs"
                variant="default"
                className="lxl-desk"
                aria-pressed={search.preset === value}
                onClick={() => onUpdate({ preset: search.preset === value ? undefined : value })}
              >
                {presetLabel(value)}
              </Button>
            ))}
          </div>
        </fieldset>

        <fieldset className="lxl-set">
          <legend className="lxl-set__head">
            {t('ladder.programTypes', { ns: 'site', defaultValue: 'Program types' })}
          </legend>
          <ul className="lxl-checks">
            {PROGRAM_TYPES.map((value) => (
              <li key={value}>
                <label className="lxl-check">
                  <Checkbox
                    checked={(search.programTypes ?? []).includes(value)}
                    onChange={() => toggleProgramType(value)}
                  />
                  <span>{programLabel(t, value)}</span>
                </label>
              </li>
            ))}
          </ul>
        </fieldset>

        <div className="lxl-set">
          <label className="lxl-set__head" htmlFor={`${panelId}-city`}>
            {t('jobs.city', { ns: 'c-rmhladder', defaultValue: 'City' })}
          </label>
          <Input
            id={`${panelId}-city`}
            type="text"
            placeholder={t('ladder.citiesPlaceholder', { ns: 'site', defaultValue: 'Cities (comma-separated)' })}
            value={cityInput}
            aria-label={t('ladder.filterCities', { ns: 'site', defaultValue: 'Filter by cities' })}
            onChange={(e) => setCityInput(e.target.value)}
            onBlur={(e) => commitCities(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') commitCities((e.target as HTMLInputElement).value);
            }}
          />
        </div>

        <div className="lxl-set">
          <label className="lxl-set__head" htmlFor={`${panelId}-q`}>
            {t('jobs.search', { ns: 'c-rmhladder', defaultValue: 'Search' })}
          </label>
          <Input
            id={`${panelId}-q`}
            type="search"
            placeholder={t('ladder.searchJobs', { ns: 'site', defaultValue: 'Search jobs or companies…' })}
            value={inputValue}
            aria-label={t('ladder.searchJobTitles', { ns: 'site', defaultValue: 'Search jobs, companies, and locations' })}
            onChange={(e) => {
              isUserTypingRef.current = true;
              setInputValue(e.target.value);
            }}
          />
        </div>

        <div className="lxl-set">
          <label className="lxl-set__head" htmlFor={`${panelId}-sort`}>
            {t('jobs.sort', { ns: 'c-rmhladder', defaultValue: 'Order' })}
          </label>
          <Select
            id={`${panelId}-sort`}
            value={search.sort ?? 'relevance'}
            aria-label={t('ladder.sortJobs', { ns: 'site', defaultValue: 'Sort jobs by' })}
            onChange={(e) => onUpdate({ sort: e.target.value as ListJobsFilters['sort'] })}
          >
            <option value="relevance">{t('ladder.relevance', { ns: 'site', defaultValue: 'Relevance' })}</option>
            <option value="posted">{t('ladder.posted', { ns: 'site', defaultValue: 'Posted' })}</option>
            <option value="deadline">{t('ladder.deadline', { ns: 'site', defaultValue: 'Deadline' })}</option>
            {search.sort === 'pay' && <option value="pay">{t('ladder.pay', { ns: 'site', defaultValue: 'Pay' })}</option>}
          </Select>
        </div>

        <div className="lxl-set">
          <label className="lxl-set__head" htmlFor={`${panelId}-pay`}>
            {t('jobs.payFloor', { ns: 'c-rmhladder', defaultValue: 'Pay' })}
          </label>
          <Select
            id={`${panelId}-pay`}
            value={String(search.minPay ?? '')}
            aria-label={t('pay-min-label', { ns: 'f-ladder-homes', defaultValue: 'Minimum annualized pay' })}
            onChange={(e) => onUpdate({ minPay: e.target.value ? Number(e.target.value) : undefined })}
          >
            <option value="">{t('pay-any', { ns: 'f-ladder-homes', defaultValue: 'Any pay' })}</option>
            {FLOORS.map((v) => (
              <option key={v} value={String(v)}>
                {t('pay-at-least', { ns: 'f-ladder-homes', defaultValue: 'At least ${{k}}k/yr', k: v / 1000 })}
              </option>
            ))}
          </Select>
          <Button
            type="button"
            size="sm"
            variant="default"
            className="lxl-paysort"
            aria-pressed={byPay}
            onClick={() => onUpdate({ sort: byPay ? undefined : 'pay' })}
          >
            <ArrowDownWideNarrow aria-hidden />
            {t('pay-sort', { ns: 'f-ladder-homes', defaultValue: 'Highest pay first' })}
          </Button>
          <p className="lxl-note">
            {t('pay-note', { ns: 'f-ladder-homes', defaultValue: 'Only postings that state their pay are filtered by it.' })}
          </p>
        </div>

        {children}
      </div>
    </aside>
  );
}
