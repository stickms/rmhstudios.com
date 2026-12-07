/**
 * /rmh-fashion/collections/$id — one collection: its story, then its four looks as a pinned scene (the plate
 * holds the stage while each look steps in), each with its garments, dyes and thickness, and a link that puts
 * the look on the 3D figure in the studio.
 */
import { useTranslation } from 'react-i18next';
import { Flip3D } from '@/components/venture-fx';
import { COLLECTION_IDS, outfitForLook, type CollectionId } from '@/lib/fashion/collections';
import { getGarment } from '@/lib/fashion/garments';
import { swatchVar } from '@/lib/fashion/palette';
import { layered } from '@/lib/fashion/wardrobe';
import { useFashionLabels } from '../labels';
import { useCollections } from './copy';
import { Cta, FLink, PageHero } from './shared';
import { Bow, Cartouche, GiltFrame, Initial } from './ornament';
import { FashionPlate } from './FashionPlate';
import { FashionPage } from './motion/FashionPage';
import { PinnedScenes } from './motion/PinnedScenes';

export default function CollectionPage({ id }: { id: CollectionId }) {
  const { t } = useTranslation('c-rmhfashion');
  const { garments, swatches } = useFashionLabels();
  const all = useCollections();
  const c = all.find((x) => x.id === id)!;
  const at = COLLECTION_IDS.indexOf(id);
  const next = all[(at + 1) % all.length]!;
  const [first, ...rest] = c.copy.story;

  const scenes = c.looks.map(({ look, copy, index }) => {
    const outfit = outfitForLook(look.id);
    const worn = layered(outfit);
    const outer = Math.round(Math.max(...worn.map((w) => w.garment.offset)) * 1000);
    return {
      id: look.id,
      visual: (
        <Flip3D
          trigger="hover"
          label={t('look.flip-label', { defaultValue: 'Turn the plate over to read what is worn', })}
          className="look-flip"
          front={
            <GiltFrame tone={index % 2 ? 'celadon' : 'silk'} className="look-frame" as="figure">
              <FashionPlate outfit={outfit} title={t('look.plate-title', { defaultValue: 'Fashion plate of {{name}}', name: copy.name })} />
              <figcaption className="f-caption look-turn">{t('look.turn', { defaultValue: 'Hover, tap or focus to turn over' })}</figcaption>
            </GiltFrame>
          }
          back={
            <GiltFrame tone="ivory" className="look-frame look-back">
              <h4 className="f-kicker">{t('look.garments-label', { defaultValue: 'Worn, innermost first' })}</h4>
          <ul className="look-garments" aria-label={t('look.garments-label', { defaultValue: 'Worn, innermost first' })}>
            {worn.map(({ item, garment }) => (
              <li key={item.garment}>
                <span className="dye-chip dye-chip-sm" style={{ background: `var(${swatchVar(item.swatch)})` }} aria-hidden="true" />
                <span>
                  {t('look.garment', {
                    defaultValue: '{{garment}} in {{dye}}',
                    garment: garments[item.garment] ?? item.garment,
                    dye: (swatches[item.swatch] ?? item.swatch).toLowerCase(),
                  })}
                </span>
                <span className="look-mm">{t('home.thick.mm', { defaultValue: '{{mm}} mm', mm: Math.round((getGarment(garment.id)?.offset ?? 0) * 1000) })}</span>
              </li>
            ))}
          </ul>
            </GiltFrame>
          }
        />
      ),
      content: (
        <div className="look-copy">
          <Cartouche className="look-n">{t('look.number', { defaultValue: 'Look {{n}}', n: index + 1 })}</Cartouche>
          <h3 className="f-title">{copy.name}</h3>
          <p className="f-body">{copy.note}</p>
          <p className="f-caption">
            {t('look.figure', {
              defaultValue: 'Figure {{height}} cm · outermost layer {{mm}} mm off the skin',
              height: Math.round(look.figure.height * 100),
              mm: outer,
            })}
          </p>
          <Cta to="/rmh-fashion/studio" look={look.id}>
            {t('look.dress', { defaultValue: 'Dress this look in 3D' })}
          </Cta>
        </div>
      ),
    };
  });

  return (
    <FashionPage>
      <PageHero kicker={c.copy.season} title={c.copy.name} script={c.copy.motto} lede={c.copy.lede} />

      <section className="fsec" aria-labelledby="rmhf-story">
        <div className="fwrap story">
          <h2 id="rmhf-story" className="f-kicker" data-rise>
            {t('collection.story', { defaultValue: 'The story' })}
          </h2>
          <p className="f-body f-dropcap" data-rise>
            <Initial letter={first?.charAt(0) ?? 'R'} />
            {first}
          </p>
          {rest.map((p) => (
            <p key={p.slice(0, 24)} className="f-body" data-rise>
              {p}
            </p>
          ))}
        </div>
      </section>

      <Bow />

      <PinnedScenes scenes={scenes} className="looks" label={t('collection.looks-label', { defaultValue: 'The looks' })} />

      <section className="fsec next-sec" aria-labelledby="rmhf-next">
        <div className="fwrap next">
          <p className="f-kicker">{t('collection.next', { defaultValue: 'Next collection' })}</p>
          <h2 id="rmhf-next" className="f-title">
            <FLink to={`/rmh-fashion/collections/${next.id}`} className="flink">
              {next.copy.name}
            </FLink>
          </h2>
          <p className="f-script-sm">{next.copy.motto}</p>
          <div className="curtain-ctas">
            <Cta to={`/rmh-fashion/collections/${next.id}`} variant="line">
              {t('collections.open', { defaultValue: 'Open the collection' })}
            </Cta>
            <Cta to="/rmh-fashion/lookbook" variant="line">
              {t('collection.all-looks', { defaultValue: 'All sixteen looks' })}
            </Cta>
          </div>
        </div>
      </section>
    </FashionPage>
  );
}
