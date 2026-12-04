/**
 * `useFlyoverOverscan` (FR-15) and the engine's labels (FR-2). The server render and the first client render are 0, so a
 * windowed list renders exactly what it did before the flyover existed; the labels carry literal keys in the `flyover`
 * namespace, each with its English default.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { flyoverLabels } from '../labels';
import { useFlyoverOverscan } from '../useFlyoverOverscan';

function Probe() {
  return <span data-overscan={useFlyoverOverscan()} />;
}

describe('useFlyoverOverscan', () => {
  it('is 0 on the server and on the first client render, so a windowed list is unchanged while the flyover is off', () => {
    expect(renderToStaticMarkup(<Probe />)).toBe('<span data-overscan="0"></span>');
  });
});

describe('flyoverLabels', () => {
  const t = ((key: string, options?: { defaultValue?: string; ns?: string }) =>
    `${options?.ns ?? 'common'}:${key}=${options?.defaultValue ?? ''}`) as never;

  it('has the three announcements, each in the flyover namespace with its English default', () => {
    expect(flyoverLabels(t)).toEqual({
      'engine-on': 'flyover:engine-on=Flyover on',
      'engine-off': 'flyover:engine-off=Flyover off',
      'engine-unavailable': 'flyover:engine-unavailable=Flyover is unavailable on this page',
    });
  });

  it('is in the English catalog the extractor writes, with the same text', () => {
    const catalog = JSON.parse(readFileSync(join(process.cwd(), 'locales/en/flyover.json'), 'utf8')) as Record<
      string,
      string
    >;
    expect(catalog['engine-on']).toBe('Flyover on');
    expect(catalog['engine-off']).toBe('Flyover off');
    expect(catalog['engine-unavailable']).toBe('Flyover is unavailable on this page');
  });
});
