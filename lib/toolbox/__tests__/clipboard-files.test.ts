import { describe, expect, it } from 'vitest';
import { acceptsFile, filesFromClipboard, filesFromPaste, pasteButtonHelps } from '../clipboard-files';

const png = new File(['x'], 'image.png', { type: 'image/png' });
const pasteOf = (files: File[], types: string[]) => ({ files: files as unknown as FileList, types });
/** An element inside one that matches `selector`. */
const within = (tag: 'textarea' | 'page' | 'editor') => ({
  closest: (selector: string) => (tag === 'textarea' ? selector.includes('textarea') : tag === 'editor' ? selector.includes('contenteditable') : false) || null,
});

describe('files off the clipboard', () => {
  it('matches a file against an accept list by type, kind and extension', () => {
    expect(acceptsFile(png)).toBe(true);
    expect(acceptsFile(png, 'image/*')).toBe(true);
    expect(acceptsFile(png, 'audio/*, .PNG')).toBe(true);
    expect(acceptsFile(png, 'video/*,image/gif')).toBe(false);
    expect(acceptsFile({ name: 'a.mkv', type: '' }, 'video/*,.mkv')).toBe(true);
  });

  it('offers the Paste button only to tools that take a still picture', () => {
    expect(pasteButtonHelps()).toBe(true);
    expect(pasteButtonHelps('image/*,video/*')).toBe(true);
    expect(pasteButtonHelps('video/*,audio/*,image/gif,.mkv')).toBe(false);
  });

  it('takes a pasted file on the page, and in a text field that has no use for it', () => {
    expect(filesFromPaste(pasteOf([png], ['Files']), within('page'))).toEqual([png]);
    expect(filesFromPaste(pasteOf([png], ['Files']), within('textarea'))).toEqual([png]);
    expect(filesFromPaste(pasteOf([png], ['text/plain', 'Files']), within('page'))).toEqual([png]);
  });

  it('leaves text to the field it is pasted in', () => {
    expect(filesFromPaste(pasteOf([png], ['text/plain', 'Files']), within('textarea'))).toEqual([]);
    expect(filesFromPaste(pasteOf([png], ['Files']), within('editor'))).toEqual([]);
    expect(filesFromPaste(pasteOf([], ['text/plain']), within('page'))).toEqual([]);
    expect(filesFromPaste(null, null)).toEqual([]);
  });

  it('names the pictures read by the button, one for each item, and skips text', async () => {
    const item = (...types: string[]) => ({ types, getType: async (type: string) => new Blob([type], { type }) });
    const files = await filesFromClipboard([item('text/html', 'image/png'), item('text/plain'), item('image/jpeg'), item('image/svg+xml', 'image/png')]);
    expect(files.map((f) => [f.name, f.type])).toEqual([
      ['pasted.png', 'image/png'],
      ['pasted.jpg', 'image/jpeg'],
      ['pasted.svg', 'image/svg+xml'],
    ]);
  });
});
