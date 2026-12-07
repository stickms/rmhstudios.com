/**
 * The glossary: a thumb-tabbed codex for neural-interface engineering. A vellum leaf of two columns of entries, a rail
 * of lapis tabs on the inline end with one tab per letter that has entries (a scrolling strip on a phone), and a running head that names the first and last headword on the
 * page, as in the corner of a dictionary leaf. "See also" is found by scanning each definition for the other headwords.
 */
import { useEffect, useMemo, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { letterGroups, seeAlso, useTerms } from '../data/glossary';
import { TitleBand } from '../pieces';

/** Which headwords are on screen, and which letter group holds the top of the page. Updates once per frame at most. */
function useRunningHead(ids: readonly string[], letters: readonly string[]) {
  const [head, setHead] = useState<{ first: string; last: string; letter: string }>({
    first: ids[0] ?? '',
    last: ids[Math.min(5, ids.length - 1)] ?? '',
    letter: letters[0] ?? '',
  });
  useEffect(() => {
    const entries = ids.map((id) => document.getElementById(id)).filter((el): el is HTMLElement => el !== null);
    const sections = letters
      .map((l) => document.getElementById(`letter-${l}`))
      .filter((el): el is HTMLElement => el !== null);
    const visible = new Set<string>();
    let frame = 0;
    const flush = () => {
      frame = 0;
      const on = ids.filter((id) => visible.has(id));
      if (on.length === 0) return;
      const top = sections.filter((s) => s.getBoundingClientRect().top <= 170).at(-1) ?? sections[0];
      const letter = top?.id.replace('letter-', '') ?? '';
      setHead((h) => {
        const next = { first: on[0]!, last: on.at(-1)!, letter };
        return h.first === next.first && h.last === next.last && h.letter === next.letter ? h : next;
      });
    };
    const schedule = () => {
      if (!frame) frame = requestAnimationFrame(flush);
    };
    // The sticky bar, the running head and the thumb strip cover the top of the viewport: shrink the root to what shows.
    const io = new IntersectionObserver(
      (list) => {
        for (const e of list) {
          if (e.isIntersecting) visible.add(e.target.id);
          else visible.delete(e.target.id);
        }
        schedule();
      },
      { rootMargin: '-120px 0px -8% 0px' },
    );
    entries.forEach((el) => io.observe(el));
    window.addEventListener('scroll', schedule, { passive: true });
    return () => {
      io.disconnect();
      window.removeEventListener('scroll', schedule);
      if (frame) cancelAnimationFrame(frame);
    };
  }, [ids, letters]);
  return head;
}

const plain = (term: string) => term.replace(/\s*\([^)]*\)\s*$/, '');

export function GlossaryPage() {
  const { t } = useTranslation('c-deeplink');
  const terms = useTerms();
  const groups = useMemo(() => letterGroups(terms), [terms]);
  const also = useMemo(() => seeAlso(terms), [terms]);
  const ids = useMemo(() => terms.map((x) => x.id), [terms]);
  const letters = useMemo(() => groups.map((g) => g.letter), [groups]);
  const byId = useMemo(() => new Map(terms.map((x) => [x.id, x])), [terms]);
  const head = useRunningHead(ids, letters);
  const strip = useRef<HTMLOListElement>(null);
  // On a phone the current letter's tab stays in view as the reader scrolls.
  useEffect(() => {
    const el = strip.current?.querySelector<HTMLElement>('[aria-current="true"]');
    if (el && strip.current && strip.current.scrollWidth > strip.current.clientWidth)
      strip.current.scrollTo({ left: el.offsetLeft - 60, behavior: 'smooth' });
  }, [head.letter]);

  return (
    <div className="gl">
      <TitleBand
        size="xl"
        align="end"
        className="gl-title"
        title={<span className="gl-h1">{t('gl.title', { defaultValue: 'Glossary' })}</span>}
        eyebrow={t('gl.eyebrow', { defaultValue: 'A dictionary of neural-interface engineering' })}
        lede={t('gl.lede', { defaultValue: 'The words this site uses, defined as narrowly as the methods need them.' })}
      >
        <p className="gl-count dl-fig" dir="auto">
          {t('gl.count', { defaultValue: '{{n}} entries, {{l}} letters', n: terms.length, l: groups.length })}
        </p>
      </TitleBand>

      <div className="gl-runhead" aria-hidden="true">
        <span className="gl-runhead-word">{plain(byId.get(head.first)?.term ?? '')}</span>
        <span className="gl-runhead-letter">{head.letter}</span>
        <span className="gl-runhead-word gl-runhead-last">{plain(byId.get(head.last)?.term ?? '')}</span>
      </div>

      <div className="gl-body">
        <div className="gl-entries" data-dl-leaf="vellum">
          {groups.map((g) => (
            <section
              key={g.letter}
              id={`letter-${g.letter}`}
              className="gl-group"
              aria-labelledby={`letter-h-${g.letter}`}
            >
              <h2 id={`letter-h-${g.letter}`} className="gl-letter" tabIndex={-1}>
                {g.letter}
              </h2>
              <dl className="gl-list">
                {g.terms.map((term) => {
                  const refs = also[term.id] ?? [];
                  return (
                    <div key={term.id} id={term.id} className="gl-entry">
                      <dt className="gl-head">{term.term}</dt>
                      <dd className="gl-def">
                        {term.def}
                        {refs.length ? (
                          <span className="gl-also">
                            <span className="gl-also-label dl-sc">
                              {t('gl.see-also', { defaultValue: 'See also' })}
                            </span>{' '}
                            {refs.map((r, i) => (
                              <span key={r.id}>
                                <a href={`#${r.id}`}>{plain(r.term)}</a>
                                {i < refs.length - 1 ? ',' : ''}
                              </span>
                            ))}
                          </span>
                        ) : null}
                      </dd>
                    </div>
                  );
                })}
              </dl>
            </section>
          ))}
        </div>

        <nav className="gl-thumbs" aria-label={t('gl.thumbs', { defaultValue: 'Letters with entries' })}>
          <button
            type="button"
            className="gl-arrow"
            onClick={() => strip.current?.scrollBy({ left: -240, behavior: 'smooth' })}
            aria-label={t('gl.prev-letters', { defaultValue: 'Earlier letters' })}
          >
            <span aria-hidden="true">‹</span>
          </button>
          <ol ref={strip} className="dl-scroller">
            {groups.map((g) => (
              <li key={g.letter}>
                <a
                  href={`#letter-${g.letter}`}
                  className="gl-tab"
                  aria-current={head.letter === g.letter ? 'true' : undefined}
                  onClick={() =>
                    requestAnimationFrame(() =>
                      document.getElementById(`letter-h-${g.letter}`)?.focus({ preventScroll: true }),
                    )
                  }
                  aria-label={t('gl.tab-label', {
                    defaultValue: 'Letter {{l}}, {{n}} entries',
                    l: g.letter,
                    n: g.terms.length,
                  })}
                >
                  <span className="gl-tab-letter">{g.letter}</span>
                  <span className="gl-tab-n">{g.terms.length}</span>
                </a>
              </li>
            ))}
          </ol>
          <button
            type="button"
            className="gl-arrow"
            onClick={() => strip.current?.scrollBy({ left: 240, behavior: 'smooth' })}
            aria-label={t('gl.next-letters', { defaultValue: 'Later letters' })}
          >
            <span aria-hidden="true">›</span>
          </button>
        </nav>
      </div>
    </div>
  );
}
