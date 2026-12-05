/**
 * The library's presentational parts: an empty list says what to do next, songs show as cards with the
 * grid classes that widen from `lg`, and the folder panel lists "All songs" and each folder with its
 * rename and delete actions.
 */
import { describe, expect, it, vi } from 'vitest';
import { createInstance } from 'i18next';
import { I18nextProvider, initReactI18next } from 'react-i18next';
import { renderToStaticMarkup } from 'react-dom/server';
import type { ReactNode } from 'react';

vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, className }: { children: ReactNode; className?: string }) => (
    <a className={className}>{children}</a>
  ),
}));

import type { FolderRow, SongSummary } from '@/lib/rmhmusic/songbook/songbook-schema';
import { FolderPicker } from './FolderPicker';
import { SongGrid } from './SongGrid';

const i18n = createInstance();
void i18n
  .use(initReactI18next)
  .init({ lng: 'en', fallbackLng: 'en', ns: ['c-rmhmusic'], defaultNS: 'c-rmhmusic', resources: {} });
const wrap = (node: ReactNode) => renderToStaticMarkup(<I18nextProvider i18n={i18n}>{node}</I18nextProvider>);

const song = (over: Partial<SongSummary> = {}): SongSummary => ({
  id: 's1',
  title: 'Blackbird',
  composer: 'Paul McCartney',
  instrument: 'guitar',
  tags: ['fingerstyle'],
  visibility: 'private',
  hidden: false,
  source: 'editor',
  bytes: 100,
  mine: true,
  updatedAt: '2026-12-03T00:00:00.000Z',
  ...over,
});

describe('SongGrid', () => {
  it('says what to do when there are no songs', () => {
    const out = wrap(<SongGrid songs={[]} empty={<p>You have no songs yet.</p>} />);
    expect(out).toContain('You have no songs yet.');
    expect(out).not.toContain('<ul');
  });

  it('draws a card per song, a column on a phone and more from lg', () => {
    const out = wrap(
      <SongGrid songs={[song(), song({ id: 's2', title: 'Hey Jude', visibility: 'public' })]} empty={null} />,
    );
    expect(out).toContain('Blackbird');
    expect(out).toContain('Hey Jude');
    expect(out).toContain('lg:grid-cols-2');
    expect(out).toContain('xl:grid-cols-3');
    expect(out).toContain('Guitar · Private · fingerstyle');
    expect(out).toContain('Guitar · Public');
  });

  it('names the instrument but not who can see a song that is not the viewer’s', () => {
    expect(wrap(<SongGrid songs={[song({ mine: false, visibility: 'public' })]} empty={null} />)).toContain(
      'Guitar · fingerstyle',
    );
  });

  it('puts the actions under the card', () => {
    expect(wrap(<SongGrid songs={[song()]} empty={null} actions={() => <button>Make public</button>} />)).toContain(
      'Make public',
    );
  });
});

const folder = (id: string, name: string, parentId: string | null = null, songCount = 0): FolderRow => ({
  id,
  name,
  parentId,
  songCount,
});

describe('FolderPicker', () => {
  const noop = () => undefined;
  const picker = (selected: string | null, folders: FolderRow[]) =>
    wrap(
      <FolderPicker
        folders={folders}
        selected={selected}
        onSelect={noop}
        onCreate={noop}
        onRename={noop}
        onDelete={noop}
      />,
    );

  it('lists All songs and a new-folder action even with no folders', () => {
    const out = picker(null, []);
    expect(out).toContain('All songs');
    expect(out).toContain('New folder');
  });

  it('lists each folder with its count, rename and delete, and marks the open one', () => {
    const out = picker('f2', [folder('f1', 'Setlist', null, 3), folder('f2', 'Blackbird parts', 'f1', 2)]);
    expect(out).toContain('Setlist');
    expect(out).toContain('Rename Setlist');
    expect(out).toContain('Delete Blackbird parts');
    expect(out.match(/aria-current="true"/g)).toHaveLength(1);
  });
});
