/**
 * /rmh-fashion/lookbook — "The light table". The sixteen looks as four rolls of developed film laid on a backlit
 * table, one roll to a collection, each frame numbered 01 to 16 with its edge print and the mm of its clothes under it.
 *
 * The loupe: with a mouse, a 180px lens follows the pointer over a frame and shows the same plate at 2.2 times. The
 * garment under the lens centre is lit and read out by name and thickness ("Coat 46 mm"), because a loupe on this
 * table reads layers. Focusing a frame with the keyboard parks the lens on it. A frame is a button: Space or Enter
 * marks it with a grease-pencil ring and the word "Marked" (never the ring alone); the look's name is the link into
 * its collection, and "Try it on" opens the studio. Arrow keys move between frames.
 *
 * Still path: no loupe under reduced motion or on touch; every frame prints its caption and its mm under it; the
 * frames are developed (visible) in server HTML. The page stays complete with no script.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import type { KeyboardEvent, PointerEvent as ReactPointerEvent } from 'react';
import { useTranslation } from 'react-i18next';
import { outfitForLook, type Look } from '@/lib/fashion/collections';
import { getGarment } from '@/lib/fashion/garments';
import { layered } from '@/lib/fashion/wardrobe';
import { useFashionLabels } from '../labels';
import { useCollections, type CollectionWithCopy } from './copy';
import { FLink } from './shared';
import { FashionPlate } from './FashionPlate';
import { SILKS } from './plates';
import { motionStill } from '@/lib/appearance/prefs';

const mmOf = (id: string) => Math.round((getGarment(id)?.offset ?? 0) * 1000);

/** The hand-drawn ring a frame is marked with: one loop that does not quite close. */
function Ring() {
  return (
    <svg className="lb-ring" viewBox="0 0 100 130" aria-hidden="true" focusable="false" preserveAspectRatio="none">
      <path
        d="M52 5C24 3 6 30 6 66c0 40 20 60 46 59 30-1 44-26 43-62C94 30 78 8 46 6c-8-1-14 1-19 3"
        fill="none"
        stroke="currentColor"
        strokeWidth="2.6"
        strokeLinecap="round"
      />
    </svg>
  );
}

function Frame({
  look,
  name,
  n,
  index,
  collection,
  marked,
  onMark,
  onArrow,
}: {
  look: Look;
  name: string;
  n: number;
  index: number;
  collection: CollectionWithCopy;
  marked: boolean;
  onMark: (id: string) => void;
  onArrow: (e: KeyboardEvent<HTMLButtonElement>) => void;
}) {
  const { t } = useTranslation('c-rmhfashion');
  const { garments } = useFashionLabels();
  const root = useRef<HTMLLIElement>(null);
  const hit = useRef<HTMLButtonElement>(null);
  const read = useRef<HTMLSpanElement>(null);
  const raf = useRef(0);
  const [lens, setLens] = useState(false);
  const outfit = outfitForLook(look.id);
  const worn = layered(outfit).map(({ item }) => ({ id: item.garment, mm: mmOf(item.garment) }));

  // Light the garment under the lens centre and say what it is. Plain DOM writes: nothing re-renders per move.
  const readLens = useCallback(
    (cx: number, cy: number) => {
      const el = root.current;
      if (!el) return;
      const hits = document.elementsFromPoint(cx, cy);
      const g = hits.find((h) => h.closest('.lb-lens') && h.closest('[data-garment]'))?.closest('[data-garment]');
      const id = g?.getAttribute('data-garment') ?? '';
      el.querySelectorAll('.lb-lens [data-garment]').forEach((x) => x.removeAttribute('data-lit'));
      if (g) g.setAttribute('data-lit', 'true');
      if (read.current) read.current.textContent = id ? `${garments[id] ?? id} ${mmOf(id)} mm` : '';
    },
    [garments],
  );

  const place = useCallback(
    (px: number, py: number, cx: number, cy: number) => {
      const el = root.current;
      const box = hit.current?.getBoundingClientRect();
      if (!el || !box) return;
      el.style.setProperty('--fw', `${box.width}px`);
      el.style.setProperty('--fh', `${box.height}px`);
      el.style.setProperty('--lx', `${px}px`);
      el.style.setProperty('--ly', `${py}px`);
      cancelAnimationFrame(raf.current);
      raf.current = requestAnimationFrame(() => readLens(cx, cy));
    },
    [readLens],
  );

  useEffect(() => () => cancelAnimationFrame(raf.current), []);

  const canLens = () => typeof window !== 'undefined' && !motionStill();
  const onMove = (e: ReactPointerEvent<HTMLButtonElement>) => {
    if (e.pointerType === 'touch' || !canLens()) return;
    const box = e.currentTarget.getBoundingClientRect();
    if (!lens) setLens(true);
    place(e.clientX - box.left, e.clientY - box.top, e.clientX, e.clientY);
  };
  const park = (el: HTMLButtonElement) => {
    if (!canLens() || !el.matches(':focus-visible')) return;
    const box = el.getBoundingClientRect();
    setLens(true);
    // The lens is mounted after this render; let it exist before it is read.
    requestAnimationFrame(() =>
      place(box.width / 2, box.height * 0.36, box.left + box.width / 2, box.top + box.height * 0.36),
    );
  };

  const no = String(n).padStart(2, '0');
  return (
    <li ref={root} className="lb-frame" data-marked={marked ? 'true' : undefined} style={{ ['--i' as string]: index }}>
      <p className="lb-no" aria-hidden="true">
        {no}
      </p>
      <button
        ref={hit}
        type="button"
        className="lb-plate"
        aria-pressed={marked}
        aria-label={t('lookbook.mark', { defaultValue: 'Mark frame {{n}}, {{name}}', n: no, name })}
        onClick={() => onMark(look.id)}
        onKeyDown={onArrow}
        onPointerMove={onMove}
        onPointerLeave={() => setLens(false)}
        onFocus={(e) => park(e.currentTarget)}
        onBlur={() => setLens(false)}
      >
        <span className="lb-paper">
          <FashionPlate outfit={outfit} />
        </span>
        {marked ? <Ring /> : null}
        {lens ? (
          <span className="lb-lens" aria-hidden="true">
            <span className="lb-paper lb-paper-zoom">
              <FashionPlate outfit={outfit} />
            </span>
            <span ref={read} className="lb-read fx-caps" />
          </span>
        ) : null}
      </button>
      <div className="lb-cap">
        <h3 className="lb-look">
          <FLink to={`/rmh-fashion/collections/${collection.id}`} hash={look.id} className="lb-link">
            {name}
          </FLink>
        </h3>
        <p className="lb-mm">
          {worn
            .filter((w) => w.mm >= 10)
            .map((w) =>
              t('lookbook.layer', { defaultValue: '{{garment}} {{mm}}', garment: garments[w.id] ?? w.id, mm: w.mm }),
            )
            .join(' · ')}
        </p>
        <div className="lb-acts">
          {marked ? <span className="lb-flag fx-caps">{t('lookbook.marked', { defaultValue: 'Marked' })}</span> : null}
          <FLink to="/rmh-fashion/studio" look={look.id} className="lb-link lb-try">
            {t('lookbook.try', { defaultValue: 'Try it on' })}
          </FLink>
        </div>
      </div>
    </li>
  );
}

export default function LookbookPage() {
  const { t } = useTranslation('c-rmhfashion');
  const collections = useCollections();
  const [marked, setMarked] = useState<ReadonlySet<string>>(new Set());
  const sheet = useRef<HTMLDivElement>(null);
  const total = collections.reduce((a, c) => a + c.looks.length, 0);

  const toggle = useCallback((id: string) => {
    setMarked((m) => {
      const next = new Set(m);
      if (!next.delete(id)) next.add(id);
      return next;
    });
  }, []);

  // Arrow keys walk the frames in reading order, row by row (four across on a wide sheet).
  const arrow = (e: KeyboardEvent<HTMLButtonElement>) => {
    const keys = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End'];
    if (!keys.includes(e.key) || !sheet.current) return;
    const all = Array.from(sheet.current.querySelectorAll<HTMLButtonElement>('.lb-plate'));
    const at = all.indexOf(e.currentTarget);
    const rtl = getComputedStyle(e.currentTarget).direction === 'rtl';
    const cols = getComputedStyle(e.currentTarget.closest('.lb-strip')!).gridTemplateColumns.split(' ').length;
    const step = {
      ArrowLeft: rtl ? 1 : -1,
      ArrowRight: rtl ? -1 : 1,
      ArrowUp: -cols,
      ArrowDown: cols,
      Home: -at,
      End: all.length,
    }[e.key]!;
    const to = all[Math.max(0, Math.min(all.length - 1, e.key === 'End' ? all.length - 1 : at + step))];
    if (to && to !== e.currentTarget) {
      e.preventDefault();
      to.focus();
    }
  };

  let n = 0;
  return (
    <div className="lb">
      <header className="lb-head fx-wrap">
        <p className="fx-caps lb-kicker">{t('nav.lookbook', { defaultValue: 'Lookbook' })}</p>
        <h1 className="lb-title">
          <span>{t('lookbook.cs.title-1', { defaultValue: 'Contact' })}</span>{' '}
          <span>{t('lookbook.cs.title-2', { defaultValue: 'sheet' })}</span>
        </h1>
        <div className="lb-legend-wrap">
          <div className="lb-legend">
            <p className="fx-caps">{t('lookbook.cs.legend-title', { defaultValue: 'How to read the sheet' })}</p>
            <ul>
              <li>
                {t('lookbook.cs.legend-1', { defaultValue: 'Hover a frame: the loupe reads the garment under it.' })}
              </li>
              <li>{t('lookbook.cs.legend-2', { defaultValue: 'Press a frame to mark it with a grease pencil.' })}</li>
              <li>{t('lookbook.cs.legend-3', { defaultValue: 'Arrow keys move between frames.' })}</li>
            </ul>
            <p className="lb-count fx-caps" role="status">
              {t('lookbook.cs.count', { defaultValue: 'Marked: {{n}} of {{total}}', n: marked.size, total })}
            </p>
          </div>
        </div>
        <p className="lb-lede">
          {t('lookbook.cs.lede', {
            defaultValue:
              'Sixteen looks, developed on four rolls, one roll to a collection. Number under each frame is the thickness of every garment in it, in millimetres. Put a loupe on a frame to read the layers, or open a look in its collection and dress it in the studio.',
          })}
        </p>
      </header>

      <section className="lb-silks fx-wrap" aria-labelledby="rmhf-silks">
        <h2 id="rmhf-silks" className="fx-caps lb-silks-h">
          {t('lookbook.cs.silks', { defaultValue: 'Four silks, mounted' })}
        </h2>
        <ul className="lb-silk-row">
          {collections.map((c) => (
            <li key={c.id}>
              <FLink to={`/rmh-fashion/collections/${c.id}`} className="lb-silk">
                <span className="lb-silk-mount">
                  <img
                    suppressHydrationWarning
                    src={SILKS[c.id]}
                    width={256}
                    height={256}
                    alt=""
                    loading="lazy"
                    decoding="async"
                  />
                </span>
                <span className="fx-caps">
                  {t('lookbook.silk-alt', { defaultValue: 'The silk of {{name}}', name: c.copy.name })}
                </span>
              </FLink>
            </li>
          ))}
        </ul>
      </section>

      <div
        ref={sheet}
        className="lb-sheet fx-wrap"
        role="group"
        aria-label={t('lookbook.wall-label', { defaultValue: 'All sixteen looks' })}
      >
        {collections.map((c, ci) => (
          <section key={c.id} className="lb-roll" aria-labelledby={`lb-roll-${c.id}`}>
            <h2 id={`lb-roll-${c.id}`} className="lb-edge fx-caps">
              <FLink to={`/rmh-fashion/collections/${c.id}`} className="lb-edge-link">
                {t('lookbook.cs.roll', {
                  defaultValue: 'Roll {{n}} · {{name}}',
                  n: String(ci + 1).padStart(2, '0'),
                  name: c.copy.name,
                })}
              </FLink>
              <span aria-hidden="true">{t('lookbook.cs.stock', { defaultValue: 'RMH 400TX 12A' })}</span>
            </h2>
            <ol className="lb-strip">
              {c.looks.map(({ look, copy }) => {
                n += 1;
                return (
                  <Frame
                    key={look.id}
                    look={look}
                    name={copy.name}
                    n={n}
                    index={n - 1}
                    collection={c}
                    marked={marked.has(look.id)}
                    onMark={toggle}
                    onArrow={arrow}
                  />
                );
              })}
            </ol>
          </section>
        ))}
      </div>

      <section className="lb-close fx-wrap" aria-labelledby="rmhf-lb-close">
        <h2 id="rmhf-lb-close" className="lb-close-h">
          {t('lookbook.cs.close', { defaultValue: 'Marked one?' })}
        </h2>
        <div className="lb-close-acts">
          <FLink to="/rmh-fashion/appointments" className="fx-btn fx-btn-solid">
            {t('book-fitting', { defaultValue: 'Book a fitting' })}
          </FLink>
          <FLink to="/rmh-fashion/studio" className="fx-btn">
            {t('home.cta-studio', { defaultValue: 'Enter the studio' })}
          </FLink>
        </div>
      </section>
    </div>
  );
}
