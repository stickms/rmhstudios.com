/**
 * Whether the sheet is wide enough for the reader's two-column layout (861px and up: the same line the paper's grid
 * turns at). Read in the browser; the reader is never drawn on the server, so the first value is the narrow one.
 */
import { useEffect, useState } from 'react';

const QUERY = '(min-width: 861px)';

export function useWide(): boolean {
  const [wide, setWide] = useState(false);
  useEffect(() => {
    const m = window.matchMedia(QUERY);
    const read = () => setWide(m.matches);
    read();
    m.addEventListener('change', read);
    return () => m.removeEventListener('change', read);
  }, []);
  return wide;
}
