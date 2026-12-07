/**
 * /rmh-research/colophon — how the academy's pages are set and built: the two
 * faces, the palette with its names, the ornament vocabulary drawn live, and
 * what moves and why. A colophon in the printer's sense, with nothing hidden.
 */
import { useTranslation } from 'react-i18next';
import { AcanthusRule, Armillary, Corner, Crest, Endpaper, Rosette, Seal } from './ornament';
import { MarbleReveal, SpecimenField } from './fx';
import { PageHead, SecHead } from './shared';

export default function ColophonPage() {
  const { t } = useTranslation('c-rmh-research');

  const swatches = [
    { v: '--vellum', name: t('col-sw-vellum', { defaultValue: 'Vellum' }), use: t('col-sw-vellum-use', { defaultValue: 'The page' }) },
    { v: '--ink', name: t('col-sw-ink', { defaultValue: 'Iron-gall ink' }), use: t('col-sw-ink-use', { defaultValue: 'Text' }) },
    { v: '--sepia', name: t('col-sw-sepia', { defaultValue: 'Sepia' }), use: t('col-sw-sepia-use', { defaultValue: 'Labels and notes' }) },
    { v: '--gilt', name: t('col-sw-gilt', { defaultValue: 'Gilt' }), use: t('col-sw-gilt-use', { defaultValue: 'Ornament and frames' }) },
    { v: '--wax', name: t('col-sw-wax', { defaultValue: 'Sealing wax' }), use: t('col-sw-wax-use', { defaultValue: 'The one action per view' }) },
    { v: '--walnut', name: t('col-sw-walnut', { defaultValue: 'Walnut' }), use: t('col-sw-walnut-use', { defaultValue: 'The cabinet and its scenes' }) },
    { v: '--prussian', name: t('col-sw-prussian', { defaultValue: 'Prussian blue' }), use: t('col-sw-prussian-use', { defaultValue: 'Endpapers' }) },
    { v: '--verdigris', name: t('col-sw-verdigris', { defaultValue: 'Verdigris' }), use: t('col-sw-verdigris-use', { defaultValue: 'Endpapers' }) },
  ];

  return (
    <div className="col">
      <PageHead
        crumbs={[{ label: t('nav-colophon', { defaultValue: 'Colophon' }) }]}
        kicker={t('col-kicker', { defaultValue: 'Printed and engraved' })}
        title={t('col-title', { defaultValue: 'Colophon' })}
        lede={t('col-lede', { defaultValue: 'How these pages are set, coloured, ornamented and moved.' })}
      />

      <MarbleReveal />

      <section className="sec sec--tight" aria-labelledby="col-type">
        <div className="wrap">
          <SecHead label={t('col-type-label', { defaultValue: 'The faces' })} title={<span id="col-type">{t('col-type-title', { defaultValue: 'Two faces, both free' })}</span>} />
          <div className="cols-2 col-faces">
            <div className="col-face" data-rv="rise">
              <p className="col-specimen col-specimen--display">Aa Qq &amp; 1726</p>
              <h3 className="h3">Playfair Display</h3>
              <p className="body mute">
                {t('col-playfair', {
                  defaultValue:
                    'Claus Eggers Sørensen’s display face, drawn from the high-contrast transitional types of the late eighteenth century, when the pointed pen and copperplate engraving shaped letters. It sets every heading, figure and medallion here.',
                })}
              </p>
            </div>
            <div className="col-face" data-rv="rise">
              <p className="col-specimen col-specimen--text">Aa Qq &amp; 1726</p>
              <h3 className="h3">Spectral</h3>
              <p className="body mute">
                {t('col-spectral', {
                  defaultValue:
                    'Production Type’s text face, made for reading on screens. It sets the abstracts, the tables and everything long. Data use its lining, tabular figures; prose uses its old-style ones.',
                })}
              </p>
            </div>
          </div>
          <p className="meta col-licence">
            {t('col-licence', { defaultValue: 'Both are published under the SIL Open Font License and served from this site; nothing is fetched from a font service.' })}
          </p>
        </div>
      </section>

      <section className="sec sec--rule" aria-labelledby="col-palette">
        <div className="wrap">
          <SecHead
            label={t('col-palette-label', { defaultValue: 'The palette' })}
            title={<span id="col-palette">{t('col-palette-title', { defaultValue: 'Paper, ink, metal and wax' })}</span>}
            lede={t('col-palette-lede', { defaultValue: 'Body text is iron-gall ink on vellum, or vellum on walnut: both well past the contrast reading needs. Gilt is for ornament and large type only.' })}
          />
          <ul className="col-swatches" data-rv="stagger">
            {swatches.map((s) => (
              <li key={s.v} className="col-swatch">
                <span className="col-chip" style={{ background: `var(${s.v})` }} aria-hidden="true" />
                <span className="h3">{s.name}</span>
                <span className="meta">{s.use}</span>
              </li>
            ))}
          </ul>
        </div>
      </section>

      <section className="sec sec--rule sec--walnut" aria-labelledby="col-orn">
        <div className="wrap">
          <SecHead
            label={t('col-orn-label', { defaultValue: 'The ornament' })}
            title={<span id="col-orn">{t('col-orn-title', { defaultValue: 'Engraved in code, not pasted in' })}</span>}
            lede={t('col-orn-lede', {
              defaultValue: 'Every frame, rosette and seal is drawn as lines in the page itself, so it is sharp at any size, takes its colour from the page around it, and can be engraved in stroke by stroke as you arrive. Ornament frames the text; it is never printed under it.',
            })}
          />
          <ul className="col-orns">
            <li className="col-orn" data-rv="draw">
              <span className="col-orn-art col-orn-corner"><Corner /></span>
              <span className="meta">{t('col-orn-corner', { defaultValue: 'Cartouche corner: stepped frame, volute and acanthus' })}</span>
            </li>
            <li className="col-orn" data-rv="draw">
              <span className="col-orn-art"><Crest /></span>
              <span className="meta">{t('col-orn-crest', { defaultValue: 'Crest: a scallop between C-scrolls' })}</span>
            </li>
            <li className="col-orn" data-rv="draw">
              <span className="col-orn-art col-orn-small"><Rosette petals={16} /></span>
              <span className="meta">{t('col-orn-rosette', { defaultValue: 'Rosette of sixteen petals' })}</span>
            </li>
            <li className="col-orn">
              <span className="col-orn-art col-orn-small"><Seal label={t('seal-ring', { defaultValue: 'RMH RESEARCH · ACADEMIA SCIENTIARUM · QUO LONGIUS EO VERIUS · ' })} /></span>
              <span className="meta">{t('col-orn-seal', { defaultValue: 'The seal, pressed when a paper is admitted' })}</span>
            </li>
            <li className="col-orn" data-rv="draw">
              <span className="col-orn-art col-orn-small"><Armillary /></span>
              <span className="meta">{t('col-orn-armillary', { defaultValue: 'Armillary sphere: the frontispiece device' })}</span>
            </li>
            <li className="col-orn">
              <span className="col-orn-art col-orn-endpaper"><Endpaper seed={5} /></span>
              <span className="meta">{t('col-orn-endpaper', { defaultValue: 'Marbled endpaper, combed by turbulence' })}</span>
            </li>
          </ul>
        </div>
      </section>

      <section className="sec sec--rule" aria-labelledby="col-inst">
        <div className="wrap">
          <SecHead label={t('col-inst-label', { defaultValue: 'The instruments' })} title={<span id="col-inst">{t('col-inst-title', { defaultValue: 'Things to pick up' })}</span>} />
        </div>
        <SpecimenField />
      </section>

      <section className="sec sec--rule" aria-labelledby="col-motion">
        <div className="wrap split">
          <div className="split-aside">
            <SecHead label={t('col-motion-label', { defaultValue: 'The motion' })} title={<span id="col-motion">{t('col-motion-title', { defaultValue: 'Scenes that hold still' })}</span>} />
          </div>
          <div className="split-main prose body stack-m">
            <p>
              {t('col-motion-p1', {
                defaultValue:
                  'The page scrolls as pages do. Where a scene has something to show, it holds still on screen while the scroll plays it: the frontispiece assembling, a paper’s citations sifted, a plate engraved line by line. Stop scrolling and everything stops.',
              })}
            </p>
            <p>
              {t('col-motion-p2', {
                defaultValue:
                  'Every scene is written to read without motion first. With reduced motion asked for, on a small screen, or before the page’s scripts arrive, the same scene is an ordinary section with every step shown and every figure drawn.',
              })}
            </p>
          </div>
        </div>
        <div className="wrap">
          <AcanthusRule />
        </div>
      </section>
    </div>
  );
}
