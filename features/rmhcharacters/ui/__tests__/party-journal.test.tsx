/**
 * The journal's list and reader rendered to markup (no DOM). Pins what the phone layout and the privacy rules need from
 * the markup: a long title truncates and lets its date wrap below, member text carries `dir="auto"` and is plain text
 * (never a link), a removed entry is a line of words with no text of its own, and the controls match the viewer (the game
 * master edits, pins and deletes; a player reports).
 */
import i18next from 'i18next';
import type { ReactElement } from 'react';
import { I18nextProvider } from 'react-i18next';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { ConfirmProvider } from '@/components/ui/confirm-dialog';
import type { JournalEntry } from '../../engine/journal.contract';
import { EntryList, Reader } from '../PartyJournal';

const i18n = i18next.createInstance();
await i18n.init({ lng: 'en', fallbackLng: 'en', resources: {}, interpolation: { escapeValue: false } });
const render = (el: ReactElement) =>
  renderToStaticMarkup(
    <I18nextProvider i18n={i18n}>
      <ConfirmProvider>{el}</ConfirmProvider>
    </I18nextProvider>,
  );

const entry = (over: Partial<JournalEntry> = {}): JournalEntry => ({
  id: 'e1',
  title: 'The heist',
  body: 'We met in a tavern.\n\nVisit https://example.com now',
  sessionOn: '2026-12-06',
  pinned: false,
  createdAt: 1_800_000_000_000,
  updatedAt: 1_800_000_000_000,
  removed: false,
  ...over,
});

const noop = () => undefined;

describe('the entry list', () => {
  const list = (entries: JournalEntry[], canWrite = false) =>
    render(<EntryList entries={entries} canWrite={canWrite} partyId="p1" onOpen={noop} onDeleted={noop} />);

  it('truncates a long title, keeps the date apart so it wraps below, and gives the title its own direction', () => {
    const html = list([entry({ title: 'A very long title '.repeat(10) })]);
    expect(html).toMatch(/<span class="[^"]*\bmin-w-0\b[^"]*\bmax-w-full\b[^"]*\btruncate\b[^"]*" dir="auto">/);
    expect(html).toContain('flex-wrap');
    expect(html).toContain('shrink-0');
    expect(html).toContain('Dec 6, 2026');
  });

  it('shows only titles and dates, never an entry’s text, and marks the pinned one in words', () => {
    const html = list([entry({ pinned: true })]);
    expect(html).not.toContain('tavern');
    expect(html).toContain('aria-label="Pinned"');
  });

  it('draws a removed entry as a line of words with no text, and offers the game master a delete', () => {
    const removed = entry({ id: 'e2', title: '', body: '', removed: true });
    const asGm = list([removed], true);
    expect(asGm).toContain('Removed by a moderator');
    expect(asGm).toContain('aria-label="Delete the removed entry"');
    const asPlayer = list([removed], false);
    expect(asPlayer).toContain('Removed by a moderator');
    expect(asPlayer).not.toContain('Delete the removed entry');
  });
});

describe('the reader', () => {
  const read = (canWrite: boolean) =>
    render(
      <Reader
        partyId="p1"
        entry={entry()}
        canWrite={canWrite}
        onBack={noop}
        onEdit={noop}
        onChanged={noop}
        onDeleted={noop}
      />,
    );

  it('keeps the paragraphs, gives the text its own direction and never makes a link of it', () => {
    const html = read(false);
    expect(html).toMatch(/<p class="[^"]*whitespace-pre-wrap[^"]*" dir="auto">We met in a tavern\./);
    expect(html).toContain('https://example.com');
    expect(html).not.toContain('href="https://example.com');
    expect(html).toMatch(/<h2[^>]* dir="auto">The heist<\/h2>/);
  });

  it('offers a player Report and the game master Edit, Pin and Delete, never both', () => {
    const player = read(false);
    expect(player).toContain('Report');
    for (const word of ['Edit', 'Pin<', 'Delete']) expect(player).not.toContain(word);
    const gm = read(true);
    for (const word of ['Edit', 'Pin', 'Delete']) expect(gm).toContain(word);
    expect(gm).not.toContain('Report');
  });

  it('reads the session day in UTC so a server render and a browser agree', () => {
    expect(read(false)).toContain('Dec 6, 2026');
  });
});
