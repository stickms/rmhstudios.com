/**
 * /rmh-fashion/collections/$id — "The album sheet". Each collection is a printed fashion-plate album: one look per
 * sheet with its plate number, and the cross-section of the clothes laid out as a thickness ladder (a real table,
 * innermost layer first, each bar its distance off the skin in millimetres). Four instances share this template and
 * differ by their dye (`--p-dye`, from the scene in fashion-house.css): the outlined numeral, the silk swatch and the
 * ladder's header rule. Fêtes de nuit alone opens on a night band. Glaces keeps its seventeen ticks, Trianon its ruled
 * ledger.
 *
 * Server HTML is the finished page. The sheets slide in and the bars grow once, when they first enter the viewport,
 * and only where motion is allowed (`data-pending` is set on the client after hydration, never on the server).
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { COLLECTION_IDS, outfitForLook, type CollectionId } from '@/lib/fashion/collections';
import { getGarment } from '@/lib/fashion/garments';
import { swatchVar, type SwatchId } from '@/lib/fashion/palette';
import { layered } from '@/lib/fashion/wardrobe';
import { useFashionLabels } from '../labels';
import { useCollections } from './copy';
import { FLink } from './shared';
import { FashionPlate } from './FashionPlate';
import { PLATES, SILKS } from './plates';

/** Twenty-four points of rose for the fireworks of Fêtes de nuit: fixed, so server and client agree. */
const STARS = Array.from({ length: 24 }, (_, i) => ({
  x: (i * 37 + 11) % 97,
  y: (i * 53 + 7) % 91,
  s: 2 + (i % 3),
  d: (i * 70) % 900,
}));

/** Marks a sheet as pending until it first enters the viewport, then lets CSS play its one-shot entrance. */
function useEnter() {
  const ref = useRef<HTMLElement>(null);
  useEffect(() => {
    const el = ref.current;
    if (
      !el ||
      window.matchMedia?.('(prefers-reduced-motion: reduce)').matches ||
      typeof IntersectionObserver === 'undefined'
    )
      return;
    if (el.getBoundingClientRect().top < window.innerHeight * 0.9) return;
    el.setAttribute('data-pending', 'true');
    const io = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) {
          el.removeAttribute('data-pending');
          io.disconnect();
        }
      },
      { rootMargin: '0px 0px -12% 0px' },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return ref;
}

export default function CollectionPage({ id }: { id: CollectionId }) {
  const { t } = useTranslation('c-rmhfashion');
  const { garments, swatches } = useFashionLabels();
  const all = useCollections();
  const c = all.find((x) => x.id === id)!;
  const at = COLLECTION_IDS.indexOf(id);
  const next = all[(at + 1) % all.length]!;
  const plate = PLATES[id];

  // One scale for the whole album, so a look's bars can be compared with the next sheet's: its thickest layer.
  const rows = c.looks.map(({ look, copy, index }) => {
    const worn = layered(outfitForLook(look.id)).map(({ item, garment }) => ({
      item,
      mm: Math.round((getGarment(garment.id)?.offset ?? 0) * 1000),
    }));
    return { look, copy, index, worn, outer: Math.max(...worn.map((w) => w.mm)) };
  });
  const scale = Math.max(...rows.map((r) => r.outer));

  return (
    <div className="al" data-album={id}>
      <div className={`al-band${id === 'fetes-de-nuit' ? ' fx-night' : ''}`}>
        {id === 'fetes-de-nuit' ? (
          <span className="al-stars al-stars-band" aria-hidden="true">
            {STARS.map((s, i) => (
              <i
                key={i}
                style={{ left: `${s.x}%`, top: `${s.y}%`, width: s.s + 1, height: s.s + 1, animationDelay: `${s.d}ms` }}
              />
            ))}
          </span>
        ) : null}
        <header className="al-head fx-wrap">
          <div className="al-head-copy">
            <p className="fx-caps al-season">{c.copy.season}</p>
            <h1 className="al-title">{c.copy.name}</h1>
            <p className="al-motto">{c.copy.motto}</p>
            <p className="al-lede">{c.copy.lede}</p>
            <p className="al-silk fx-caps">
              <img suppressHydrationWarning src={SILKS[id]} width={40} height={40} alt="" decoding="async" />
              <span>{t('album.silk', { defaultValue: 'The silk of {{name}}', name: c.copy.name })}</span>
            </p>
          </div>
          <figure className="al-print fx-mount">
            <div className="al-print-pair fx-mount-frame">
              <img
                suppressHydrationWarning
                src={plate.src}
                width={plate.width}
                height={plate.height}
                alt={t('album.print-alt', {
                  defaultValue: 'A hand-coloured fashion plate from the 1790s, a lady in a long white dress',
                })}
                decoding="async"
                fetchPriority="high"
              />
            </div>
            <figcaption className="al-print-cap">
              {t('album.print-cap', {
                defaultValue:
                  'Fashion plate by Nicolaus Heideloff, {{year}}. The Metropolitan Museum of Art, Open Access.',
                year: plate.year,
              })}
            </figcaption>
          </figure>
        </header>
      </div>

      <section className="al-story fx-wrap" aria-labelledby="rmhf-story">
        <h2 id="rmhf-story" className="fx-caps al-kicker">
          {t('collection.story', { defaultValue: 'The story' })}
        </h2>
        <div className="al-story-cols">
          {c.copy.story.map((p) => (
            <p key={p.slice(0, 24)}>{p}</p>
          ))}
        </div>
      </section>

      <div className="al-sheets" aria-label={t('collection.looks-label', { defaultValue: 'The looks' })} role="group">
        {rows.map((r) => (
          <Sheet
            key={r.look.id}
            id={id}
            r={r}
            total={rows.length}
            scale={scale}
            garments={garments}
            swatches={swatches}
          />
        ))}
      </div>

      <section className="al-next fx-wrap" aria-labelledby="rmhf-next">
        <p className="fx-caps al-kicker">{t('collection.next', { defaultValue: 'Next collection' })}</p>
        <h2 id="rmhf-next" className="al-next-name">
          <FLink to={`/rmh-fashion/collections/${next.id}`} className="fx-link">
            {next.copy.name}
          </FLink>
        </h2>
        <p className="al-motto">{next.copy.motto}</p>
        <div className="al-acts">
          <FLink to={`/rmh-fashion/collections/${next.id}`} className="fx-btn fx-btn-solid">
            {t('collections.open', { defaultValue: 'Open the collection' })}
          </FLink>
          <FLink to="/rmh-fashion/lookbook" className="fx-btn">
            {t('collection.all-looks', { defaultValue: 'All sixteen looks' })}
          </FLink>
        </div>
      </section>
    </div>
  );
}

function Sheet({
  id,
  r,
  total,
  scale,
  garments,
  swatches,
}: {
  id: CollectionId;
  r: {
    look: { id: string; figure: { height: number } };
    copy: { name: string; note: string };
    index: number;
    worn: { item: { garment: string; swatch: SwatchId }; mm: number }[];
    outer: number;
  };
  total: number;
  scale: number;
  garments: Record<string, string>;
  swatches: Record<string, string>;
}) {
  const { t } = useTranslation('c-rmhfashion');
  const ref = useEnter();
  const [hot, setHot] = useState<string | null>(null);
  const outfit = outfitForLook(r.look.id);
  const no = String(r.index + 1).padStart(2, '0');
  return (
    <article ref={ref} id={r.look.id} className="al-sheet" style={{ ['--scale' as string]: scale }}>
      <div className="al-plate-col">
        <span className="al-no" aria-hidden="true">
          {no}
        </span>
        <div className="al-plate-wrap">
          <FashionPlate
            outfit={outfit}
            hot={hot}
            title={t('look.plate-title', { defaultValue: 'Fashion plate of {{name}}', name: r.copy.name })}
          />
          {id === 'fetes-de-nuit' ? (
            <span className="al-stars" aria-hidden="true">
              {STARS.map((s, i) => (
                <i
                  key={i}
                  style={{ left: `${s.x}%`, top: `${s.y}%`, width: s.s, height: s.s, animationDelay: `${s.d}ms` }}
                />
              ))}
            </span>
          ) : null}
        </div>
      </div>
      <div className="al-tech">
        <p className="fx-caps al-plate-no">
          {t('look.number', { defaultValue: 'Look {{n}}', n: r.index + 1 })} / {total}
        </p>
        <h3 className="al-look">{r.copy.name}</h3>
        <p className="al-note">{r.copy.note}</p>
        <table className="al-ladder">
          <caption className="fx-caps">{t('look.garments-label', { defaultValue: 'Worn, innermost first' })}</caption>
          <tbody>
            {r.worn.map(({ item, mm }) => (
              <tr key={item.garment} onMouseEnter={() => setHot(item.garment)} onMouseLeave={() => setHot(null)}>
                <th scope="row">
                  {t('look.garment', {
                    defaultValue: '{{garment}} in {{dye}}',
                    garment: garments[item.garment] ?? item.garment,
                    dye: (swatches[item.swatch] ?? item.swatch).toLowerCase(),
                  })}
                </th>
                <td className="al-track">
                  <span
                    className="al-bar"
                    style={{
                      ['--w' as string]: `${(mm / scale) * 100}%`,
                      ['--dye' as string]: `var(${swatchVar(item.swatch)})`,
                    }}
                  />
                </td>
                <td className="al-mm">{t('home.thick.mm', { defaultValue: '{{mm}} mm', mm })}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="al-fig">
          {t('look.figure', {
            defaultValue: 'Figure {{height}} cm · outermost layer {{mm}} mm off the skin',
            height: Math.round(r.look.figure.height * 100),
            mm: r.outer,
          })}
        </p>
        <FLink to="/rmh-fashion/studio" look={r.look.id} className="fx-btn fx-btn-solid">
          {t('look.dress', { defaultValue: 'Dress this look in 3D' })}
        </FLink>
      </div>
    </article>
  );
}
