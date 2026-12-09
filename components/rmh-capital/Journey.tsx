/**
 * The journey: RMH Capital's one continuous tape, Opening, Businesses, Transactions, Our firm, then the end panel. It is
 * shown at four addresses (journey/paths.ts) and stays mounted across them: `Layout.tsx` renders it whenever the
 * matched route is one of them, so moving between those addresses never remounts it.
 *
 * - `chapter` is where it opens, read once on mount. After that the tape leads: the address follows the chapter
 *   under the marker, and a link to a chapter travels the tape there (tape/Chapter.tsx, `useChapterAddress`).
 * - Its scroller keeps one restoration id at every address, so Back from a business, a deal or any other page
 *   returns to the place the reader left.
 * - Each chapter is a component in journey/ that returns one `<Chapter>` with its panels (see tape/Chapter.tsx).
 */
import { useState } from 'react';
import { useAxes } from './chrome/axes';
import { BusinessesChapter } from './journey/BusinessesChapter';
import { DealsChapter } from './journey/DealsChapter';
import { FirmChapter } from './journey/FirmChapter';
import { OpeningChapter } from './journey/OpeningChapter';
import type { JourneyChapter } from './journey/paths';
import { Tape } from './tape/Tape';

/** The journey's scroll-restoration id, the same at all four addresses. */
export const JOURNEY_RESTORATION_ID = 'rc-journey';

export default function Journey({ chapter = 'opening' }: { chapter?: JourneyChapter }) {
  const axes = useAxes();
  const [opensAt] = useState(chapter);
  return (
    <Tape
      axis={{ label: axes.home }}
      chapter={opensAt}
      restorationId={JOURNEY_RESTORATION_ID}
      className="rc-journey"
    >
      <OpeningChapter />
      <BusinessesChapter />
      <DealsChapter />
      <FirmChapter />
    </Tape>
  );
}
