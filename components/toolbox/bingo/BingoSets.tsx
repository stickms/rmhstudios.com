import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Globe, Lock, Plus, Trash2 } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { FieldError } from '@/components/toolbox/ToolFrame';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { ListRow } from '@/components/ui/list-row';
import { api, apiQuery } from '@/lib/contract/client';
import { bingoSetsApi, deleteBingoSetApi, type BingoSetRow } from '@/lib/toolbox/bingo-sets.contract';
import { BingoSection } from './BingoSection';
import type { Bingo } from './use-bingo';

/** Rows shown before "Show all", so a long list does not push the maker off the first screen. */
const SHOWN = 4;

/** The member's saved sets: pick one to edit, or start a new one. Nothing is drawn until there is one to pick. */
export function BingoSets({ bingo }: { bingo: Bingo }) {
  const { t } = useTranslation('toolbox');
  const confirm = useConfirm();
  const queryClient = useQueryClient();
  const { data: session } = useSession();
  const { data } = useQuery({ ...apiQuery(bingoSetsApi), enabled: !!session });
  const [all, setAll] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);

  const sets = session ? (data?.sets ?? []) : [];
  if (sets.length === 0) return null;

  const nameOf = (set: BingoSetRow) => set.title || t('bingo-untitled', { defaultValue: 'Untitled set' });

  const leave = async () =>
    !bingo.losesWork() ||
    confirm({
      title: t('bingo-leave-title', { defaultValue: 'Leave without saving?' }),
      description: t('bingo-leave-body', { defaultValue: 'What you changed in the set you are making will be lost.' }),
      confirmLabel: t('bingo-leave-confirm', { defaultValue: 'Leave it' }),
      danger: true,
    });
  const run = async (id: string, work: () => Promise<unknown>) => {
    setBusy(id);
    setFailed(false);
    try {
      await work();
    } catch {
      setFailed(true);
    } finally {
      setBusy(null);
    }
  };
  const open = async (id: string) => {
    if (await leave()) await run(id, () => bingo.open(id));
  };
  const remove = async (set: BingoSetRow) => {
    const sure = await confirm({
      title: t('bingo-delete-title', { defaultValue: 'Delete {{name}}?', name: nameOf(set) }),
      description: t('bingo-delete-body', { defaultValue: 'Links to it stop opening. This cannot be undone.' }),
      confirmLabel: t('bingo-delete', { defaultValue: 'Delete set' }),
      danger: true,
    });
    if (!sure) return;
    await run(set.id, async () => {
      await api(deleteBingoSetApi, { params: { id: set.id } });
      bingo.forget(set.id);
      await queryClient.invalidateQueries({ queryKey: [bingoSetsApi.path] });
    });
  };

  return (
    <BingoSection
      title={t('bingo-sets', { defaultValue: 'Your sets' })}
      action={
        <Button
          variant="default"
          size="sm"
          onClick={async () => {
            if (await leave()) bingo.startNew();
          }}
        >
          <Plus aria-hidden />
          {t('bingo-new-set', { defaultValue: 'New set' })}
        </Button>
      }
    >
      <ul className="-my-2 divide-y divide-site-border">
        {(all ? sets : sets.slice(0, SHOWN)).map((set) => (
          <li key={set.id} className="flex items-center gap-2">
            <ListRow
              className="min-w-0 flex-1 flex-wrap gap-y-1"
              selected={set.id === bingo.record?.id}
              disabled={busy !== null}
              onClick={() => void open(set.id)}
            >
              <span className="min-w-0 grow basis-32 truncate" dir="auto">
                {nameOf(set)}
              </span>
              {set.id === bingo.record?.id && (
                <Badge variant={bingo.saved ? 'solid' : 'warning'}>
                  {bingo.saved
                    ? t('bingo-set-open', { defaultValue: 'Open' })
                    : t('bingo-set-unsaved', { defaultValue: 'Unsaved changes' })}
                </Badge>
              )}
              <Badge icon={set.public ? <Globe aria-hidden /> : <Lock aria-hidden />}>
                {set.public
                  ? t('bingo-set-public', { defaultValue: 'Public' })
                  : t('bingo-set-private', { defaultValue: 'Private' })}
              </Badge>
            </ListRow>
            <Button
              variant="ghost"
              size="icon"
              disabled={busy !== null}
              aria-label={t('bingo-delete-named', { defaultValue: 'Delete {{name}}', name: nameOf(set) })}
              onClick={() => void remove(set)}
            >
              <Trash2 aria-hidden />
            </Button>
          </li>
        ))}
      </ul>
      {!all && sets.length > SHOWN && (
        <div>
          <Button variant="default" size="sm" onClick={() => setAll(true)}>
            {t('bingo-sets-all', { defaultValue: 'Show all {{n}}', n: sets.length })}
          </Button>
        </div>
      )}
      {failed && (
        <FieldError>
          {t('bingo-sets-error', { defaultValue: 'That did not go through. Check your connection and try again.' })}
        </FieldError>
      )}
    </BingoSection>
  );
}
