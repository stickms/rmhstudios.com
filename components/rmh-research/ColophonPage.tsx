/**
 * /rmh-research/colophon — how the academy's pages are made.
 *
 * A Swiss specimen sheet: a twelve-column grid with its columns drawn, registration marks in the margins, one giant word
 * whose width follows the pointer (and a slider, for everyone else), the two original faces, the palette with its names,
 * a room key (one row per page: its ground, its face, set live), the ornament vocabulary drawn as specimens, what moves and
 * why, and the credits. Each page's face is fetched only when its row scrolls into view; nothing is requested before.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import psychologyFace from '@/app/fonts/rmh-research-psychology.css?url';
import rindexFace from '@/app/fonts/rmh-research-rindex.css?url';
import academyFace from '@/app/fonts/rmh-research-academy.css?url';
import methodsFace from '@/app/fonts/rmh-research-methods.css?url';
import { Armillary, Corner, Crest, Endpaper, Rosette, Seal } from './ornament';
import { FIELD_DEEP } from '@/lib/rmh-research/palette';
import { PAGE_SWATCH } from './page-keys';
import { Crumbs, useNumber } from './shared';
import { orFallback } from '@/lib/errors/settle';

/** The face sheets of every other page: linked here (not by the route, which would put thirteen URLs in the entry) so a sample can ask for a face; no font file is fetched until its row scrolls into view. */
const FACE_SHEETS = [psychologyFace, rindexFace, academyFace, methodsFace];

const MIN_W = 25;
const MAX_W = 151;

/** A line set in one face, which is requested only once the sample has scrolled into view. */
function Sample({ family, text, className }: { family: string; text: string; className?: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [ready, setReady] = useState(false);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof IntersectionObserver === 'undefined' || !('fonts' in document)) return;
    const io = new IntersectionObserver(
      (entries) => {
        if (!entries.some((e) => e.isIntersecting)) return;
        io.disconnect();
        void orFallback(() => document.fonts.load(`64px "${family}"`, text), null, {
          source: 'rmh-research:colophon-font',
        }).then((faces) => {
          if (faces) setReady(true);
        });
      },
      { rootMargin: '200px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, [family, text]);
  return (
    <span ref={ref} className={`cl-sample ${ready ? 'is-set' : ''} ${className ?? ''}`.trim()} style={ready ? { fontFamily: `'${family}', serif` } : undefined} aria-hidden="true">
      {text}
    </span>
  );
}

function Reg({ className }: { className?: string }) {
  return (
    <svg className={`cl-reg ${className ?? ''}`.trim()} viewBox="0 0 40 40" aria-hidden="true" focusable="false">
      <circle cx="20" cy="20" r="9" />
      <path d="M20 0V40M0 20H40" />
    </svg>
  );
}

export default function ColophonPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const title = useRef<HTMLSpanElement>(null);
  const raf = useRef(0);
  const [width, setWidth] = useState(100);

  const setAxis = (w: number) => {
    if (title.current) title.current.style.fontVariationSettings = `'wdth' ${w}`;
    if (title.current) title.current.style.fontStretch = `${w}%`;
    // keep the widest setting inside the column: the word shrinks as it widens past 105
    if (title.current) title.current.style.fontSize = w > 105 ? `calc(var(--cl-size) * ${(105 / w).toFixed(3)})` : '';
  };
  useEffect(() => setAxis(width), [width]);

  // The pointer moves the axis on devices that have one; nothing runs at rest.
  useEffect(() => {
    if (!window.matchMedia('(hover: hover) and (pointer: fine)').matches || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const move = (e: PointerEvent) => {
      cancelAnimationFrame(raf.current);
      raf.current = requestAnimationFrame(() => {
        const w = Math.round(MIN_W + (e.clientX / window.innerWidth) * (MAX_W - MIN_W));
        setAxis(w);
        setWidth(w);
      });
    };
    window.addEventListener('pointermove', move, { passive: true });
    return () => {
      window.removeEventListener('pointermove', move);
      cancelAnimationFrame(raf.current);
    };
  }, []);

  const swatches = [
    { hex: '#f3ebdb', name: t('col-sw-vellum', { defaultValue: 'Vellum' }), use: t('col-sw-vellum-use', { defaultValue: 'The page' }) },
    { hex: '#1d1712', name: t('col-sw-ink', { defaultValue: 'Iron-gall ink' }), use: t('col-sw-ink-use', { defaultValue: 'Text' }) },
    { hex: '#6a543e', name: t('col-sw-sepia', { defaultValue: 'Sepia' }), use: t('col-sw-sepia-use', { defaultValue: 'Labels and notes' }) },
    { hex: '#a07a2c', name: t('col-sw-gilt', { defaultValue: 'Gilt' }), use: t('col-sw-gilt-use', { defaultValue: 'Ornament and frames' }) },
    { hex: '#8a1c1c', name: t('col-sw-wax', { defaultValue: 'Sealing wax' }), use: t('col-sw-wax-use', { defaultValue: 'The one action per view' }) },
    { hex: '#20140d', name: t('col-sw-walnut', { defaultValue: 'Walnut' }), use: t('col-sw-walnut-use', { defaultValue: 'The cabinet and its scenes' }) },
    { hex: '#1d3557', name: t('col-sw-prussian', { defaultValue: 'Prussian blue' }), use: t('col-sw-prussian-use', { defaultValue: 'Endpapers' }) },
    { hex: '#2f6b5e', name: t('col-sw-verdigris', { defaultValue: 'Verdigris' }), use: t('col-sw-verdigris-use', { defaultValue: 'Endpapers' }) },
  ];

  const sw = PAGE_SWATCH;
  const fieldPigments = [FIELD_DEEP.mathematics, FIELD_DEEP.medicine, FIELD_DEEP.biology];
  /** The leaves that share the folio: one ground (vellum), one tint, one figure of their own. */
  const leaves: { k: string; name: string; tints: string[]; own: boolean; figure: string }[] = [
    { k: 'index', name: t('col-room-index', { defaultValue: 'The index' }), tints: [sw.index.tint], own: false, figure: t('cl-leaf-index', { defaultValue: 'A star chart of who relied on whom' }) },
    { k: 'archive', name: t('col-room-archive', { defaultValue: 'The archive' }), tints: [sw.archive.tint], own: false, figure: t('cl-leaf-archive', { defaultValue: 'A card drawer of papers' }) },
    { k: 'paper', name: t('col-room-paper', { defaultValue: 'A paper' }), tints: fieldPigments, own: true, figure: t('cl-leaf-paper', { defaultValue: 'A river of citations' }) },
    { k: 'authors', name: t('col-room-authors', { defaultValue: 'The authors' }), tints: [sw.authors.tint], own: false, figure: t('cl-leaf-authors', { defaultValue: 'A poster and a slopegraph' }) },
    { k: 'author', name: t('col-room-author', { defaultValue: 'An author' }), tints: fieldPigments, own: true, figure: t('cl-leaf-author', { defaultValue: 'A nameplate and the r-core waffle' }) },
    { k: 'fields', name: t('col-room-fields', { defaultValue: 'The fields' }), tints: [sw.fields.tint], own: false, figure: t('cl-leaf-fields', { defaultValue: 'A treemap of the twelve fields' }) },
    { k: 'field', name: t('col-room-field', { defaultValue: 'A field' }), tints: fieldPigments, own: true, figure: t('cl-leaf-field', { defaultValue: 'Strata of a field’s years' }) },
    { k: 'cabinet', name: t('col-room-cabinet', { defaultValue: 'The cabinet' }), tints: [sw.cabinet.tint], own: false, figure: t('cl-leaf-cabinet', { defaultValue: 'A walnut case of drawers' }) },
    { k: 'plate', name: t('col-room-plate', { defaultValue: 'A plate' }), tints: fieldPigments, own: true, figure: t('cl-leaf-plate', { defaultValue: 'An engraving of one field' }) },
  ];
  const rooms = [
    { k: 'rindex', name: t('col-room-rindex', { defaultValue: 'The r-index' }), ground: sw.rindex.ground, face: 'Sono' },
    { k: 'academy', name: t('col-room-academy', { defaultValue: 'The academy' }), ground: sw.academy.ground, face: 'Charis SIL' },
    { k: 'methods', name: t('col-room-methods', { defaultValue: 'Methods' }), ground: sw.methods.ground, face: 'Saira Stencil One' },
    { k: 'colophon', name: t('col-room-colophon', { defaultValue: 'This page' }), ground: sw.colophon.ground, face: 'Roboto Flex' },
    { k: 'psychology', name: t('col-room-psychology', { defaultValue: 'Psychology' }), ground: sw.psychology.ground, face: 'Gloock' },
  ];

  return (
    <div className="cl">
      {FACE_SHEETS.map((href) => (
        <link key={href} rel="stylesheet" href={href} precedence="rmh-research-faces" />
      ))}
      <div className="cl-grid" aria-hidden="true">
        {Array.from({ length: 12 }, (_, i) => (
          <span key={i} />
        ))}
      </div>
      <Reg className="cl-reg--tl" />
      <Reg className="cl-reg--tr" />

      <header className="cl-head">
        <Crumbs items={[{ label: t('nav-colophon', { defaultValue: 'Colophon' }) }]} />
        <p className="cl-kicker">{t('col-kicker', { defaultValue: 'Printed and engraved' })}</p>
        <h1 className="cl-h1">
          <span ref={title} className="cl-h1-word">
            {t('col-title', { defaultValue: 'Colophon' })}
          </span>
        </h1>
        <div className="cl-head-row">
          <p className="cl-lede">{t('col-lede', { defaultValue: 'How these pages are set, coloured, ornamented and moved.' })}</p>
          <label className="cl-axis">
            <span className="cl-axis-k">
              {t('cl-axis', { defaultValue: 'Width axis' })} <span className="cl-axis-v">{n(width)}</span>
            </span>
            <input type="range" min={MIN_W} max={MAX_W} step={1} value={width} onChange={(e) => setWidth(Number(e.target.value))} />
          </label>
        </div>
      </header>

      <section className="cl-sec" aria-labelledby="col-type">
        <p className="cl-label">{t('col-type-label', { defaultValue: 'The faces' })}</p>
        <h2 id="col-type" className="cl-h2">
          {t('col-type-title', { defaultValue: 'Two faces, both free' })}
        </h2>
        <div className="cl-faces">
          <div className="cl-face">
            <p className="cl-specimen cl-specimen--display">Aa Qq &amp; 1726</p>
            <h3 className="cl-h3">Playfair Display</h3>
            <p className="cl-p">
              {t('col-playfair', {
                defaultValue:
                  'Claus Eggers Sørensen’s display face, drawn from the high-contrast transitional types of the late eighteenth century, when the pointed pen and copperplate engraving shaped letters. It sets every heading, figure and medallion here.',
              })}
            </p>
          </div>
          <div className="cl-face">
            <p className="cl-specimen cl-specimen--text">Aa Qq &amp; 1726</p>
            <h3 className="cl-h3">Spectral</h3>
            <p className="cl-p">
              {t('col-spectral', {
                defaultValue:
                  'Production Type’s text face, made for reading on screens. It sets the abstracts, the tables and everything long. Data use its lining, tabular figures; prose uses its old-style ones.',
              })}
            </p>
          </div>
        </div>
        <p className="cl-note">{t('col-licence', { defaultValue: 'Both are published under the SIL Open Font License and served from this site; nothing is fetched from a font service.' })}</p>
      </section>

      <section className="cl-sec" aria-labelledby="col-leaves">
        <p className="cl-label">{t('cl-leaves-label', { defaultValue: 'The leaves' })}</p>
        <h2 id="col-leaves" className="cl-h2">
          {t('cl-leaves-title', { defaultValue: 'Every leaf, its tint and its figure' })}
        </h2>
        <p className="cl-p cl-p--lead">
          {t('cl-leaves-lede', {
            defaultValue: 'The nine leaves of the archive share one ground, laid vellum, and one pair of faces. Each keeps a single tint, which colours its kicker rule and its chips, and one figure of its own. A leaf about one field takes that field’s pigment.',
          })}
        </p>
        <table className="cl-rooms">
          <caption className="cl-sr">{t('cl-leaves-caption', { defaultValue: 'Leaves of RMH Research with their tint and figure' })}</caption>
          <thead>
            <tr>
              <th scope="col">{t('cl-rooms-page', { defaultValue: 'Page' })}</th>
              <th scope="col">{t('cl-leaves-tint', { defaultValue: 'Tint' })}</th>
              <th scope="col">{t('cl-leaves-figure', { defaultValue: 'Figure' })}</th>
            </tr>
          </thead>
          <tbody>
            {leaves.map((r) => (
              <tr key={r.k}>
                <th scope="row">{r.name}</th>
                <td>
                  {r.tints.map((c) => (
                    <span key={c} className="cl-ground" style={{ background: c }} aria-hidden="true" />
                  ))}
                  <code>{r.own ? t('cl-leaves-pigment', { defaultValue: 'the field’s pigment' }) : r.tints[0]}</code>
                </td>
                <td>{r.figure}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className="cl-sec" aria-labelledby="col-rooms">
        <p className="cl-label">{t('cl-rooms-label', { defaultValue: 'The room key' })}</p>
        <h2 id="col-rooms" className="cl-h2">
          {t('cl-rooms-title-v2', { defaultValue: 'The rooms still to join, their ground and their face' })}
        </h2>
        <p className="cl-p cl-p--lead">
          {t('cl-rooms-lede-v2', {
            defaultValue: 'These pages keep their own ground and display face for now, loaded by that page alone. The samples below are set live, each fetched only when it scrolls into view. All are free under the SIL Open Font License.',
          })}
        </p>
        <table className="cl-rooms">
          <caption className="cl-sr">{t('cl-rooms-caption', { defaultValue: 'Pages of RMH Research with their ground colour and display face' })}</caption>
          <thead>
            <tr>
              <th scope="col">{t('cl-rooms-page', { defaultValue: 'Page' })}</th>
              <th scope="col">{t('cl-rooms-ground', { defaultValue: 'Ground' })}</th>
              <th scope="col">{t('cl-rooms-face', { defaultValue: 'Face' })}</th>
            </tr>
          </thead>
          <tbody>
            {rooms.map((r) => (
              <tr key={r.k}>
                <th scope="row">{r.name}</th>
                <td>
                  <span className="cl-ground" style={{ background: r.ground }} aria-hidden="true" />
                  <code>{r.ground}</code>
                </td>
                <td>
                  <span className="cl-face-name">{r.face}</span>
                  <Sample family={r.face} text={r.face} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className="cl-sec" aria-labelledby="col-palette">
        <p className="cl-label">{t('col-palette-label', { defaultValue: 'The palette' })}</p>
        <h2 id="col-palette" className="cl-h2">
          {t('col-palette-title', { defaultValue: 'Paper, ink, metal and wax' })}
        </h2>
        <p className="cl-p cl-p--lead">
          {t('col-palette-lede', { defaultValue: 'Body text is iron-gall ink on vellum, or vellum on walnut: both well past the contrast reading needs. Gilt is for ornament and large type only.' })}
        </p>
        <ul className="cl-swatches">
          {swatches.map((s) => (
            <li key={s.hex} className="cl-swatch">
              <span className="cl-chip" style={{ background: s.hex }} aria-hidden="true" />
              <span className="cl-swatch-name">{s.name}</span>
              <span className="cl-swatch-use">{s.use}</span>
              <code>{s.hex}</code>
            </li>
          ))}
        </ul>
      </section>

      <section className="cl-sec" aria-labelledby="col-orn">
        <p className="cl-label">{t('col-orn-label', { defaultValue: 'The ornament' })}</p>
        <h2 id="col-orn" className="cl-h2">
          {t('col-orn-title', { defaultValue: 'Engraved in code, not pasted in' })}
        </h2>
        <p className="cl-p cl-p--lead">
          {t('col-orn-lede', {
            defaultValue: 'Every frame, rosette and seal is drawn as lines in the page itself, so it is sharp at any size, takes its colour from the page around it, and can be engraved in stroke by stroke as you arrive. Ornament frames the text; it is never printed under it.',
          })}
        </p>
        <ul className="cl-orns">
          <li>
            <span className="cl-orn-art"><Corner /></span>
            <span className="cl-cap">{t('col-orn-corner', { defaultValue: 'Cartouche corner: stepped frame, volute and acanthus' })}</span>
          </li>
          <li>
            <span className="cl-orn-art"><Crest /></span>
            <span className="cl-cap">{t('col-orn-crest', { defaultValue: 'Crest: a scallop between C-scrolls' })}</span>
          </li>
          <li>
            <span className="cl-orn-art"><Rosette petals={16} /></span>
            <span className="cl-cap">{t('col-orn-rosette', { defaultValue: 'Rosette of sixteen petals' })}</span>
          </li>
          <li>
            <span className="cl-orn-art"><Seal rv={false} label={t('seal-ring', { defaultValue: 'RMH RESEARCH · ACADEMIA SCIENTIARUM · QUO LONGIUS EO VERIUS · ' })} /></span>
            <span className="cl-cap">{t('col-orn-seal', { defaultValue: 'The seal, pressed when a paper is admitted' })}</span>
          </li>
          <li>
            <span className="cl-orn-art"><Armillary /></span>
            <span className="cl-cap">{t('col-orn-armillary', { defaultValue: 'Armillary sphere: the frontispiece device' })}</span>
          </li>
          <li className="cl-orn-wide">
            <span className="cl-orn-art"><Endpaper seed={5} /></span>
            <span className="cl-cap">{t('col-orn-endpaper', { defaultValue: 'Marbled endpaper, combed by turbulence' })}</span>
          </li>
        </ul>
      </section>

      <section className="cl-sec" aria-labelledby="col-motion">
        <p className="cl-label">{t('col-motion-label', { defaultValue: 'The motion' })}</p>
        <h2 id="col-motion" className="cl-h2">
          {t('col-motion-title', { defaultValue: 'Scenes that hold still' })}
        </h2>
        <div className="cl-cols">
          <p className="cl-p">
            {t('col-motion-p1', {
              defaultValue:
                'The page scrolls as pages do. Where a scene has something to show, it holds still on screen while the scroll plays it: the frontispiece assembling, a paper’s citations sifted, a plate engraved line by line. Stop scrolling and everything stops.',
            })}
          </p>
          <p className="cl-p">
            {t('col-motion-p2', {
              defaultValue:
                'Every scene is written to read without motion first. With reduced motion asked for, on a small screen, or before the page’s scripts arrive, the same scene is an ordinary section with every step shown and every figure drawn.',
            })}
          </p>
        </div>
      </section>

      <section className="cl-sec" aria-labelledby="cl-credits">
        <p className="cl-label">{t('cl-credits-label', { defaultValue: 'Credits' })}</p>
        <h2 id="cl-credits" className="cl-h2">
          {t('cl-credits-title', { defaultValue: 'What was borrowed, and from whom' })}
        </h2>
        <ul className="cl-credits">
          <li>
            <span className="cl-cr-k">{t('cl-cr-fonts-k', { defaultValue: 'Faces' })}</span>
            <span>{t('cl-cr-fonts-v', { defaultValue: 'Every face above is from Fontsource, under the SIL Open Font License 1.1, with its licence beside the file.' })}</span>
          </li>
          <li>
            <span className="cl-cr-k">{t('cl-cr-colour-k', { defaultValue: 'Field colours' })}</span>
            <span>{t('cl-cr-colour-v-v2', { defaultValue: 'The twelve field pigments are named for the historical colours they follow (Prussian blue, sap green, madder, burnt sienna and the rest) and were tuned by us to hold contrast on vellum.' })}</span>
          </li>
          <li>
            <span className="cl-cr-k">{t('cl-cr-art2-k', { defaultValue: 'Engravings and rings' })}</span>
            <span>{t('cl-cr-art2-v', { defaultValue: 'The plates, ornaments and the academy’s rings are drawn in code from the catalogue, as diagrams: each line stands for a number or a construction.' })}</span>
          </li>
          <li>
            <span className="cl-cr-k">{t('cl-cr-found-k', { defaultValue: 'Found pictures' })}</span>
            <span>{t('cl-cr-found-v', { defaultValue: 'The fern on the r-index is Anna Atkins’s cyanotype (Cleveland Museum of Art, CC0). The inkblots on Psychology are Hermann Rorschach’s plates of 1921 (public domain, Wikimedia Commons). Paper and wood grain are CC0 scans. Each is cropped and toned for its page.' })}</span>
          </li>
          <li>
            <span className="cl-cr-k">{t('cl-cr-photo-k', { defaultValue: 'Portraits' })}</span>
            <span>{t('cl-cr-photo-v', { defaultValue: 'The portraits on the Psychology page are from Wikimedia Commons; each licence is listed there.' })}</span>
          </li>
        </ul>
      </section>
    </div>
  );
}
