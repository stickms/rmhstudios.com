import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { List as ListIcon } from 'lucide-react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { EmptyState } from '@/components/ui/empty-state';
import {
  DIRECTORY_LIST_CLASS,
  DIRECTORY_ROW_CLASS,
  DirectoryFact,
  DirectoryItem,
  DirectoryTag,
} from '@/components/ui/directory-item';
import type { ListView } from '@/lib/lists/constants';
import { api } from '@/lib/contract/client';
import { createListApi } from '@/lib/lists/lists.contract';

/**
 * The caller's lists of accounts. "New list" is the page's action at the end of the tab row (FeedsPage), so the
 * naming row here is controlled: `creating` opens it, `onCreatingChange(false)` closes it.
 */
export function ListsManager({
  initial,
  creating,
  onCreatingChange: setCreating,
}: {
  initial: ListView[];
  creating: boolean;
  onCreatingChange: (creating: boolean) => void;
}) {
  const { t } = useTranslation('c-lists');
  const [lists, setLists] = useState(initial);
  const [name, setName] = useState('');

  async function create() {
    const trimmed = name.trim();
    if (!trimmed) return;
    try {
      const { list } = await api(createListApi, { body: { name: trimmed } });
      setLists((prev) => [list, ...prev]);
      setName('');
      setCreating(false);
      toast.success(t('created', { defaultValue: 'List created' }));
    } catch {
      toast.error(t('error', { defaultValue: "Couldn't create the list" }));
    }
  }

  return (
    <div className="pt-2 pb-12">
      {creating && (
        <div className="mb-4 flex gap-2">
          <Input
            value={name}
            onChange={(e) => setName(e.target.value.slice(0, 50))}
            onKeyDown={(e) => {
              if (e.key === 'Enter') void create();
              if (e.key === 'Escape') setCreating(false);
            }}
            placeholder={t('name-placeholder', { defaultValue: 'List name' })}
            aria-label={t('name-placeholder', { defaultValue: 'List name' })}
            autoFocus
          />
          <Button variant="default" onClick={create}>
            {t('create', { defaultValue: 'Create' })}
          </Button>
        </div>
      )}

      {lists.length === 0 ? (
        <EmptyState
          icon={ListIcon}
          title={t('empty-title', { defaultValue: 'No lists yet' })}
          description={t('empty-desc', {
            defaultValue: 'Group accounts and read them as their own feed.',
          })}
        />
      ) : (
        <ul className={DIRECTORY_LIST_CLASS}>
          {lists.map((l) => (
            <li key={l.id} className={DIRECTORY_ROW_CLASS}>
              {/* A directory entry, as Communities: a squircle tile with an ink glyph, the name, and its facts. */}
              <DirectoryItem
                to={`/lists/${l.id}`}
                media={<ListIcon aria-hidden className="size-6" strokeWidth={1.5} />}
                title={l.name}
                tag={l.pinned ? <DirectoryTag>{t('pinned', { defaultValue: 'Pinned' })}</DirectoryTag> : undefined}
                meta={
                  <>
                    <DirectoryFact>
                      {t('member-count', {
                        count: l.memberCount,
                        defaultValue_one: '{{count}} member',
                        defaultValue_other: '{{count}} members',
                      })}
                    </DirectoryFact>
                    <DirectoryFact>
                      {l.visibility === 'UNLISTED'
                        ? t('visibility-unlisted', { defaultValue: 'Unlisted' })
                        : t('visibility-private', { defaultValue: 'Private' })}
                    </DirectoryFact>
                  </>
                }
              />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
