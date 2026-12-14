/**
 * What a paper page reads besides the record: the first page of its references and of its citing works (the glosses,
 * and witness B), and its time (citing works and references per year). Each costs OpenAlex credit in the page lane,
 * so each loads when the part of the page that shows it is reached, and while the day's allowance is low (reserve or
 * resting) only when the reader asks. Shared by `WorkPage`, `Folio`, `WorkedOut` and `ItsTime`, so one question is one
 * cached call.
 */
import { useEffect, useRef, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { citationsQueryOptions, sourcesQueryOptions, workTimeQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Work } from '@/lib/rmh-research/scholar/types';

/** True once the element has come within 200px of the viewport (at once where IntersectionObserver is missing). */
export function useNearView<T extends Element>() {
  const ref = useRef<T>(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (near || !el) return;
    if (typeof IntersectionObserver === 'undefined') {
      setNear(true);
      return;
    }
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          setNear(true);
          io.disconnect();
        }
      },
      { rootMargin: '200px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [near]);
  return { ref, near };
}

/** Whether the record is an OpenAlex work: only those have citation lists and a time. */
export function hasOpenAlexLists(work: Pick<Work, 'id' | 'source'>): boolean {
  return work.source === 'openalex' && /^W\d+$/i.test(work.id);
}

/** True while the day's OpenAlex allowance is low: lists load only when asked. Undefined while it is not yet known. */
export function useAllowanceHeld(): { held: boolean; known: boolean } {
  const sources = useQuery(sourcesQueryOptions());
  const level = sources.data?.level;
  return { held: level === 'reserve' || level === 'resting', known: !sources.isPending };
}

/**
 * The paper's first page of references and of citing works. `ref` goes on the element whose arrival starts the load;
 * `ask` loads them at once (the reader pressed a button, or chose the commentary).
 */
export function useCitationLists(work: Work) {
  const { ref, near } = useNearView<HTMLDivElement>();
  const { held, known } = useAllowanceHeld();
  const [asked, setAsked] = useState(false);
  const open = hasOpenAlexLists(work);
  const enabled = open && (asked || (near && known && !held));
  const refs = useQuery({ ...citationsQueryOptions(work.id, 'references', 1), enabled });
  const citing = useQuery({ ...citationsQueryOptions(work.id, 'cited-by', 1), enabled });
  return { ref, refs, citing, open, held: held && !asked, ask: () => setAsked(true), loading: enabled && (refs.isPending || citing.isPending) };
}

export type CitationLists = ReturnType<typeof useCitationLists>;

/** The paper's time. `ref` goes on the element that starts it when reached; the answer is shared by every caller. */
export function useWorkTime(work: Work) {
  const { ref, near } = useNearView<HTMLDivElement>();
  const { held, known } = useAllowanceHeld();
  const [asked, setAsked] = useState(false);
  const open = hasOpenAlexLists(work);
  const q = useQuery(workTimeQueryOptions(work.id, open && (asked || (near && known && !held))));
  return { ref, q, open, held: held && !asked && !q.data, ask: () => setAsked(true) };
}
