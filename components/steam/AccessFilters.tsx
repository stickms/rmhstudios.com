import { useEffect, useRef } from 'react';
import { ChevronDown } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import {
  ACCESS_OPTIONS,
  PLAY_OPTIONS,
  toggleOption,
  type AccessFilter,
  type AccessOption,
  type PlayOption,
} from '@/lib/games/access-filter';
import { accessOptionLabels, playOptionLabels } from './access-labels';

/**
 * The library's "Can be played with" and "Accessibility" filters: two drop-down multi-selects in the steam shell's own
 * control style. They were two groups of toggle buttons that wrapped to a dozen rows and pushed the list below the
 * fold; closed, each is one row with the number ticked. The selection lives in the URL (the route owns it), so this
 * only reports changes. The number of matching titles is announced politely while a filter is on.
 */
export function AccessFilters({
  filter,
  onChange,
  matches,
}: {
  filter: AccessFilter;
  onChange: (next: AccessFilter) => void;
  matches: number;
}) {
  const { t } = useTranslation('game-access');
  const playLabels = playOptionLabels(t);
  const accessLabels = accessOptionLabels(t);
  const active = filter.play.length > 0 || filter.access.length > 0;
  const clear = t('filter-clear', { defaultValue: 'Clear' });

  return (
    <div className="stm-access-filters">
      <FilterMenu<PlayOption>
        label={t('filter-play-label', {
          defaultValue: 'Can be played with',
        })}
        options={PLAY_OPTIONS}
        labels={playLabels}
        selected={filter.play}
        clearLabel={clear}
        onToggle={(o) =>
          onChange({
            ...filter,
            play: toggleOption(filter.play, o, PLAY_OPTIONS),
          })
        }
        onClear={() => onChange({ ...filter, play: [] })}
      />
      <FilterMenu<AccessOption>
        label={t('filter-access-label', {
          defaultValue: 'Accessibility',
        })}
        options={ACCESS_OPTIONS}
        labels={accessLabels}
        selected={filter.access}
        clearLabel={clear}
        onToggle={(o) =>
          onChange({
            ...filter,
            access: toggleOption(filter.access, o, ACCESS_OPTIONS),
          })
        }
        onClear={() => onChange({ ...filter, access: [] })}
      />
      <p className="stm-sr" role="status" aria-live="polite">
        {active
          ? t('filter-count', {
              defaultValue: 'Matching titles: {{n}}',
              n: matches,
            })
          : ''}
      </p>
    </div>
  );
}

/**
 * One drop-down multi-select: a native `<details>` (the same shape as `CollectionMenu`, so it opens, focuses and
 * reads out the way the shell's other menus do) whose panel is a checkbox per option. A native details element does not
 * close itself, so it closes on a press outside it and on Escape, and Escape puts focus back on the button.
 */
function FilterMenu<T extends string>({
  label,
  options,
  labels,
  selected,
  clearLabel,
  onToggle,
  onClear,
}: {
  label: string;
  options: readonly T[];
  labels: Record<T, string>;
  selected: readonly T[];
  clearLabel: string;
  onToggle: (option: T) => void;
  onClear: () => void;
}) {
  const ref = useRef<HTMLDetailsElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const onPointerDown = (e: PointerEvent) => {
      if (el.open && !el.contains(e.target as Node)) el.open = false;
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || !el.open) return;
      el.open = false;
      el.querySelector('summary')?.focus();
    };
    document.addEventListener('pointerdown', onPointerDown);
    el.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('pointerdown', onPointerDown);
      el.removeEventListener('keydown', onKeyDown);
    };
  }, []);

  return (
    <details ref={ref} className="stm-collmenu stm-filtermenu" data-active={selected.length > 0 || undefined}>
      <summary>
        <span>{label}</span>
        {selected.length > 0 ? <span className="stm-filtermenu-count">{selected.length}</span> : null}
        <ChevronDown aria-hidden size={14} />
      </summary>
      <div className="stm-collmenu-panel" role="group" aria-label={label}>
        {options.map((o) => (
          <label key={o} className="stm-collmenu-row">
            <input type="checkbox" checked={selected.includes(o)} onChange={() => onToggle(o)} />
            {labels[o]}
          </label>
        ))}
        {selected.length > 0 ? (
          <button type="button" className="stm-btn stm-filtermenu-clear" onClick={onClear}>
            {clearLabel}
          </button>
        ) : null}
      </div>
    </details>
  );
}

/** The library list's note when the access filters leave nothing. */
export function AccessEmpty() {
  const { t } = useTranslation('game-access');
  return (
    <>
      {t('filter-empty', {
        defaultValue: 'No game claims all of those. Turn one off to see more.',
      })}
    </>
  );
}
