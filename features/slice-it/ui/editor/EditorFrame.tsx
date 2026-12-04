/**
 * The chart editor's own frame while the editor's chunk or the song is loading.
 *
 * One frame for both waits, at the editor's geometry (`ChartEditor`: `h-dvh p-3 gap-3`; header, difficulty tabs, the
 * timeline beside a `w-72` inspector rail, the toolbar, the overview strip at the bottom). It used to be three shapes in
 * a row: a skeleton with different padding and the toolbar on top, then a centred spinner while the song loaded, then
 * the editor. The chrome that needs no song is real here (the back link, the shortcuts button when the editor can
 * open its sheet, the difficulty tabs); only the song's title and the panels' contents are wells.
 *
 * Deliberately light: the route draws this while the editor chunk downloads, so it imports no editor state.
 */
import { Link } from '@tanstack/react-router';
import { ArrowLeft, Keyboard } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Tabs } from '@/components/ui/tabs';
import { DIFFICULTIES } from '@features/slice-it/engine/constants';

/** One line of placeholder text in a given type size: the line box, with a glyph-height well centred in it. */
function Line({ size, width }: { size: string; width: string }) {
  return (
    <span aria-hidden className={`flex h-[1lh] items-center ${size}`}>
      <span className="slice-skeleton block h-[0.72em]" style={{ inlineSize: width }} />
    </span>
  );
}

export function EditorFrame({ onShortcuts }: { onShortcuts?: () => void }) {
  const { t } = useTranslation('r-slice-it');
  const label = {
    easy: t('editor-difficulty-easy', { defaultValue: 'Easy' }),
    normal: t('editor-difficulty-normal', { defaultValue: 'Normal' }),
    hard: t('editor-difficulty-hard', { defaultValue: 'Hard' }),
    expert: t('editor-difficulty-expert', { defaultValue: 'Expert' }),
  };
  return (
    <div aria-busy="true" className="flex h-dvh flex-col gap-3 overflow-hidden p-3">
      <p role="status" className="sr-only">
        {t('editor-loading', { defaultValue: 'Opening the chart…' })}
      </p>
      <header className="neumorphic flex flex-wrap items-center gap-3 px-4 py-3">
        <Link
          to="/slice-it"
          className="neumorphic-sm flex h-9 w-9 items-center justify-center"
          aria-label={t('editor-back', { defaultValue: 'Back to Slice It' })}
        >
          <ArrowLeft className="h-4 w-4" aria-hidden />
        </Link>
        <div className="min-w-0">
          <Line size="text-base" width="12rem" />
          <Line size="text-xs" width="7rem" />
        </div>
        <div className="ms-auto flex items-center gap-3">
          <Line size="text-xs" width="5.5rem" />
          {/* ui-handrolled-ok: the editor header's neumorphic icon button, the same control as ChartEditor's */}
          <button
            type="button"
            className="neumorphic-sm flex h-9 w-9 items-center justify-center disabled:opacity-60"
            onClick={onShortcuts}
            disabled={!onShortcuts}
            aria-label={t('editor-shortcuts-open', { defaultValue: 'Keyboard shortcuts' })}
          >
            <Keyboard className="h-4 w-4" aria-hidden />
          </button>
        </div>
      </header>

      <div className="flex flex-wrap items-center gap-3">
        <div className="neumorphic-inset min-w-0 flex-1 p-1.5">
          <Tabs
            tabs={DIFFICULTIES.map((d) => ({ id: d, label: label[d], disabled: true }))}
            value="normal"
            size="sm"
            sheet={false}
            aria-label={t('editor-difficulty-tabs', { defaultValue: 'Difficulty' })}
          />
        </div>
        <div className="flex items-center gap-2">
          <span className="text-xs opacity-70">{t('editor-nesting-label', { defaultValue: 'Nesting' })}</span>
          <span aria-hidden className="slice-skeleton block h-8 w-28" />
        </div>
      </div>

      <div className="flex min-h-0 flex-1 gap-3">
        <div aria-hidden className="slice-skeleton min-w-0 flex-1" />
        <div aria-hidden className="hidden w-72 shrink-0 flex-col gap-3 lg:flex">
          <div className="slice-skeleton h-40 w-full" />
          <div className="slice-skeleton h-32 w-full" />
          <div className="slice-skeleton min-h-24 flex-1" />
        </div>
      </div>

      {/* The toolbar's bar at its height (h-9 controls in py-3); its tools act on the loaded chart, so they wait. */}
      <div aria-hidden className="neumorphic flex flex-wrap items-center gap-3 px-4 py-3">
        <Line size="font-mono text-sm" width="5.5rem" />
        <div className="flex items-center gap-1.5">
          {Array.from({ length: 7 }, (_, i) => (
            <span key={i} className="slice-skeleton block h-9 w-9" />
          ))}
        </div>
      </div>

      <div aria-hidden className="slice-skeleton hidden h-10 w-full lg:block" />
    </div>
  );
}
