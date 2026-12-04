/**
 * The chart's drawing and indicator controls. Wide screens get a vertical tool rail on the chart's left edge
 * (`DrawRail`); phones get one Draw button that opens the same tools as a menu (`DrawMenu`). Every control is an
 * icon button, 36px on a mouse and 44px on touch, or a menu row with the same floor.
 */
import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  Activity,
  Eraser,
  Magnet,
  Minus,
  MousePointer2,
  MoveUpRight,
  PenLine,
  Percent,
  Square,
  Trash2,
  TrendingUp,
  Type,
  type LucideIcon,
} from 'lucide-react';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { MenuItem, MenuSeparator } from '@/components/ui/menu';
import type { DrawingState } from './chart/drawing-controller';
import { POINTS, TEXT_MAX, type Tool } from './chart/drawings';
import { PERIOD_MAX, PERIOD_MIN, clampPeriod, type IndicatorPrefs } from './chart/storage';

type Icon = LucideIcon;

const TOOLS: { tool: Tool; icon: Icon; key: string; label: string }[] = [
  { tool: 'select', icon: MousePointer2, key: 'chart.tool.select', label: 'Select' },
  { tool: 'trend', icon: TrendingUp, key: 'chart.tool.trend', label: 'Trend line' },
  { tool: 'ray', icon: MoveUpRight, key: 'chart.tool.ray', label: 'Ray' },
  { tool: 'hline', icon: Minus, key: 'chart.tool.hline', label: 'Horizontal line' },
  { tool: 'rect', icon: Square, key: 'chart.tool.rect', label: 'Rectangle' },
  { tool: 'fib', icon: Percent, key: 'chart.tool.fib', label: 'Fibonacci retracement' },
  { tool: 'text', icon: Type, key: 'chart.tool.text', label: 'Text note' },
];

export interface DrawActions {
  setTool(t: Tool): void;
  setMagnet(on: boolean): void;
  deleteSelected(): void;
  clearAll(): void;
}

function useToolLabel() {
  const { t } = useTranslation('rmexchange');
  return (key: string, label: string) => t(key, { defaultValue: label });
}

/** Wide screens: the tool rail down the chart's left edge. */
export function DrawRail({ state, actions, disabled }: { state: DrawingState; actions: DrawActions; disabled: boolean }) {
  const { t } = useTranslation('rmexchange');
  const label = useToolLabel();
  const rail = (key: string, text: string, Ico: Icon, pressed: boolean | undefined, onClick: () => void, off = false) => (
    <Button
      key={key}
      size="icon-sm"
      variant="ghost"
      aria-label={label(key, text)}
      title={label(key, text)}
      aria-pressed={pressed}
      disabled={disabled || off}
      onClick={onClick}
      className={pressed ? 'bg-site-bg-subtle text-site-text' : 'text-site-text-muted'}
    >
      <Ico aria-hidden className="size-4" />
    </Button>
  );
  return (
    <div
      role="toolbar"
      aria-orientation="vertical"
      aria-label={t('chart.drawTools', { defaultValue: 'Drawing tools' })}
      // A short chart scrolls the rail rather than letting it spill below.
      className="hidden min-h-0 shrink-0 flex-col items-center gap-0.5 overflow-y-auto border-r border-site-border px-0.5 py-1 [scrollbar-width:thin] sm:flex"
    >
      {TOOLS.map(({ tool, icon, key, label: text }) => rail(key, text, icon, state.tool === tool, () => actions.setTool(tool)))}
      <div className="my-1 h-px w-6 bg-site-border" />
      {rail('chart.magnet', 'Magnet: snap to open, high, low, close', Magnet, state.magnet, () => actions.setMagnet(!state.magnet))}
      {rail('chart.deleteDrawing', 'Delete the selected drawing (Del)', Trash2, undefined, actions.deleteSelected, !state.selected)}
      {rail('chart.clearDrawings', 'Clear all drawings', Eraser, undefined, actions.clearAll, state.count === 0)}
    </div>
  );
}

/** Phones: one button that opens the tools as a menu. */
export function DrawMenu({ state, actions, disabled }: { state: DrawingState; actions: DrawActions; disabled: boolean }) {
  const { t } = useTranslation('rmexchange');
  const label = useToolLabel();
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const run = (f: () => void) => () => {
    f();
    setOpen(false);
  };
  const active = TOOLS.find((x) => x.tool === state.tool) ?? TOOLS[0];
  const ActiveIcon = state.tool === 'select' ? PenLine : active.icon;
  return (
    <div className="sm:hidden">
      <Button
        ref={anchor}
        size="icon"
        variant="ghost"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={t('chart.drawMenu', { defaultValue: 'Drawing tools' })}
        disabled={disabled}
        onClick={() => setOpen((o) => !o)}
        className={state.tool !== 'select' ? 'bg-site-bg-subtle text-site-text' : 'text-site-text-muted'}
      >
        <ActiveIcon aria-hidden className="size-4" />
      </Button>
      <AnchoredMenu
        open={open}
        onClose={() => setOpen(false)}
        anchorRef={anchor}
        label={t('chart.drawMenu', { defaultValue: 'Drawing tools' })}
        align="start"
      >
        {TOOLS.map(({ tool, icon, key, label: text }) => (
          <MenuItem key={tool} icon={icon} checked={state.tool === tool} onSelect={run(() => actions.setTool(tool))}>
            {label(key, text)}
          </MenuItem>
        ))}
        <MenuSeparator />
        <MenuItem icon={Magnet} checked={state.magnet} onSelect={run(() => actions.setMagnet(!state.magnet))}>
          {t('chart.magnetShort', { defaultValue: 'Magnet (snap to OHLC)' })}
        </MenuItem>
        <MenuItem icon={Trash2} tone="danger" disabled={!state.selected} onSelect={run(actions.deleteSelected)}>
          {t('chart.deleteShort', { defaultValue: 'Delete selected' })}
        </MenuItem>
        <MenuItem icon={Eraser} tone="danger" disabled={state.count === 0} onSelect={run(actions.clearAll)}>
          {t('chart.clearDrawings', { defaultValue: 'Clear all drawings' })}
        </MenuItem>
      </AnchoredMenu>
    </div>
  );
}

/** A line under the chart toolbar: what to tap next while placing, or the selected drawing's text and delete. */
export function DrawStatus({
  state,
  actions,
  onText,
}: {
  state: DrawingState;
  actions: DrawActions;
  onText: (id: string, text: string) => void;
}) {
  const { t } = useTranslation('rmexchange');
  const sel = state.selected;
  if (state.tool !== 'select') {
    const two = POINTS[state.tool] === 2;
    return (
      <p className="px-3 pb-1 text-xs text-site-text-muted" aria-live="polite">
        {two && state.placed === 1
          ? t('chart.placeSecond', { defaultValue: 'Now the second point. Esc cancels.' })
          : two
            ? t('chart.placeFirst', { defaultValue: 'Click or tap the first point.' })
            : t('chart.placeOne', { defaultValue: 'Click or tap where it goes.' })}
      </p>
    );
  }
  if (!sel) return null;
  return (
    <div className="flex items-center gap-2 px-3 pb-1">
      {sel.kind === 'text' && (
        <Input
          aria-label={t('chart.noteText', { defaultValue: 'Note text' })}
          placeholder={t('chart.notePlaceholder', { defaultValue: 'Type a note' })}
          maxLength={TEXT_MAX}
          value={sel.text ?? ''}
          onChange={(e) => onText(sel.id, e.target.value)}
          className="h-8 max-w-64 text-sm"
        />
      )}
      <Button size="icon-sm" variant="ghost" aria-label={t('chart.deleteDrawing', { defaultValue: 'Delete the selected drawing (Del)' })} onClick={actions.deleteSelected}>
        <Trash2 aria-hidden className="size-4" />
      </Button>
    </div>
  );
}

const ROWS: { k: keyof IndicatorPrefs; key: string; label: string }[] = [
  { k: 'ma', key: 'chart.ind.ma', label: 'Moving average' },
  { k: 'ema', key: 'chart.ind.ema', label: 'Exponential MA' },
  { k: 'vwap', key: 'chart.ind.vwap', label: 'VWAP' },
  { k: 'bb', key: 'chart.ind.bb', label: 'Bollinger Bands (20, 2)' },
  { k: 'volume', key: 'chart.ind.volume', label: 'Volume' },
  { k: 'rsi', key: 'chart.ind.rsi', label: 'RSI (14)' },
  { k: 'macd', key: 'chart.ind.macd', label: 'MACD (12, 26, 9)' },
];

/** The Indicators button and its panel: a checkbox per indicator, a period for MA and EMA. */
export function IndicatorsMenu({
  prefs,
  onChange,
  disabled,
}: {
  prefs: IndicatorPrefs;
  onChange: (p: IndicatorPrefs) => void;
  disabled: boolean;
}) {
  const { t } = useTranslation('rmexchange');
  const [open, setOpen] = useState(false);
  const anchor = useRef<HTMLButtonElement>(null);
  const count = ROWS.filter((r) => prefs[r.k].on).length;
  const set = (k: keyof IndicatorPrefs, patch: object) => onChange({ ...prefs, [k]: { ...prefs[k], ...patch } });
  return (
    <>
      <Button
        ref={anchor}
        size="xs"
        variant="ghost"
        data-affordance="none"
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={disabled}
        onClick={() => setOpen((o) => !o)}
        className="shrink-0 gap-1 px-2 text-site-text-muted no-underline"
      >
        <Activity aria-hidden className="size-3.5" />
        {t('chart.indicators', { defaultValue: 'Indicators' })}
        {count > 0 && <span className="text-site-text">{count}</span>}
      </Button>
      <AnchoredMenu
        open={open}
        onClose={() => setOpen(false)}
        anchorRef={anchor}
        role="dialog"
        label={t('chart.indicators', { defaultValue: 'Indicators' })}
        align="start"
        className="w-72"
      >
        <ul className="py-1">
          {ROWS.map(({ k, key, label }) => {
            const p = prefs[k];
            const id = `rmx-ind-${k}`;
            return (
              <li key={k} className="flex min-h-9 items-stretch gap-2 px-3 pointer-coarse:min-h-11">
                {/* The label wraps the box and fills the row's height, so the whole row is the target. */}
                <label htmlFor={id} className="flex flex-1 cursor-pointer items-center gap-2 text-sm text-site-text">
                  <Checkbox id={id} checked={p.on} onChange={(e) => set(k, { on: e.target.checked })} />
                  {t(key, { defaultValue: label })}
                </label>
                {'period' in p && (
                  <Input
                    type="number"
                    inputMode="numeric"
                    min={PERIOD_MIN}
                    max={PERIOD_MAX}
                    aria-label={t('chart.period', { defaultValue: '{{name}} period', name: t(key, { defaultValue: label }) })}
                    value={p.period}
                    onChange={(e) => set(k, { period: clampPeriod(Number(e.target.value)) })}
                    className="h-8 w-16 self-center text-sm pointer-coarse:h-11"
                  />
                )}
              </li>
            );
          })}
        </ul>
      </AnchoredMenu>
    </>
  );
}
