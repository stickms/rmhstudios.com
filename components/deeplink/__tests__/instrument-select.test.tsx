// @vitest-environment node
/**
 * The Instrument modules' "Show on screen" buttons are toggle buttons: the module on the screen says "On screen" and is
 * `aria-pressed="true"`; each of the others says "Show on screen" and is `aria-pressed="false"`. Rendered to HTML (the
 * suite has no DOM), so this checks the state a screen reader would find, for the page as it opens and for a `Module`
 * in either state.
 */
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: Record<string, unknown> & { defaultValue?: string }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, className }: { children?: unknown; className?: string }) => createElement('a', { className }, children as never),
}));

const { InstrumentPage, Module } = await import('../pages/InstrumentPage');

const buttons = (html: string) =>
  [...html.matchAll(/<button type="button" class="in-select" aria-pressed="(true|false)"[^>]*>([^<]*)<\/button>/g)].map((m) => ({ pressed: m[1], label: m[2] }));

describe('the Instrument module selector', () => {
  it('opens with the first module on screen and the other four offered', () => {
    const b = buttons(renderToString(createElement(InstrumentPage)));
    expect(b).toEqual([
      { pressed: 'true', label: 'On screen' },
      { pressed: 'false', label: 'Show on screen' },
      { pressed: 'false', label: 'Show on screen' },
      { pressed: 'false', label: 'Show on screen' },
      { pressed: 'false', label: 'Show on screen' },
    ]);
  });

  it('a module reports aria-pressed from its active flag, with the matching label', () => {
    const render = (active: boolean) => buttons(renderToString(createElement(Module, { id: 'nyq', num: '02', title: 'Sampling', active, onSelect: () => {}, children: null })));
    expect(render(true)).toEqual([{ pressed: 'true', label: 'On screen' }]);
    expect(render(false)).toEqual([{ pressed: 'false', label: 'Show on screen' }]);
  });
});
