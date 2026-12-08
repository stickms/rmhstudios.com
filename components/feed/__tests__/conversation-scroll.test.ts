import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = join(__dirname, '..');
const read = (p: string) => readFileSync(join(root, p), 'utf8');

// Opening a conversation must not move the page: `scrollIntoView` scrolls every scrolling ancestor,
// the document included, so the shell's top bar slid out of view (review c3 #5).
describe('conversation thread scrolling', () => {
  it('scrolls the thread box, never the window', () => {
    const src = read('ConversationView.tsx').replace(/\/\/.*$/gm, '');
    expect(src).not.toMatch(/\.scrollIntoView\(/);
    expect(src).toMatch(/thread\.scrollTo\(/);
  });

  it('keeps the column within the viewport below the shell bar', () => {
    const css = read('conversation/conversation.css');
    expect(css).toMatch(/100svh - 56px/);
    expect(css).toMatch(/overscroll-behavior:\s*contain/);
  });
});
