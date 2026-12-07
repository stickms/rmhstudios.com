import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { renderToStaticMarkup } from 'react-dom/server';
import { Button } from '../button';
import { Switch } from '../switch';
import { Slider } from '../slider';
import { Badge } from '../badge';
import { Skeleton } from '../skeleton';

const css = (p: string) => readFileSync(join(__dirname, '../../..', p), 'utf8');

describe('Steel controls (plan section 6)', () => {
  it('Button has exactly the K1 to K3 variants plus danger, at 36px (44px on touch)', () => {
    const src = css('components/ui/button.tsx');
    const block = src.slice(src.indexOf('variant: {'), src.indexOf('size: {'));
    expect([...block.matchAll(/^\s{8}([a-z]+):/gm)].map((m) => m[1])).toEqual(['default', 'primary', 'ghost', 'danger']);
    const html = renderToStaticMarkup(<Button>Go</Button>);
    expect(html).toContain('h-9');
    expect(html).toContain('pointer-coarse:h-11');
    expect(html).toContain('bg-site-surface'); // K1
    expect(renderToStaticMarkup(<Button variant="primary">Go</Button>)).toContain('bg-site-accent'); // K2
    expect(html).not.toContain('data-fluid-press');
    expect(html).not.toContain('data-jelly');
  });

  it('the switch is a plain toggle: a 44x20 track and a round thumb, no chrome', () => {
    const html = renderToStaticMarkup(<Switch checked={false} onCheckedChange={() => {}} aria-label="x" />);
    expect(html).toContain('role="switch"');
    expect(html).toContain('h-5 w-11');
    expect(html).toContain('translate-x-0');
    expect(html).not.toMatch(/chrome/);
    const on = renderToStaticMarkup(<Switch checked onCheckedChange={() => {}} aria-label="x" />);
    expect(on).toContain('translate-x-6');
    expect(on).toContain('bg-site-accent');
    expect(on).toContain('aria-checked="true"');
  });

  it('the slider is plain: a 4px track, an accent range and a round thumb, no chrome', () => {
    const html = renderToStaticMarkup(<Slider defaultValue={[30]} aria-label="v" />);
    expect(html).toContain('h-11'); // 44px hit area
    expect(html).toContain('data-[orientation=horizontal]:h-1');
    expect(html).toContain('slider-range');
    expect(html).toContain('right:70%');
    expect(html).toContain('size-4');
    expect(html).not.toMatch(/chrome/);
  });

  it('K9: a tag is 11px, 500, muted, 1px border, 4px radius, 1px 6px', () => {
    const html = renderToStaticMarkup(<Badge>New</Badge>);
    for (const c of ['text-caption', 'font-medium', 'border-site-border', 'text-site-text-muted', 'rounded-site-sm', 'px-1.5', 'py-px']) {
      expect(html).toContain(c);
    }
  });

  it('M6: a skeleton is a still --site-bg-subtle block', () => {
    const html = renderToStaticMarkup(<Skeleton className="h-4" />);
    expect(html).toContain('bg-site-bg-subtle');
    expect(html).not.toMatch(/animate-|shimmer/);
  });

  it('the chrome stylesheet no longer styles control thumbs', () => {
    const c = css('app/styles/steel-chrome.css');
    expect(c).toMatch(/@property --c \{\s*syntax: '<number>';\s*inherits: true;\s*initial-value: 0;/);
    expect(c).not.toMatch(/\.chrome-(host|thumb|row)\s*[{:,]/);
  });
});
