import { describe, expect, it } from 'vitest';
import { changeCase, compareFiles, DEFAULT_NUMBERING, joinPart, numberList, parseTitles, partAfterMove, replaceText, startPart, tidyText } from '@/lib/toolbox/metadata/batch';
import { FORMATS } from '@/lib/toolbox/metadata/formats';
import { familyFields, isValidDate, LAYOUTS } from '@/lib/toolbox/metadata/fields';
import { fromFileName, guessPattern, parsePattern, toFileName } from '@/lib/toolbox/metadata/patterns';
import type { Fields } from '@/lib/toolbox/metadata/types';

const MUSIC = { order: 'track', total: 'trackTotal', part: 'disc', partTotal: 'discTotal' } as const;
const discs = (...d: number[]): Fields[] => d.map((n) => ({ disc: String(n) }));

describe('numbering an album', () => {
  it('counts one disc without giving it a disc number', () => {
    expect(numberList([{}, {}, {}], MUSIC, DEFAULT_NUMBERING)).toEqual([1, 2, 3].map((n) => ({ track: String(n), trackTotal: '3' })));
  });

  it('starts again on each disc', () => {
    expect(numberList(discs(1, 1, 2), MUSIC, DEFAULT_NUMBERING).map((f) => [f.track, f.trackTotal, f.disc, f.discTotal])).toEqual([['1', '2', '1', '2'], ['2', '2', '1', '2'], ['1', '1', '2', '2']]);
  });

  it('counts on across discs when told to, and from another number', () => {
    expect(numberList(discs(1, 1, 2), MUSIC, { start: 5, restart: false, totals: false }).map((f) => [f.track, f.trackTotal, f.discTotal])).toEqual([['5', '', ''], ['6', '', ''], ['7', '', '']]);
  });

  it('splits, joins and moves between discs', () => {
    expect(startPart([1, 1, 1, 2], 2)).toEqual([1, 1, 2, 3]);
    expect(joinPart([1, 1, 2, 3], 2)).toEqual([1, 1, 1, 2]);
    expect(partAfterMove([1, 1, 2], 2)).toBe(1);
    expect(partAfterMove([2, 2], 0)).toBe(2);
  });

  it('sorts by number, disc first, and names the way people count', () => {
    const files = [{ name: '10.mp3', fields: { track: '2', disc: '2' } }, { name: '2.mp3', fields: { track: '10', disc: '1' } }, { name: '1.mp3', fields: { track: '9', disc: '1' } }];
    const by = (s: 'number' | 'name') => [...files].sort((a, b) => compareFiles(a, b, s, MUSIC)).map((f) => f.name);
    expect(by('number')).toEqual(['1.mp3', '2.mp3', '10.mp3']);
    expect(by('name')).toEqual(['1.mp3', '2.mp3', '10.mp3']);
  });
});

describe('titles from a pasted list', () => {
  it('drops numbers and lengths when every line has them', () => {
    expect(parseTitles('1. Intro 0:45\n2. 99 Problems 3:54\n\n3. Outro (1:02)')).toEqual(['Intro', '99 Problems', 'Outro']);
  });
  it('leaves titles that merely begin with a number', () => {
    expect(parseTitles('99 Problems\nIntro')).toEqual(['99 Problems', 'Intro']);
  });
});

describe('text tools', () => {
  it('changes case, finds and replaces, and tidies', () => {
    expect(changeCase('THE END OF THE LINE', 'title')).toBe('The End of the Line');
    expect(changeCase('élan VITAL', 'sentence')).toBe('Élan vital');
    expect(replaceText('Song (Live) [live]', 'live', '$&', false)).toBe('Song ($&) [$&]');
    expect(replaceText('Song (Live)', 'live', 'x', true)).toBe('Song (Live)');
    expect(tidyText('  My__song ')).toBe('My song');
    expect(tidyText(' a   b ')).toBe('a b');
  });
});

describe('file names', () => {
  it('reads tags from names', () => {
    expect(fromFileName('01 - Artist - Song.mp3', '{track} - {artist} - {title}')).toEqual({ track: '1', artist: 'Artist', title: 'Song' });
    expect(fromFileName('no_number_here.mp3', '{track} {title}')).toBeNull();
    expect(parsePattern('{nonsense}')).toBeNull();
    expect(guessPattern(['01 One.mp3', '02 Two.mp3'], FORMATS.mp3.fields)).toBe('{track} {title}');
    expect(guessPattern(['Show S01E02 Pilot.mp4'], FORMATS.mp4.fields)).toBe('{show} S{season}E{episode} {title}');
  });

  it('makes names from tags, with folders, and drops separators beside a missing value', () => {
    const fields: Fields = { track: '3', title: 'A/B: C?', album: 'Al', albumArtist: 'Me' };
    expect(toFileName('x.flac', '{albumArtist}/{album}/{track} {title}', fields)).toMatch(/^Me\/Al\/03 A-B[^/:?]*C[^/:?]*\.flac$/);
    expect(toFileName('x.mp3', '{track} - {title}', { title: 'Song' })).toBe('Song.mp3');
    expect(toFileName('x.mp3', '{track} - {title}', {})).toBeNull();
    expect(toFileName('x.mp3', '../../{title}', { title: '..' })).not.toMatch(/\.\.\//);
  });
});

describe('fields', () => {
  it('lists each field a format holds exactly once', () => {
    for (const f of Object.values(FORMATS)) {
      const { main, more } = familyFields(f.family, f.fields);
      expect(new Set([...main, ...more]).size, f.id).toBe(main.length + more.length);
      expect(new Set([...main, ...more]), f.id).toEqual(new Set(f.fields));
      expect(LAYOUTS[f.family].row.every((x) => f.fields.has(x)), f.id).toBe(true);
    }
  });
  it('knows a date', () => {
    for (const d of ['1999', '1999-12', '1999-12-31', '2024-03-09T14:05:00', '2024-03-09T14:05:00+01:00']) expect(isValidDate(d), d).toBe(true);
    for (const d of ['99', '1999-13', '1999-12-32', 'June 1999', '1999-']) expect(isValidDate(d), d).toBe(false);
  });
});
