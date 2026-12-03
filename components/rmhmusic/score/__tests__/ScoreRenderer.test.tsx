/**
 * ScoreRenderer's server-rendered shell: the notation is drawn by VexFlow in a layout effect (client
 * only), so what the server and the first render show is the named, sized box and the cursor over it.
 */
import { describe, expect, it } from 'vitest';
import { renderToStaticMarkup } from 'react-dom/server';
import { layoutScore } from '@/lib/rmhmusic/score/layout';
import type { ScoreDoc } from '@/lib/rmhmusic/score/schema';
import { ScoreRenderer } from '../ScoreRenderer';

const doc: ScoreDoc = {
  v: 1,
  meta: {
    fifths: 0,
    beats: 4,
    beatType: 4,
    bpm: 90,
    pickup: 0,
    tuning: [40, 45, 50, 55, 59, 64],
    capo: 0,
    clef: 'treble',
    display: 'both',
  },
  measures: [
    {
      events: [0, 1, 2, 3].map(() => ({
        kind: 'note' as const,
        heads: [{ pitch: { letter: 'C' as const, alter: 0 as const, octave: 4 } }],
        dur: 'q' as const,
        dots: 0 as const,
      })),
    },
  ],
};

describe('ScoreRenderer', () => {
  it('is a named image of the score, left to right in every language', () => {
    const out = renderToStaticMarkup(<ScoreRenderer doc={doc} width={600} label="Written music of Blackbird" />);
    expect(out).toContain('role="img"');
    expect(out).toContain('aria-label="Written music of Blackbird"');
    expect(out).toContain('dir="ltr"');
  });

  it('is as tall as its layout, so the page does not move when the notation is drawn', () => {
    const out = renderToStaticMarkup(<ScoreRenderer doc={doc} width={600} label="x" />);
    expect(out).toContain(`height:${layoutScore(doc, 600).height}px`);
  });

  it('takes no room until its width is known', () => {
    expect(renderToStaticMarkup(<ScoreRenderer doc={doc} label="x" />)).toContain('height:0');
  });

  it('puts the cursor over the box of the event it names', () => {
    const box = layoutScore(doc, 600).eventBoxes[2]!;
    const out = renderToStaticMarkup(
      <ScoreRenderer doc={doc} width={600} cursor={{ measure: 0, event: 2 }} label="x" />,
    );
    expect(out).toContain(`left:${box.x}px`);
    expect(out).toContain(`width:${box.w}px`);
  });
});
