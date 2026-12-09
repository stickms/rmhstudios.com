// @vitest-environment node
/**
 * A press on a part-hidden tab at a strip's edge must land (components/ui/tabs.tsx). The press focuses the tab; the
 * strip's focus reveal scrolled it instantly 40-60px, so the release landed elsewhere and the pick was lost (/news
 * categories at 1280, /explore's Search categories on a 390px touch screen). Focus from a pointer takes no instant
 * reveal: the pick's own smooth reveal brings the tab into view after the click. Keyboard focus still reveals at once.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const SRC = readFileSync(join(__dirname, '../tabs.tsx'), 'utf8');
const focusIn = SRC.slice(SRC.indexOf('const onFocusIn'), SRC.indexOf("el.addEventListener('focusin', onFocusIn)"));

describe('Tabs: a pointer press on an edge tab is not scrolled out from under itself', () => {
  it('skips the instant focus reveal while a press is in progress', () => {
    expect(focusIn).toMatch(/if \(pressed \|\| el\.hasAttribute\('data-tab-gliding'\)\) return;/);
    expect(focusIn).toContain('revealTab(target, false)');
  });

  it('marks the press at pointerdown and ends it at the click, the gesture’s cancel or any key', () => {
    expect(SRC).toMatch(/el\.addEventListener\('pointerdown', onPress, true\)/);
    expect(SRC).toMatch(/el\.addEventListener\('pointercancel', onRelease, true\)/);
    expect(SRC).toMatch(/el\.addEventListener\('click', onRelease\)/);
    expect(SRC).toMatch(/window\.addEventListener\('keydown', onRelease, true\)/);
    // Not at pointerup: on a touch screen the tap's focus (its compatibility mousedown) comes after pointerup.
    expect(SRC).not.toMatch(/addEventListener\('pointerup', onRelease/);
  });

  it('removes every press listener with the strip', () => {
    expect(SRC.match(/removePress\(\);/g)).toHaveLength(2);
    expect(SRC).toMatch(/window\.removeEventListener\('keydown', onRelease, true\)/);
  });

  it('still brings a picked tab into view smoothly, at the press', () => {
    const lead = SRC.slice(SRC.indexOf('const leadGlide = useCallback'), SRC.indexOf('useEffect(() => () => clearTimeout(leadTimerRef.current)'));
    expect(lead).toContain('revealTab(tab, true)');
  });
});
