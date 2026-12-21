import { describe, expect, it } from 'vitest';
import { fromEditor, lineEndingOf, offsetInEditor, toEditor } from './line-endings';

describe('line endings between a HUD file and the code editor', () => {
  it('gives a CRLF file back byte for byte, and keeps CRLF in what is added', () => {
    const file = '"a.res"\r\n{\r\n\t"P"\r\n}\r\n';
    expect(fromEditor(toEditor(file), lineEndingOf(file))).toBe(file);
    expect(fromEditor(`${toEditor(file)}x\n`, lineEndingOf(file))).toBe(`${file}x\r\n`);
    expect(fromEditor('a\nb', lineEndingOf('a\nb'))).toBe('a\nb');
  });

  it('finds the same place in both', () => {
    const file = '"a.res"\r\n{\r\n\t"P"\r\n}\r\n';
    expect(toEditor(file).slice(offsetInEditor(file, file.indexOf('"P"')))).toMatch(/^"P"/);
  });
});
