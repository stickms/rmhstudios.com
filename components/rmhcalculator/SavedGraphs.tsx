/**
 * SavedGraphs: the member's saved graphs, as rows on rules (s15-08; spec docs/superpowers/specs/2026-12-09-
 * rmhcalculator-redesign.md section 5.4).
 *
 * Each row is one kit `ListRow`: a square at its start (filled for the graph on the sheet, hollow for the rest, with
 * weight and `aria-current` too), the title in the reader's face and the functions in the mono face, isolated left to
 * right so `1/x` never reads `x/1` in Arabic. Rename and Delete are icon buttons beside it.
 *
 * Opening a row fetches its stored result and hands it to the Graphing tab, which draws it at once: no model call.
 * Rename and delete act on the row; a delete asks first. The list is a React Query read (`useCalcGraphs`), so this
 * component holds no `api()` call of its own.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Pencil, RotateCcw, Trash2 } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { ListRow } from '@/components/ui/list-row';
import { Notice } from '@/components/ui/rules';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { usePrompt } from '@/components/ui/prompt-dialog';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { isolateText } from '@/lib/i18n/user-text';
import { useCalcGraphActions, useSavedGraphs } from '@/components/rmhcalculator/useCalcGraphs';
import type { CalcGraphFull, CalcGraphSummary } from '@/lib/rmhcalculator/graphs-schema';
import { toast } from '@/lib/toast';
import { Caps } from '@/components/rmhcalculator/Caps';

interface SavedGraphsProps {
  /** The saved graph the Graphing tab currently shows, if any. */
  activeId: string | null;
  /** A saved graph was opened: show its stored result. */
  onOpen: (graph: CalcGraphFull) => void;
  /** A saved graph was deleted: forget it if it is the one on screen. */
  onDeleted: (id: string) => void;
}

export function SavedGraphs({ activeId, onOpen, onDeleted }: SavedGraphsProps) {
  const { t } = useTranslation('calc-graphs');
  const confirm = useConfirm();
  const prompt = usePrompt();
  const refusalText = useRefusalText();
  const list = useSavedGraphs();
  const { update, remove, open } = useCalcGraphActions();
  const [openingId, setOpeningId] = useState<string | null>(null);
  const arrive = useArrival(!list.isPending);

  const openRow = async (row: CalcGraphSummary) => {
    setOpeningId(row.id);
    try {
      onOpen(await open(row.id));
    } catch (err) {
      toast.error(refusalText.maybe(err) ?? t('open-failed', { defaultValue: 'Could not open the graph' }));
    } finally {
      setOpeningId(null);
    }
  };

  const renameRow = async (row: CalcGraphSummary) => {
    const next = await prompt({
      title: t('rename-title', { defaultValue: 'Rename graph' }),
      label: t('name-label', { defaultValue: 'Graph name' }),
      initialValue: row.title,
      confirmLabel: t('rename-confirm', { defaultValue: 'Rename' }),
      validate: (value) =>
        value.trim() === '' ? t('name-required', { defaultValue: 'Enter a name for the graph' }) : null,
    });
    const title = next?.trim();
    if (!title || title === row.title) return;
    try {
      await update.mutateAsync({ id: row.id, body: { title } });
      toast.success(t('renamed', { defaultValue: 'Graph renamed' }));
    } catch (err) {
      toast.error(refusalText.maybe(err) ?? t('rename-failed', { defaultValue: 'Could not rename the graph' }));
    }
  };

  const deleteRow = async (row: CalcGraphSummary) => {
    const sure = await confirm({
      title: t('delete-title', { defaultValue: 'Delete this graph?' }),
      description: t('delete-description', {
        defaultValue: '“{{title}}” is removed from your saved graphs. This cannot be undone.',
        title: isolateText(row.title),
      }),
      confirmLabel: t('delete-confirm', { defaultValue: 'Delete' }),
      danger: true,
    });
    if (!sure) return;
    try {
      await remove.mutateAsync(row.id);
      onDeleted(row.id);
      toast.success(t('deleted', { defaultValue: 'Graph deleted' }));
    } catch (err) {
      toast.error(refusalText.maybe(err) ?? t('delete-failed', { defaultValue: 'Could not delete the graph' }));
    }
  };

  const graphs = list.data?.graphs ?? [];

  return (
    <section className="rmhcalc-saved" aria-labelledby="rmhcalc-saved-heading">
      <h2 id="rmhcalc-saved-heading" className="rmhcalc-saved__heading rmhcalc-t-label">
        <Caps>{t('saved-heading', { defaultValue: 'Saved graphs' })}</Caps>
      </h2>

      {list.isPending ? (
        // Two rows in the saved row's shape (the mark, the title and functions lines, Rename and Delete) on its rule.
        <ul className="rmhcalc-saved__list" aria-hidden="true">
          {[0, 1].map((i) => (
            <li key={i} className="rmhcalc-saved__row">
              <div className="rmhcalc-saved__skeleton">
                <SkeletonText variant="t-body" widths={[i ? '6rem' : '8rem']} />
                <SkeletonText variant="t-meta" widths={['10rem']} />
              </div>
              <Skeleton className="size-9 pointer-coarse:size-11" />
              <Skeleton className="size-9 pointer-coarse:size-11" />
            </li>
          ))}
        </ul>
      ) : list.isError ? (
        <Notice tone="danger" className="rmhcalc-saved__notice">
          <p className="rmhcalc-t-prose">{t('load-failed', { defaultValue: 'Could not load your saved graphs.' })}</p>
          <Button variant="default" onClick={() => void list.refetch()}>
            <RotateCcw aria-hidden="true" />
            {t('retry', { defaultValue: 'Try again' })}
          </Button>
        </Notice>
      ) : graphs.length === 0 ? (
        <p className={`rmhcalc-saved__empty rmhcalc-t-prose ${arrive ?? ''}`}>
          {t('empty', { defaultValue: 'No saved graphs yet. Plot a graph, then press Save graph to keep it.' })}
        </p>
      ) : (
        <ul className={`rmhcalc-saved__list ${arrive ?? ''}`}>
          {graphs.map((row) => {
            const active = row.id === activeId;
            return (
              <li key={row.id} className="rmhcalc-saved__row" data-active={active || undefined}>
                <ListRow
                  className="rmhcalc-saved__open"
                  selected={active}
                  disabled={openingId !== null}
                  aria-label={t('open-aria', { defaultValue: 'Open {{title}}', title: row.title })}
                  onClick={() => void openRow(row)}
                >
                  {/* The open graph's square is filled, the others hollow: the row says it by weight and mark too. */}
                  <span className="rmhcalc-saved__mark" aria-hidden="true" />
                  <span className="rmhcalc-saved__text">
                    <span className="rmhcalc-saved__title rmhcalc-t-prose" dir="auto">
                      {row.title}
                    </span>
                    <bdi className="rmhcalc-saved__fns rmhcalc-t-data" dir="ltr">
                      {row.functions.join(', ')}
                    </bdi>
                  </span>
                </ListRow>
                <IconButton
                  icon={Pencil}
                  label={t('rename-aria', { defaultValue: 'Rename {{title}}', title: row.title })}
                  disabled={update.isPending}
                  onClick={() => void renameRow(row)}
                />
                <IconButton
                  icon={Trash2}
                  label={t('delete-aria', { defaultValue: 'Delete {{title}}', title: row.title })}
                  disabled={remove.isPending}
                  onClick={() => void deleteRow(row)}
                />
              </li>
            );
          })}
        </ul>
      )}
    </section>
  );
}
