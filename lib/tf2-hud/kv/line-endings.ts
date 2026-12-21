/**
 * Valve's files end their lines with CRLF and the code editor's document holds LF, so a text goes in
 * through `toEditor` and comes back through `fromEditor`: opening a file changes nothing, and an edit
 * keeps the line endings the file came with.
 */

export type LineEnding = '\n' | '\r\n';

export const lineEndingOf = (text: string): LineEnding => (text.includes('\r\n') ? '\r\n' : '\n');

export const toEditor = (text: string): string => text.replace(/\r\n?/g, '\n');

export const fromEditor = (doc: string, ending: LineEnding): string => (ending === '\n' ? doc : doc.replace(/\n/g, ending));

/** Where an offset into the file is in the editor's document. */
export const offsetInEditor = (text: string, offset: number): number => toEditor(text.slice(0, offset)).length;
