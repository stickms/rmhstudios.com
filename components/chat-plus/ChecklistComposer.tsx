import { useRefusalText } from '@/components/errors/useRefusalText';
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ListChecks, Plus, X } from 'lucide-react';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { api } from '@/lib/contract/client';
import { createChatChecklistApi } from '@/lib/chat-plus/chat.contract';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { CHECKLIST_ITEM_MAX, CHECKLIST_MAX_ITEMS, CHECKLIST_TITLE_MAX, type ChatRef } from '@/lib/chat-plus/types';
import { IconButton } from '@/components/ui/icon-button';

/**
 * M5 — a composer button that opens a small form for a shared checklist
 * ("who's bringing what"). The posted message arrives back through `onPosted`
 * so the host view can append it like any other send.
 */
export function ChecklistComposer({
  chat,
  onPosted,
  disabled,
}: {
  chat: ChatRef;
  onPosted: (message: unknown) => void;
  disabled?: boolean;
}) {
  const { t } = useTranslation('f-messaging');
  const refusalText = useRefusalText();
  const [open, setOpen] = useState(false);
  const [title, setTitle] = useState('');
  const [items, setItems] = useState<string[]>(['', '']);
  const [busy, setBusy] = useState(false);

  const filled = items.map((i) => i.trim()).filter(Boolean);
  const valid = title.trim().length > 0 && filled.length > 0;

  const reset = () => {
    setTitle('');
    setItems(['', '']);
  };

  const submit = async () => {
    if (!valid || busy) return;
    setBusy(true);
    try {
      const data = await api(createChatChecklistApi, {
        params: {
          kind: chat.kind,
          id: chat.id,
        },
        body: {
          title: title.trim(),
          items: filled,
        },
      });
      onPosted(data.message);
      reset();
      setOpen(false);
    } catch (err) {
      toast.error(
        refusalText.maybe(err) ||
          t('checklist-failed', {
            defaultValue: 'Could not post the checklist',
          }),
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <IconButton icon={ListChecks} label={t('checklist-new', {
          defaultValue: 'New checklist',
        })} size="icon-sm" className="shrink-0" disabled={disabled} onClick={() => setOpen(true)} aria-haspopup="dialog" />
      {open && (
        <Dialog open onOpenChange={(o) => !o && setOpen(false)}>
          <DialogContent className="sm:max-w-md">
            <DialogHeader>
              <DialogTitle>
                {t('checklist-new', {
                  defaultValue: 'New checklist',
                })}
              </DialogTitle>
              <DialogDescription>
                {t('checklist-help', {
                  defaultValue: 'Everyone in this chat can tick items off. Good for who is bringing what.',
                })}
              </DialogDescription>
            </DialogHeader>
            <form
              className="flex flex-col gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                void submit();
              }}
            >
              <label className="sr-only" htmlFor="checklist-title">
                {t('checklist-title-label', {
                  defaultValue: 'Checklist title',
                })}
              </label>
              <input
                id="checklist-title"
                autoFocus
                value={title}
                maxLength={CHECKLIST_TITLE_MAX}
                onChange={(e) => setTitle(e.target.value)}
                placeholder={t('checklist-title-placeholder', {
                  defaultValue: 'Title, e.g. Game night',
                })}
                className="surface-field min-h-11 rounded-site px-3 text-sm text-site-text outline-none focus-visible:ring-2 focus-visible:ring-site-accent"
              />
              {items.map((item, i) => (
                <div key={i} className="flex items-center gap-2">
                  <input
                    value={item}
                    maxLength={CHECKLIST_ITEM_MAX}
                    onChange={(e) => setItems((prev) => prev.map((x, j) => (j === i ? e.target.value : x)))}
                    aria-label={t('checklist-item-label', {
                      index: i + 1,
                      defaultValue: 'Item {{index}}',
                    })}
                    placeholder={t('checklist-item-placeholder', {
                      index: i + 1,
                      defaultValue: 'Item {{index}}',
                    })}
                    className="surface-field min-h-11 min-w-0 flex-1 rounded-site px-3 text-sm text-site-text outline-none focus-visible:ring-2 focus-visible:ring-site-accent"
                  />
                  {items.length > 1 && (
                    <button
                      type="button"
                      onClick={() => setItems((prev) => prev.filter((_, j) => j !== i))}
                      aria-label={t('checklist-item-remove', {
                        index: i + 1,
                        defaultValue: 'Remove item {{index}}',
                      })}
                      className="flex size-11 shrink-0 items-center justify-center rounded-full text-site-text-muted hover:bg-site-surface-hover focus-visible:ring-2 focus-visible:ring-site-accent"
                    >
                      <X className="size-4" />
                    </button>
                  )}
                </div>
              ))}
              {items.length < CHECKLIST_MAX_ITEMS && (
                <Button variant="ghost" size="sm" onClick={() => setItems((prev) => [...prev, ''])}>
                  <Plus className="size-4" aria-hidden />
                  {t('checklist-add-item', {
                    defaultValue: 'Add item',
                  })}
                </Button>
              )}
              <Button type="submit" variant="default" disabled={!valid} loading={busy} className="mt-2">
                {t('checklist-post', {
                  defaultValue: 'Post checklist',
                })}
              </Button>
            </form>
          </DialogContent>
        </Dialog>
      )}
    </>
  );
}
