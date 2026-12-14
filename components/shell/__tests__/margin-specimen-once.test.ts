import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

describe('the margin draws one specimen', () => {
  it('renders MarginSpecimen once in each of its two branches (takeover and default)', () => {
    // A merge once kept both of two placements, and the margin drew two point-clouds, one under the other.
    const src = readFileSync('components/shell/MarginColumn.tsx', 'utf8');
    expect(src.match(/<MarginSpecimen \/>/g)).toHaveLength(2);
    expect(src).not.toMatch(/<MarginDock past=\{past\} \/>\s*<MarginSpecimen \/>/);
  });
});
