// @vitest-environment node
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it, vi } from 'vitest';

vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (_k: string, o?: { defaultValue?: string; [k: string]: unknown }) =>
      (o?.defaultValue ?? _k).replace(/\{\{(\w+)\}\}/g, (_m, k: string) => String(o?.[k] ?? '')),
    i18n: { language: 'en' },
  }),
}));
vi.mock('@/components/rmh-research/shared', () => ({
  Crumbs: ({ items }: { items: { label: string }[] }) => createElement('nav', { className: 'crumbs' }, items.map((i) => i.label).join(' / ')),
  Arrow: () => createElement('span', { 'aria-hidden': 'true' }, '->'),
}));
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) => createElement('a', { href: to, className }, children as never),
}));

describe('the two reports, under the folio', () => {
  it('the feature leak keeps its figures, its five facts, its nine departures and its ledger, on the folio frame', async () => {
    const { CovidPage } = await import('@/components/covid/CovidPage');
    const out = renderToString(createElement(CovidPage));
    expect(out).toContain('settle-title');
    expect(out).toContain('folio-rule');
    expect(out).toContain('class="lk-head"');
    expect(out.match(/class="lk-fact"/g)).toHaveLength(5);
    expect(out.match(/class="lk-frame"/g)).toHaveLength(9);
    expect(out).toContain('class="lk-ledger"');
    expect(out).not.toContain('<h1></h1>');
  });

  it('the optimization report reads its four figures off a chronograph and keeps the lap table as text', async () => {
    const { OptimizationPage } = await import('@/components/optimization/OptimizationPage');
    const out = renderToString(createElement(OptimizationPage));
    expect(out).toContain('Speed you can');
    expect(out).toContain('class="op-watch"');
    expect(out).toContain('class="op-readouts"');
    for (const n of ['292', '40', '50', '110']) expect(out).toContain(n);
    expect(out).toContain('class="op-table"');
    expect(out).toContain('folio-rule');
  });
});
