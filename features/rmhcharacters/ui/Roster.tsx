/** The roster (the app's main menu): every character on the account, new / import / export-all / exit. */
import { useState } from 'react';
import { AlertTriangle, Copy, Download, FileUp, LogOut, Plus, Trash2, UserRound } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useArrival } from '@/components/ui/arrive';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { Skeleton } from '@/components/ui/skeleton';
import { useQuitGame } from '@/hooks/useQuitGame';
import { toast } from '@/lib/shared/app-toast';
import { flushRoster } from '@features/rmhcharacters/engine/store';
import { rosterBundle } from '@features/rmhcharacters/engine/formats';
import { SYSTEM_LABEL } from '@features/rmhcharacters/engine/data';
import { useRoster } from '@features/rmhcharacters/engine/store';
import type { Character, GameSystem } from '@features/rmhcharacters/engine/types';
import { ImportDialog } from './ImportDialog';
import { PartiesButton } from './Parties';
import { pending } from '@features/rmhcharacters/engine/pending';
import { downloadText, useDnd5eData, usePf2eData } from './useData';

function summary(c: Character): string {
  if (c.system === 'dnd5e') {
    const level = c.classes.reduce((n, k) => n + k.level, 0);
    const classes = c.classes.map((k) => `${k.classId} ${k.level}`).join(' / ');
    return level ? `Level ${level} · ${classes}` : '';
  }
  return c.classId ? `Level ${c.level} · ${c.ancestryId} ${c.classId}` : '';
}

/** A roster row while the characters load: the real row's rule and padding, the 48px portrait tile, three lines. */
function RosterRowSkeleton({ i }: { i: number }) {
  return (
    <li aria-hidden className="flex items-center gap-3 border-b border-app-border py-3">
      <span className="flex min-w-0 flex-1 items-center gap-3 py-1">
        <Skeleton className="size-12 shrink-0" />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="flex h-[1lh] items-center text-base">
            <Skeleton className="h-[0.72em]" style={{ inlineSize: `${9 + ((i * 5) % 6)}rem` }} />
          </span>
          <span className="flex h-[1lh] items-center text-sm">
            <Skeleton className="h-[0.72em] w-40" />
          </span>
          <span className="flex h-[1lh] items-center text-xs">
            <Skeleton className="h-[0.72em] w-16" />
          </span>
        </span>
      </span>
      <Skeleton className="size-9 shrink-0" />
      <Skeleton className="size-9 shrink-0" />
    </li>
  );
}

/**
 * The roster. `loading`: the account's characters have not arrived (or the session is still resolving): the header,
 * intro and buttons are drawn for real (the ones that write to the roster wait, disabled) and the list is skeleton
 * rows. `onParties` is absent when parties cannot open yet (no session).
 */
export function Roster({
  onOpen,
  onParties,
  loading = false,
}: {
  onOpen: (id: string) => void;
  onParties?: () => void;
  loading?: boolean;
}) {
  const { t } = useTranslation('c-rmhcharacters');
  const characters = useRoster((s) => s.characters);
  const create = useRoster((s) => s.create);
  const duplicate = useRoster((s) => s.duplicate);
  const remove = useRoster((s) => s.remove);
  const confirm = useConfirm();
  const [importing, setImporting] = useState(false);
  const quit = useQuitGame();
  // Rules data only for the systems on the roster: it is what counts each character's open choices.
  const d5 = useDnd5eData(characters.some((c) => c.system === 'dnd5e'));
  const pf = usePf2eData(characters.some((c) => c.system === 'pf2e'));
  const toFinish = (c: Character) => {
    const d = c.system === 'dnd5e' ? d5 : pf;
    if (!d) return 0;
    const p = pending(c, d);
    return p.build + p.spells;
  };
  const migrated = useRoster((s) => s.migrated);

  const start = (system: GameSystem) => onOpen(create(system).id);
  const arrive = useArrival(!loading);

  return (
    <div className="flex flex-col gap-6">
      <header className="flex flex-col gap-2 border-b border-app-border pb-4">
        <div className="flex items-start justify-between gap-3">
          <h1 className="text-2xl font-semibold text-app-text">{t('title-v2', { defaultValue: 'RMH Dungeons & Finders' })}</h1>
          <Button
            type="button"
            variant="ghost"
            onClick={() => {
              flushRoster();
              quit();
            }}
          >
            <LogOut aria-hidden /> {t('roster.exit', { defaultValue: 'Exit' })}
          </Button>
        </div>
        <p className="max-w-2xl text-sm text-app-text-muted">
          {t('intro', {
            defaultValue:
              'Build and run characters for D&D 5e (2024 rules) and Pathfinder 2e (Remaster). Every number is computed from the rules, the advisor answers questions about your build, and characters move in and out as Foundry VTT, Pathbuilder, D&D Beyond or Markdown.',
          })}
        </p>
        <div className="flex flex-wrap gap-2 pt-2">
          <Button type="button" variant="primary" disabled={loading} onClick={() => start('dnd5e')}>
            <Plus aria-hidden /> {t('roster.new5e', { defaultValue: 'New D&D 5e character' })}
          </Button>
          <Button type="button" disabled={loading} onClick={() => start('pf2e')}>
            <Plus aria-hidden /> {t('roster.newPf2e', { defaultValue: 'New Pathfinder 2e character' })}
          </Button>
          <PartiesButton onClick={onParties} />
          <Button type="button" variant="ghost" disabled={loading} onClick={() => setImporting(true)}>
            <FileUp aria-hidden /> {t('roster.import', { defaultValue: 'Import' })}
          </Button>
          {characters.length ? (
            <Button
              type="button"
              variant="ghost"
              onClick={() => {
                const f = rosterBundle(characters);
                downloadText(f.filename, f.mime, f.body);
              }}
            >
              <Download aria-hidden /> {t('roster.exportAll', { defaultValue: 'Export all' })}
            </Button>
          ) : null}
        </div>
      </header>

      {migrated ? (
        <p role="status" className="border-s-2 border-app-accent ps-3 text-sm text-app-text">
          {t('roster.migrated', {
            defaultValue: 'Moved {{count}} character(s) from this browser to your account.',
            count: migrated,
          })}
        </p>
      ) : null}
      {loading ? (
        <div role="status" aria-busy="true">
          <span className="sr-only">{t('app.loading', { defaultValue: 'Loading your characters…' })}</span>
          <ul aria-hidden className="flex flex-col">
            {Array.from({ length: 3 }, (_, i) => (
              <RosterRowSkeleton key={i} i={i} />
            ))}
          </ul>
        </div>
      ) : characters.length === 0 ? (
        <div className={`flex flex-col items-start gap-2 py-8 ${arrive ?? ''}`}>
          <p className="text-base font-medium text-app-text">
            {t('roster.emptyTitle', { defaultValue: 'No characters yet' })}
          </p>
          <p className="text-sm text-app-text-muted">
            {t('roster.emptyAccount', {
              defaultValue:
                'Start one above, or import a file from another tool. Characters are saved to your account and open on any device.',
            })}
          </p>
        </div>
      ) : (
        <ul className={`flex flex-col ${arrive ?? ''}`}>
          {characters.map((c) => (
            <li key={c.id} className="flex items-center gap-3 border-b border-app-border py-3">
              <button
                type="button"
                onClick={() => onOpen(c.id)}
                className="-my-1 -ms-2 flex min-w-0 flex-1 items-center gap-3 rounded-app py-1 ps-2 pe-3 text-start transition-[background-color] duration-100 hover:bg-app-surface-hover"
              >
                {c.portrait ? (
                  <img
                    src={c.portrait}
                    alt=""
                    className="size-12 shrink-0 rounded-app-sm border border-app-border object-cover"
                  />
                ) : (
                  <span className="flex size-12 shrink-0 items-center justify-center rounded-app-sm border border-app-border bg-app-bg-subtle">
                    <UserRound className="size-5 text-app-text-muted" aria-hidden />
                  </span>
                )}
                <span className="flex min-w-0 flex-col">
                  <span className="truncate text-base font-medium text-app-text">
                    {c.name || t('roster.unnamed', { defaultValue: 'Unnamed character' })}
                  </span>
                  <span className="truncate text-sm capitalize text-app-text-muted">{summary(c)}</span>
                  <span className="flex flex-wrap items-center gap-x-2 font-mono text-xs text-app-text-muted">
                    {SYSTEM_LABEL[c.system]}
                    {toFinish(c) ? (
                      <span className="inline-flex items-center gap-1 font-sans font-medium text-app-warning">
                        <AlertTriangle className="size-3" aria-hidden />
                        {t('roster.toFinish', { defaultValue: '{{count}} to finish', count: toFinish(c) })}
                      </span>
                    ) : null}
                  </span>
                </span>
              </button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label={t('roster.duplicate', { defaultValue: 'Duplicate {{name}}', name: c.name || '' })}
                onClick={() => duplicate(c.id)}
              >
                <Copy aria-hidden />
              </Button>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                aria-label={t('roster.delete', { defaultValue: 'Delete {{name}}', name: c.name || '' })}
                onClick={async () => {
                  const ok = await confirm({
                    title: t('roster.deleteTitle', { defaultValue: 'Delete this character?' }),
                    description: t('roster.deleteBody', {
                      defaultValue: 'It is removed from this browser. Export it first if you want a copy.',
                    }),
                    confirmLabel: t('roster.deleteConfirm', { defaultValue: 'Delete' }),
                    danger: true,
                  });
                  if (ok && !(await remove(c.id)))
                    toast.error(
                      t('roster.deleteFailed', { defaultValue: 'That character could not be deleted. Try again.' }),
                    );
                }}
              >
                <Trash2 aria-hidden />
              </Button>
            </li>
          ))}
        </ul>
      )}
      <ImportDialog
        open={importing}
        onOpenChange={setImporting}
        onImported={(list) => {
          if (list.length === 1 && list[0]) onOpen(list[0].id);
        }}
      />
    </div>
  );
}
