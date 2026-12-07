/**
 * /rmh-research/colophon — how the academy's pages are made, set as the folio's own specimen sheet.
 *
 * Laid vellum with the Swiss twelve-column grid kept as an 8% ink hairline, engraved gilt corner marks, one giant word whose
 * weight follows the pointer (and a slider, for everyone else), the three faces, every leaf with its tint and its figure,
 * the palette with its names, the folio's ornament (the double rule, the corner mark, the seal, leader dots, plate numbers),
 * what moves and why, and the credits. Every face is the site's own, already loaded; nothing else is requested.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Corner, Seal } from './ornament';
import { FIELD_DEEP } from '@/lib/rmh-research/palette';
import { PAGE_SWATCH } from './page-keys';
import { Crumbs, useNumber } from './shared';

/** Playfair Display's weight axis. */
const MIN_W = 400;
const MAX_W = 900;

export default function ColophonPage() {
  const { t } = useTranslation('c-rmh-research');
  const n = useNumber();
  const sheet = useRef<HTMLDivElement>(null);
  const raf = useRef(0);
  const [weight, setWeight] = useState(700);

  // The weight rides a custom property on the sheet, so the giant word and the specimen follow without re-laying the page.
  useEffect(() => {
    sheet.current?.style.setProperty('--cl-wght', String(weight));
  }, [weight]);

  // The pointer moves the axis on devices that have one; nothing runs at rest.
  useEffect(() => {
    if (!window.matchMedia('(hover: hover) and (pointer: fine)').matches || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const move = (e: PointerEvent) => {
      cancelAnimationFrame(raf.current);
      raf.current = requestAnimationFrame(() => setWeight(Math.round(MIN_W + (e.clientX / window.innerWidth) * (MAX_W - MIN_W))));
    };
    window.addEventListener('pointermove', move, { passive: true });
    return () => {
      window.removeEventListener('pointermove', move);
      cancelAnimationFrame(raf.current);
    };
  }, []);

  const swatches = [
    { hex: '#f3ebdb', name: t('col-sw-vellum', { defaultValue: 'Vellum' }), use: t('col-sw-vellum-use', { defaultValue: 'The page' }) },
    { hex: '#e8dcc3', name: t('col-sw-vellum2', { defaultValue: 'Second vellum' }), use: t('col-sw-vellum2-use', { defaultValue: 'Cards, slips and tables' }) },
    { hex: '#1d1712', name: t('col-sw-ink', { defaultValue: 'Iron-gall ink' }), use: t('col-sw-ink-use', { defaultValue: 'Text' }) },
    { hex: '#6a543e', name: t('col-sw-sepia', { defaultValue: 'Sepia' }), use: t('col-sw-sepia-use', { defaultValue: 'Labels and notes' }) },
    { hex: '#8a1c1c', name: t('col-sw-wax', { defaultValue: 'Sealing wax' }), use: t('col-sw-wax-use', { defaultValue: 'The one action per view' }) },
    { hex: '#a07a2c', name: t('col-sw-gilt', { defaultValue: 'Gilt' }), use: t('col-sw-gilt-use-v2', { defaultValue: 'One hairline, on vellum only' }) },
    { hex: '#20140d', name: t('col-sw-walnut', { defaultValue: 'Walnut' }), use: t('col-sw-walnut-use', { defaultValue: 'The cabinet and its scenes' }) },
    { hex: '#f1e6cf', name: t('col-sw-onwalnut', { defaultValue: 'Vellum on walnut' }), use: t('col-sw-onwalnut-use', { defaultValue: 'Text on the boards' }) },
  ];

  const sw = PAGE_SWATCH;
  const fieldPigments = [FIELD_DEEP.mathematics, FIELD_DEEP.medicine, FIELD_DEEP.biology];
  /** The leaves of the folio: one ground (vellum), one tint, one figure of their own. */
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
    { k: 'rindex', name: t('col-room-rindex', { defaultValue: 'The r-index' }), tints: [sw.rindex.tint], own: false, figure: t('cl-leaf-rindex', { defaultValue: 'A sieve that three gates empty' }) },
    { k: 'academy', name: t('col-room-academy', { defaultValue: 'The academy' }), tints: [sw.academy.tint], own: false, figure: t('cl-leaf-academy', { defaultValue: 'A felled tree, one ring a year' }) },
    { k: 'methods', name: t('col-room-methods', { defaultValue: 'Methods' }), tints: [sw.methods.tint], own: false, figure: t('cl-leaf-methods', { defaultValue: 'A routing slip with five stamps' }) },
    { k: 'colophon', name: t('col-room-colophon', { defaultValue: 'This page' }), tints: [sw.colophon.tint], own: false, figure: t('cl-leaf-colophon', { defaultValue: 'A specimen with a weight axis' }) },
    { k: 'psychology', name: t('col-room-psychology', { defaultValue: 'Psychology' }), tints: [sw.psychology.tint], own: false, figure: t('cl-leaf-psychology', { defaultValue: 'A fan of inkblot cards' }) },
    { k: 'leak', name: t('cl-leaf-leak-name', { defaultValue: 'Report: feature leak' }), tints: [sw.leak.tint], own: false, figure: t('cl-leaf-leak', { defaultValue: 'A light-box table of prints and callouts' }) },
    { k: 'optimization', name: t('cl-leaf-opt-name', { defaultValue: 'Report: optimization' }), tints: [sw.optimization.tint], own: false, figure: t('cl-leaf-opt', { defaultValue: 'A chronograph and its laps' }) },
  ];
  const faces = [
    { k: 'display', cls: 'cl-specimen--display', name: 'Playfair Display', sample: 'Aa Qq & 1726', body: t('col-playfair-v2', { defaultValue: 'Claus Eggers Sørensen’s display face, drawn from the high-contrast transitional types of the late eighteenth century, when the pointed pen and copperplate engraving shaped letters. It sets every title, wordmark and large figure here, at weights 600 to 900.' }) },
    { k: 'text', cls: 'cl-specimen--text', name: 'Spectral', sample: 'Aa Qq & 1726', body: t('col-spectral', { defaultValue: 'Production Type’s text face, made for reading on screens. It sets the abstracts, the tables and everything long. Data use its lining, tabular figures; prose uses its old-style ones.' }) },
    { k: 'mono', cls: 'cl-specimen--mono', name: 'Courier Prime', sample: 'Aa Qq & 1726', body: t('col-courier', { defaultValue: 'Alan Dague-Greene’s typewriter face, the one the catalogue card is typed in. It sets call numbers, axis ticks, formulas, stamps and source lines, and never a heading.' }) },
  ];

  return (
    <div className="cl" ref={sheet} style={{ ['--cl-wght' as string]: 700 }}>
      <div className="cl-grid" aria-hidden="true">
        {Array.from({ length: 12 }, (_, i) => (
          <span key={i} />
        ))}
      </div>
      <Corner className="cl-corner cl-corner--s" />
      <Corner className="cl-corner cl-corner--e" />

      <header className="cl-head">
        <Crumbs items={[{ label: t('nav-colophon', { defaultValue: 'Colophon' }) }]} />
        <p className="kicker cl-kicker">{t('col-kicker', { defaultValue: 'Printed and engraved' })}</p>
        <h1 className="cl-h1 settle-title">{t('col-title', { defaultValue: 'Colophon' })}</h1>
        <span className="folio-rule" aria-hidden="true" />
        <div className="cl-head-row">
          <p className="cl-lede">{t('col-lede', { defaultValue: 'How these pages are set, coloured, ornamented and moved.' })}</p>
          <label className="cl-axis">
            <span className="cl-axis-k">
              {t('cl-axis-wght', { defaultValue: 'Weight axis' })} <span className="cl-axis-v num">{n(weight)}</span>
            </span>
            <input type="range" min={MIN_W} max={MAX_W} step={10} value={weight} onChange={(e) => setWeight(Number(e.target.value))} />
          </label>
        </div>
      </header>

      <section className="cl-sec" aria-labelledby="col-type">
        <p className="kicker cl-label">{t('col-type-label', { defaultValue: 'The faces' })}</p>
        <h2 id="col-type" className="cl-h2">
          {t('col-type-title-v2', { defaultValue: 'Three faces, all free' })}
        </h2>
        <div className="cl-faces">
          {faces.map((f) => (
            <div key={f.k} className="cl-face">
              <p className={`cl-specimen ${f.cls}`} dir="ltr">{f.sample}</p>
              <h3 className="cl-h3">{f.name}</h3>
              <p className="cl-p">{f.body}</p>
            </div>
          ))}
        </div>
        <p className="cl-note">{t('col-licence-v2', { defaultValue: 'All three are published under the SIL Open Font License and served from this site; nothing is fetched from a font service.' })}</p>
      </section>

      <section className="cl-sec" aria-labelledby="col-leaves">
        <p className="kicker cl-label">{t('cl-leaves-label', { defaultValue: 'The leaves' })}</p>
        <h2 id="col-leaves" className="cl-h2">
          {t('cl-leaves-title', { defaultValue: 'Every leaf, its tint and its figure' })}
        </h2>
        <p className="cl-p cl-p--lead">
          {t('cl-leaves-lede-v2', {
            defaultValue: 'Every leaf of the archive, the two reports included, shares one ground, laid vellum, and one pair of faces. Each keeps a single tint, which colours its kicker rule and its chips, and one figure of its own. A leaf about one field takes that field’s pigment.',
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

      <section className="cl-sec" aria-labelledby="col-palette">
        <p className="kicker cl-label">{t('col-palette-label', { defaultValue: 'The palette' })}</p>
        <h2 id="col-palette" className="cl-h2">
          {t('col-palette-title', { defaultValue: 'Paper, ink, metal and wax' })}
        </h2>
        <p className="cl-p cl-p--lead">
          {t('col-palette-lede-v2', { defaultValue: 'Body text is iron-gall ink on vellum, or vellum on walnut: both well past the contrast reading needs. Gilt is one hairline on vellum and never type.' })}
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
        <p className="kicker cl-label">{t('col-orn-label', { defaultValue: 'The ornament' })}</p>
        <h2 id="col-orn" className="cl-h2">
          {t('col-orn-title', { defaultValue: 'Engraved in code, not pasted in' })}
        </h2>
        <p className="cl-p cl-p--lead">
          {t('col-orn-lede-v2', {
            defaultValue: 'The folio has a short vocabulary. A double rule under every title, an engraved corner on a framed object, the seal, leader dots in every list of contents, and plate numbers in Roman. All of it is drawn as lines in the page, so it is sharp at any size and takes its colour from the page around it.',
          })}
        </p>
        <ul className="cl-orns">
          <li>
            <span className="cl-orn-art"><span className="folio-rule cl-rule-spec" aria-hidden="true" /></span>
            <span className="cl-cap">{t('col-orn-rule', { defaultValue: 'The folio rule: 1px ink, a 3px gap, 1px gilt' })}</span>
          </li>
          <li>
            <span className="cl-orn-art"><Corner /></span>
            <span className="cl-cap">{t('col-orn-corner-v2', { defaultValue: 'Engraved corner: on a plate, a nameplate or a letter, never round a title' })}</span>
          </li>
          <li>
            <span className="cl-orn-art"><Seal rv={false} label={t('seal-ring', { defaultValue: 'RMH RESEARCH · ACADEMIA SCIENTIARUM · QUO LONGIUS EO VERIUS · ' })} /></span>
            <span className="cl-cap">{t('col-orn-seal', { defaultValue: 'The seal, pressed when a paper is admitted' })}</span>
          </li>
          <li>
            <span className="cl-orn-art cl-orn-art--type" aria-hidden="true">
              <span className="cl-leader"><span>{t('col-orn-leader-a', { defaultValue: 'The cabinet' })}</span><span>{t('col-orn-leader-b', { defaultValue: 'Pl. IV' })}</span></span>
            </span>
            <span className="cl-cap">{t('col-orn-leader', { defaultValue: 'Leader dots join a name to its number; plates and figures are numbered in Roman' })}</span>
          </li>
        </ul>
      </section>

      <section className="cl-sec" aria-labelledby="col-motion">
        <p className="kicker cl-label">{t('col-motion-label', { defaultValue: 'The motion' })}</p>
        <h2 id="col-motion" className="cl-h2">
          {t('col-motion-title-v2', { defaultValue: 'Ink settles, once' })}
        </h2>
        <div className="cl-cols">
          <p className="cl-p">
            {t('col-motion-p1-v2', {
              defaultValue:
                'Every page arrives the same way, once: the double rule under its title draws from the inline start and the title rises eight pixels. When you move between pages the seal in the bar presses. A page may move its one figure, the sky turning or the rings drawing or a stamp landing, and nothing loops at rest.',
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
        <p className="kicker cl-label">{t('cl-credits-label', { defaultValue: 'Credits' })}</p>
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
            <span>{t('cl-cr-found-v2', { defaultValue: 'The fern on the r-index is Anna Atkins’s cyanotype (Cleveland Museum of Art, CC0). The growth rings on the academy page are a pine stump photographed by Arpingstone, the inkblots on Psychology are Hermann Rorschach’s plates of 1921, and the wax seal is a medieval impression held by the National Archives (all public domain, Wikimedia Commons). Each is printed in ink and vellum for its page.' })}</span>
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
