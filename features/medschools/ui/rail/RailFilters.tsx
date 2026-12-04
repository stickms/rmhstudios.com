import { useEffect, useId, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { SlidersHorizontal } from 'lucide-react';
import { cn } from '@/lib/utils';
import type { MineChoice } from '../../engine/mine';
import { PROGRAM_KEYS, isAllPrograms, type ProgramKey } from '../../engine/programs';
import type { MedEventTypeId } from '../../medschools.contract';
import { MedButton } from '../controls/MedButton';
import { useMedLabels } from '../labels';
import { MineSelect } from '../MineSelect';
import { LIVE_EVENT_TYPES } from '../ProgramMultiSelect';
import { StatusIcon } from '../status/StatusIcon';
import { statusOfEvent } from '../status/status';
import type { useMineFilter } from '../useMineFilter';

/** A box toggled in a group that keeps at least one on, the group's own order kept whatever order it was pressed in. */
export function toggleKeepOne<V>(all: readonly V[], value: readonly V[], v: V): V[] {
  const on = value.includes(v);
  if (on && value.length <= 1) return [...value];
  const next = on ? value.filter((x) => x !== v) : [...value, v];
  return all.filter((x) => next.includes(x));
}

/** How many of the rail's three filters narrow the feed (the Filter button's count). */
export function railFiltersOn(types: readonly MedEventTypeId[], programs: readonly ProgramKey[], mine: MineChoice | null) {
  return (types.length < LIVE_EVENT_TYPES.length ? 1 : 0) + (isAllPrograms(programs) ? 0 : 1) + (mine ? 1 : 0);
}

/**
 * The rail's filters behind one button beside its search (owner 2026-12-04: "put in a 'filter' button popover to the
 * right of the search box"): the event types and the programs as checkboxes, "My schools" (signed in) as its select.
 * The button is round like the rail's other icon control and takes the ink fill, with the count, while a filter
 * narrows the feed, so a narrowed rail never looks like the whole feed. The panel is a non-modal dialog hanging under
 * the search row (absolute in the sticky header, never fixed), in the HTML while closed (`hidden`). Opening it moves
 * focus to its first box; Escape and Done close it and return focus to the button; a press outside closes it. The
 * select's list portals out of the panel, so a press or Escape inside that list belongs to the list, not here.
 */
export function RailFilters({
  types,
  onTypes,
  programs,
  onPrograms,
  mine,
  onMine,
}: {
  types: readonly MedEventTypeId[];
  onTypes: (next: MedEventTypeId[]) => void;
  programs: readonly ProgramKey[];
  onPrograms: (next: ProgramKey[]) => void;
  mine: ReturnType<typeof useMineFilter>;
  onMine: (next: MineChoice | null) => void;
}) {
  const { t } = useTranslation('medschools');
  const { eventLabel, programKeyLabel } = useMedLabels();
  const id = useId();
  const [open, setOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const on = railFiltersOn(types, programs, mine.signedIn ? mine.choice : null);

  useEffect(() => {
    if (!open) return;
    panelRef.current?.querySelector<HTMLElement>('input, button, [tabindex]')?.focus();
    // A portalled select list is outside the panel's DOM but part of it.
    const inList = (target: EventTarget | null) =>
      target instanceof Element && !!target.closest('[role="listbox"], [data-radix-popper-content-wrapper]');
    const onDown = (e: PointerEvent) => {
      if (wrapRef.current?.contains(e.target as Node) || inList(e.target)) return;
      setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || inList(e.target)) return;
      setOpen(false);
      buttonRef.current?.focus();
    };
    document.addEventListener('pointerdown', onDown);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('pointerdown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  const label = t('rail-filters-label', { defaultValue: 'Filters' });
  const name = on > 0 ? t('rail-filters-on', { defaultValue: 'Filters, {{n}} on', n: on }) : label;
  const close = () => {
    setOpen(false);
    buttonRef.current?.focus();
  };

  return (
    <div ref={wrapRef} className="medapp-railfilter">
      <button
        ref={buttonRef}
        type="button"
        className={cn('medapp-round', on > 0 && 'medapp-round--current medapp-railfilter__on')}
        aria-label={name}
        title={name}
        aria-expanded={open}
        aria-controls={`${id}-panel`}
        aria-haspopup="dialog"
        onClick={() => setOpen((o) => !o)}
      >
        <SlidersHorizontal aria-hidden="true" className="size-4" />
        {on > 0 ? (
          <span aria-hidden="true">{on}</span>
        ) : null}
      </button>
      <div
        ref={panelRef}
        id={`${id}-panel`}
        role="dialog"
        aria-label={label}
        className="medapp-railfilter__panel"
        hidden={!open}
      >
        <fieldset className="medapp-railfilter__group">
          <legend className="medapp-railfilter__legend">
            {t('rail-filters-events', { defaultValue: 'Events' })}
          </legend>
          {LIVE_EVENT_TYPES.map((ty) => {
            const checked = types.includes(ty);
            return (
              <label key={ty} className="medapp-checkrow medapp-railfilter__row">
                <input
                  type="checkbox"
                  className="medapp-check"
                  checked={checked}
                  aria-disabled={checked && types.length <= 1 ? true : undefined}
                  onChange={() => onTypes(toggleKeepOne(LIVE_EVENT_TYPES, types, ty))}
                />
                <StatusIcon status={statusOfEvent(ty)} size="sm" />
                <span>{eventLabel(ty)}</span>
              </label>
            );
          })}
        </fieldset>
        <fieldset className="medapp-railfilter__group medapp-railfilter__group--grid">
          <legend className="medapp-railfilter__legend">{t('program-set-label', { defaultValue: 'Programs' })}</legend>
          {PROGRAM_KEYS.map((k) => {
            const checked = programs.includes(k);
            return (
              <label key={k} className="medapp-checkrow medapp-railfilter__row">
                <input
                  type="checkbox"
                  className="medapp-check"
                  checked={checked}
                  aria-disabled={checked && programs.length <= 1 ? true : undefined}
                  onChange={() => onPrograms(toggleKeepOne(PROGRAM_KEYS, programs, k))}
                />
                <span>{programKeyLabel(k)}</span>
              </label>
            );
          })}
        </fieldset>
        {mine.signedIn ? (
          <div className="medapp-railfilter__group">
            <span className="medapp-railfilter__legend" aria-hidden="true">
              {t('index-mine-label', { defaultValue: 'My schools' })}
            </span>
            <MineSelect compact value={mine.choice} lists={mine.lists} onChange={onMine} />
          </div>
        ) : null}
        <div className="medapp-railfilter__foot">
          {on > 0 ? (
            <MedButton
              variant="tertiary"
              onClick={() => {
                onTypes([...LIVE_EVENT_TYPES]);
                onPrograms([...PROGRAM_KEYS]);
                if (mine.signedIn) onMine(null);
                // This button goes once nothing is on: keep focus in the panel, not on the page.
                panelRef.current?.querySelector<HTMLElement>('input')?.focus();
              }}
            >
              {t('rail-filters-reset', { defaultValue: 'Show everything' })}
            </MedButton>
          ) : null}
          <MedButton onClick={close}>{t('multi-select-done', { defaultValue: 'Done' })}</MedButton>
        </div>
      </div>
    </div>
  );
}
