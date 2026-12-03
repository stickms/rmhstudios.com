/**
 * The page shell keeps its single reading column unless a screen asks for more: `aside` (a side panel,
 * after the content in the document so a phone stacks it below) or `wide` (a wider column from `lg`).
 */
import { describe, expect, it, vi } from 'vitest';
import { createInstance } from 'i18next';
import { I18nextProvider, initReactI18next } from 'react-i18next';
import { renderToStaticMarkup } from 'react-dom/server';
import type { ReactNode } from 'react';

vi.mock('@tanstack/react-router', () => ({
  Link: ({ children, to, className }: { children: ReactNode; to: string; className?: string }) => (
    <a href={to} className={className}>
      {children}
    </a>
  ),
}));
vi.mock('./ModeToggle', () => ({ ModeToggle: () => null }));

import { Shell } from './Shell';

const i18n = createInstance();
void i18n.use(initReactI18next).init({ lng: 'en', fallbackLng: 'en', ns: ['c-rmhmusic'], defaultNS: 'c-rmhmusic', resources: {} });

const html = (props: Partial<Parameters<typeof Shell>[0]> = {}) =>
  renderToStaticMarkup(
    <I18nextProvider i18n={i18n}>
      <Shell title="Songs" {...props}>
        <p>content</p>
      </Shell>
    </I18nextProvider>,
  );

describe('Shell', () => {
  it('is the single reading column by default', () => {
    const out = html();
    expect(out).toContain('max-w-3xl');
    expect(out).not.toContain('lg:max-w-6xl');
    expect(out).not.toContain('<aside');
  });

  it('grows from lg when wide, without a side panel', () => {
    const out = html({ wide: true });
    expect(out).toContain('lg:max-w-6xl');
    expect(out).not.toContain('<aside');
  });

  it('puts the side panel after the content, labelled, in a wider column', () => {
    const out = html({ aside: <nav>folders</nav> });
    expect(out).toContain('lg:max-w-6xl');
    expect(out).toMatch(/<aside[^>]*aria-label="Options"/);
    expect(out.indexOf('content')).toBeLessThan(out.indexOf('folders'));
  });
});
