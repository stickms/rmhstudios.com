/**
 * The journal's editor: one form for a new entry and for editing one. Loaded on demand because it carries the zod
 * schema the server also uses, so what the form accepts is exactly what the endpoint accepts.
 */
import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { JOURNAL_BODY_MAX, JOURNAL_TITLE_MAX } from '@features/rmhcharacters/engine/journal';
import {
  createJournalEntryApi,
  updateJournalEntryApi,
  type JournalEntry,
} from '@features/rmhcharacters/engine/journal.contract';
import { createEntryBody } from '@features/rmhcharacters/engine/journal-schema';

type Field = 'title' | 'body' | 'sessionOn';

export function PartyJournalEditor({
  partyId,
  entry,
  onCancel,
  onSaved,
}: {
  partyId: string;
  /** The entry being edited, or null for a new one. */
  entry: JournalEntry | null;
  onCancel: () => void;
  onSaved: (entry: JournalEntry) => void;
}) {
  const { t } = useTranslation('party-journal');
  const refusalText = useRefusalText();
  const [title, setTitle] = useState(entry?.title ?? '');
  const [body, setBody] = useState(entry?.body ?? '');
  const [sessionOn, setSessionOn] = useState(entry?.sessionOn ?? '');
  const [pinned, setPinned] = useState(entry?.pinned ?? false);
  const [invalid, setInvalid] = useState<Field | null>(null);
  const [saving, setSaving] = useState(false);

  const fieldError: Record<Field, string> = {
    title: t('editor.titleInvalid', {
      defaultValue: 'Give the entry a title of up to {{max}} characters.',
      max: JOURNAL_TITLE_MAX,
    }),
    body: t('editor.bodyInvalid', {
      defaultValue: 'Write something, up to {{max}} characters.',
      max: JOURNAL_BODY_MAX,
    }),
    sessionOn: t('editor.dayInvalid', { defaultValue: 'Pick a real date, or leave it empty.' }),
  };

  const save = async () => {
    const parsed = createEntryBody.safeParse({ title, body, sessionOn: sessionOn === '' ? null : sessionOn });
    if (!parsed.success) {
      const first = parsed.error.issues[0]?.path[0];
      setInvalid(first === 'body' || first === 'sessionOn' ? first : 'title');
      return;
    }
    setInvalid(null);
    setSaving(true);
    try {
      const fields = { title: parsed.data.title, body: parsed.data.body, sessionOn: parsed.data.sessionOn ?? null };
      const res = entry
        ? await api(updateJournalEntryApi, {
            params: { id: partyId, entryId: entry.id },
            // The pin is sent only when it changed, so saving words never re-pins an entry.
            body: pinned !== entry.pinned ? { ...fields, pinned } : fields,
          })
        : await api(createJournalEntryApi, { params: { id: partyId }, body: { ...fields, pinned } });
      toast.success(t('editor.saved', { defaultValue: 'Entry saved.' }));
      onSaved(res.entry);
    } catch (error) {
      toast.error(refusalText(error));
      setSaving(false);
    }
  };

  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <h2 className="text-lg font-semibold text-app-text">
        {entry
          ? t('editor.editTitle', { defaultValue: 'Edit entry' })
          : t('editor.newTitle', { defaultValue: 'New entry' })}
      </h2>
      <label className="flex flex-col gap-1 text-sm text-app-text">
        {t('editor.title', { defaultValue: 'Title' })}
        <Input
          value={title}
          maxLength={JOURNAL_TITLE_MAX}
          dir="auto"
          aria-invalid={invalid === 'title'}
          onChange={(e) => setTitle(e.target.value)}
        />
        {invalid === 'title' ? (
          <span role="alert" className="text-sm text-app-danger">
            {fieldError.title}
          </span>
        ) : null}
      </label>
      <label className="flex flex-col gap-1 text-sm text-app-text">
        {t('editor.day', { defaultValue: 'Session date (optional)' })}
        <Input
          type="date"
          value={sessionOn}
          aria-invalid={invalid === 'sessionOn'}
          onChange={(e) => setSessionOn(e.target.value)}
        />
        {invalid === 'sessionOn' ? (
          <span role="alert" className="text-sm text-app-danger">
            {fieldError.sessionOn}
          </span>
        ) : null}
      </label>
      <label className="flex flex-col gap-1 text-sm text-app-text">
        {t('editor.body', { defaultValue: 'What happened' })}
        <Textarea
          value={body}
          maxLength={JOURNAL_BODY_MAX}
          rows={10}
          aria-invalid={invalid === 'body'}
          onChange={(e) => setBody(e.target.value)}
        />
        <span className="font-mono text-xs text-app-text-muted">
          {body.length} / {JOURNAL_BODY_MAX}
        </span>
        {invalid === 'body' ? (
          <span role="alert" className="text-sm text-app-danger">
            {fieldError.body}
          </span>
        ) : null}
      </label>
      <label className="flex items-center gap-2 text-sm text-app-text">
        <Checkbox checked={pinned} onChange={(e) => setPinned(e.target.checked)} />
        {t('editor.pin', { defaultValue: 'Pin this entry to the top (replaces the current pin)' })}
      </label>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" variant="primary" disabled={saving}>
          {t('editor.save', { defaultValue: 'Save entry' })}
        </Button>
        <Button type="button" onClick={onCancel} disabled={saving}>
          {t('editor.cancel', { defaultValue: 'Cancel' })}
        </Button>
      </div>
    </form>
  );
}
