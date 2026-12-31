import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { readCss } from './css-source';

const ROOT = process.cwd();

function source(path: string) {
  return readCss(join(ROOT, path));
}

describe('spatial redesign — responsive layout contract', () => {
  it('keeps the shared mobile masthead inside narrow viewports', () => {
    const pageLayout = source('components/feed/PageLayout.tsx');
    const mobileHeader = source('components/feed/MobileHeader.tsx');
    const globals = source('app/globals.css');

    // The title span must keep `min-w-0` on BOTH paths so it can shrink inside
    // the header's flex row instead of forcing the column wider than the
    // viewport. Titles now wrap by default; explicitly compact headers can
    // opt into truncation, because a headline that cannot wrap does not
    // ellipsize on an inline span — `white-space: nowrap` applies but
    // `overflow: hidden` does not — it overflows, which is the exact failure
    // this test guards.
    expect(pageLayout).toContain(
      "wrapTitle === false ? 'block min-w-0 truncate' : 'block min-w-0 break-words'",
    );
    expect(pageLayout).toContain('data-slot="page-header-action"');
    expect(mobileHeader).toContain('max-[419px]:hidden');
    // The icon collapse applies outside the site tier only; a site page keeps the action's words on a phone.
    expect(globals).toContain("[data-slot='page-header-action']:not(.site-shell *) [data-slot='button']");
    expect(globals).toContain('top: calc(var(--safe-top) + var(--site-sticky-edge));');
  });

  it('uses a phone-first announcement layout with a full-width primary action', () => {
    const modal = source('components/feed/WhatsNewModal.tsx');

    // The changes are one column of rows at every width (Steel R3): there is no multi-column grid to override.
    expect(modal).not.toMatch(/grid-cols/);

    // The dismiss button still spans the sheet on a phone.
    expect(modal).toContain('w-full sm:ml-auto sm:w-auto');
  });

  it('lets tall dialogs scroll instead of clipping what does not fit', () => {
    // Every overlay is capped at the visible viewport by `.surface-overlay`
    // (max-block-size), so a dialog taller than a phone has exactly two
    // outcomes: it scrolls, or the overflow is unreachable. `overflow-hidden`
    // on the content element picks the second one — it overrides the Dialog
    // primitive's own `overflow-y-auto` — and that is how the announcement
    // sheet shipped with its cards and its "Got it" button below the fold and
    // nothing to scroll.
    //
    // The rule is therefore: a `DialogContent` may only clip if it also owns a
    // scrolling region inside itself (the header + `flex-1 overflow-y-auto`
    // body shape the list modals use). Asserted per file rather than by a tree
    // walk so the failure names the dialog.
    const clipping = [
      'components/feed/WhatsNewModal.tsx',
      'components/feed/ShareModal.tsx',
      'components/feed/AIImageButton.tsx',
    ].filter((file) => /<DialogContent[^>]*overflow-hidden/.test(source(file)));
    expect(clipping).toEqual([]);

    // The dialogs that DO clip pair it with an inner scroller, and cap
    // themselves in dynamic viewport units — `vh` is the toolbar-less viewport
    // on mobile Safari, which is not the one the sheet is being read in.
    for (const file of [
      'components/feed/EngagementListModal.tsx',
      'components/feed/InsightsModal.tsx',
      'components/feed/SocialListModal.tsx',
    ]) {
      const src = source(file);
      expect({ file, capped: /max-h-\[\d+dvh\]/.test(src) }).toEqual({ file, capped: true });
      expect({ file, scrolls: src.includes('overflow-y-auto') }).toEqual({ file, scrolls: true });
    }

    // …and the announcement has no stylesheet of its own to re-clip it.
    expect(source('components/feed/feed.css')).not.toContain('spatial-whats-new');
  });


  it('keeps standalone parallax pages safe-area aware without creating scroll roots', () => {
    const capital = source('components/rmh-capital/rmh-capital.css');
    const pmc = source('components/rmh-pmc/rmh-pmc.css');
    const rmhtech = source('components/rmhtech/rmhtech.css');
    const deeplink = source('components/deeplink/deeplink.css');
    const cars = source('components/rmh-cars/rmh-cars.css');
    const datacenter = source('components/rmh-datacenter/theme.css');
    const fashion = source('components/rmhfashion/site/fashion-house.css');
    const ladder = source('components/rmhladder/rmhladder.css');

    for (const stylesheet of [capital, pmc, rmhtech, deeplink, cars, datacenter, fashion, ladder]) {
      // Whitespace-blind: the ladder's sheet is Prettier-formatted (`overflow-x: clip`), the others are not.
      const compact = stylesheet.replace(/\s+/g, '');
      expect(compact).toContain('overflow-x:clip');
      expect(compact).toContain('env(safe-area-inset-top,0px)');
    }
  });

  /**
   * A column inside the shell must not claim a viewport of its own.
   *
   * `.radial-shell__main` is already `min-height: calc(100dvh -
   * var(--rad-topbar-h))`, with `padding-block` of its own and `pb-dock` on top
   * (radial.css). A column that then adds `min-h-screen` asks for a SECOND full
   * viewport underneath the first, which is roughly 245px of dead scroll at the
   * bottom of every route that does it — the scrollbar says there is more to
   * read and there is not.
   *
   * `h-screen` is worse than `min-h-screen` and worth stating separately: it is
   * `100vh`, the LARGE viewport, so on a phone it is taller than the space the
   * browser actually leaves once its toolbars are showing — `ConversationView`
   * carries a written note about exactly that. `dvh` is the unit that tracks the
   * real one.
   *
   * Twenty-five files had shipped this. That is the reason it is a gate and not
   * a comment.
   */
  it('no column inside the shell claims its own viewport height', () => {
    const walk = (dir: string, out: string[] = []): string[] => {
      let entries;
      try {
        entries = readdirSync(join(ROOT, dir), { withFileTypes: true });
      } catch {
        return out;
      }
      for (const entry of entries) {
        const rel = join(dir, entry.name).replaceAll('\\', '/');
        if (entry.isDirectory()) walk(rel, out);
        else if (entry.name.endsWith('.tsx') && !entry.name.endsWith('.test.tsx')) out.push(rel);
      }
      return out;
    };

    /**
     * One-directional, like every allowlist here. A genuinely full-height
     * surface inside the shell needs a reason naming what it is.
     */
    const ALLOWED: ReadonlyArray<{ file: string; reason: string }> = [
      {
        file: 'components/errors/Astray.tsx',
        reason:
          'The 404 and error pages. Mounted from BOTH __root (outside the shell, where a viewport-height centred block is right) and _site (inside it). It keeps min-h-dvh for the first case and carries `.error-page`, which radial.css cancels under `.radial-shell__main` for the second.',
      },
      {
        file: 'components/errors/OfflinePage.tsx',
        reason: 'The /offline route, which is outside the shell: its block is centred in the whole window.',
      },
      {
        file: 'app/routes/_site/roadmap.tsx',
        reason: 'Full-bleed timeline that paints its own isolated backdrop across the viewport.',
      },
    ];
    const allowed = new Set(ALLOWED.map((e) => e.file));

    const files = [
      ...walk('components/feed'),
      ...walk('app/routes/_site'),
      ...walk('components/errors'),
    ];
    const offenders: string[] = [];
    for (const file of files) {
      if (allowed.has(file)) continue;
      const src = readFileSync(join(ROOT, file), 'utf8')
        .replace(/\/\*[\s\S]*?\*\//g, '')
        .replace(/(^|[^:])\/\/[^\n]*/g, '$1');
      const hit = /className=[^\n]*\b(min-h-screen|h-screen|min-h-dvh)\b/.exec(src);
      if (hit) offenders.push(`${file} (${hit[1]})`);
    }
    expect(
      offenders,
      'The shell already guarantees the viewport. A column that adds its own leaves a second one of dead scroll under it.',
    ).toEqual([]);

    // Allowlist staleness — an entry that no longer trips comes out.
    const stale = ALLOWED.filter(({ file }) => {
      const src = readFileSync(join(ROOT, file), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
      return !/className=[^\n]*\b(min-h-screen|h-screen|min-h-dvh)\b/.test(src);
    }).map((e) => e.file);
    expect(stale, 'This file no longer needs excusing — remove the entry.').toEqual([]);
  });
});
