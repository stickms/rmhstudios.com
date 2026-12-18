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
vi.mock('@tanstack/react-router', () => ({
  Link: ({ to, children, className }: { to: string; children?: unknown; className?: string }) => createElement('a', { href: to, className }, children as never),
}));

describe('the reports, on the paper', () => {
  it('the feature leak keeps its figures, its facts, its nine departures and its ledger, with no folio left', async () => {
    const { CovidPage } = await import('@/components/covid/CovidPage');
    const out = renderToString(createElement(CovidPage));
    expect(out).toContain('class="pp-record"');
    expect(out).toContain('Feature Leak');
    expect(out).toContain('Case RMH-OPI-2026-0417');
    expect(out.match(/class="pp-leak-fact"/g)).toHaveLength(5);
    expect(out.match(/E-0\d/g)).toHaveLength(9);
    expect(out).toContain('class="pp-table"');
    expect(out).toContain('identical');
    expect(out).toContain('href="#contents"');
    expect(out).not.toMatch(/folio|settle-title|class="lk-|vellum|walnut/);
    expect(out).not.toContain('<h1></h1>');
  });

  it('the optimization report keeps its four figures and its lap table, and its bars have their table', async () => {
    const { OptimizationPage } = await import('@/components/optimization/OptimizationPage');
    const out = renderToString(createElement(OptimizationPage));
    expect(out).toContain('Speed you can');
    expect(out).toContain('class="pp-bars"');
    for (const n of ['292 KB', '~40 s', '50 ms', '40–110 s', '866']) expect(out).toContain(n);
    expect(out).toContain('Performance improvements with their before and after measurements.');
    expect(out).toContain('href="#contents"');
    expect(out).not.toMatch(/folio|settle-title|class="op-|chronograph|vellum/i);
  });

  it('the psychology report numbers its findings and credits each picture', async () => {
    const { default: PsychologyPage } = await import('@/components/rmh-research/PsychologyPage');
    const out = renderToString(createElement(PsychologyPage));
    expect(out).toContain('The Zeigarnik effect');
    expect(out.match(/class="pp-psy-row"/g)?.length).toBeGreaterThanOrEqual(18);
    expect(out).toContain('photo by');
    expect(out).toContain('What we choose not to do');
    expect(out).not.toMatch(/folio|class="ps-|vellum/);
  });
});
