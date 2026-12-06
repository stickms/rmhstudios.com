/**
 * /rmh-fashion/atelier — how a garment is made from a body, in six steps, as one pinned scene. The plate on the
 * stage is dressed a layer at a time as the steps go by, from the same wardrobe rules the studio runs on
 * (`wear()` evicts what held a slot; `layered()` sorts by thickness).
 */
import { useTranslation } from 'react-i18next';
import type { ReactNode } from 'react';
import { AgenticBuild, MomentumField } from '@/components/venture-fx';
import { DEFAULT_FIGURE, FIGURE_LIMITS } from '@/lib/fashion/figure';
import { getGarment } from '@/lib/fashion/garments';
import { dye, wear, type Outfit } from '@/lib/fashion/wardrobe';
import { Cta, PageHero } from './shared';
import { Bow, Cartouche, GiltFrame, Needle, Shears, TapeRule } from './ornament';
import { FashionPlate } from './FashionPlate';
import { FashionPage } from './motion/FashionPage';
import { PinnedScenes } from './motion/PinnedScenes';

const mm = (id: string) => Math.round((getGarment(id)?.offset ?? 0) * 1000);

/** The plate at each step: bare, then a shirt, a jumper, a coat, a parka that evicts the coat, then re-dyed. */
function stepOutfits(): Outfit[] {
  const bare: Outfit = { figure: { ...DEFAULT_FIGURE }, tone: 'sand', worn: [] };
  const shirt = wear(wear(wear(bare, 'shirt'), 'trousers'), 'dress-shoes');
  const jumper = wear(shirt, 'jumper');
  const coat = wear(jumper, 'coat');
  const parka = wear(coat, 'parka');
  const dyed = dye(dye(dye(parka, 'parka', 'rose'), 'jumper', 'sky'), 'trousers', 'bone');
  return [bare, shirt, jumper, coat, parka, dyed];
}

export default function AtelierPage() {
  const { t } = useTranslation('c-rmhfashion');
  const outfits = stepOutfits();
  const hMin = Math.round(FIGURE_LIMITS.height.min * 100);
  const hMax = Math.round(FIGURE_LIMITS.height.max * 100);

  const steps: Array<{ n: string; title: string; body: ReactNode; caption: string }> = [
    {
      n: 'I',
      title: t('atelier.s1.title', { defaultValue: 'Take the measure' }),
      body: t('atelier.s1.body', {
        defaultValue:
          'Three numbers make the figure: height from {{min}} to {{max}} centimetres, build, and taper, which widens the shoulders and narrows the waist about their midpoint. Every landmark, from the chin to the knee, is a fraction of the height, in the seven-and-a-half-head proportions figure drawing has used for centuries, so the whole body moves together.',
        min: hMin,
        max: hMax,
      }),
      caption: t('atelier.s1.caption', { defaultValue: 'The figure, bare: 175 cm, build and taper at the middle.' }),
    },
    {
      n: 'II',
      title: t('atelier.s2.title', { defaultValue: 'Name what it covers' }),
      body: t('atelier.s2.body', {
        defaultValue:
          'A pattern here is a sentence, not a drawing. A shirt is the torso from 14 per cent of its length up, and both arms to 92 per cent of the forearm, {{mm}} millimetres off the skin. Trousers are the lower third of the torso, the thighs, and the shins to 96 per cent of their length. Nothing says what the shirt looks like; the body it is put on says that.',
        mm: mm('shirt'),
      }),
      caption: t('atelier.s2.caption', { defaultValue: 'A shirt, trousers and shoes go on.' }),
    },
    {
      n: 'III',
      title: t('atelier.s3.title', { defaultValue: 'Give it a thickness' }),
      body: t('atelier.s3.body', {
        defaultValue:
          'The jumper sits {{jumper}} millimetres off the skin, the shirt {{shirt}}. That gap is the whole of the layering system: the jumper is drawn outside the shirt because it is outside the shirt, and no list anywhere says so.',
        jumper: mm('jumper'),
        shirt: mm('shirt'),
      }),
      caption: t('atelier.s3.caption', { defaultValue: 'A jumper, outside the shirt by the difference in their thickness.' }),
    },
    {
      n: 'IV',
      title: t('atelier.s4.title', { defaultValue: 'Loft the cloth' }),
      body: t('atelier.s4.body', {
        defaultValue:
          'Along each body segment the atelier sets between 8 and 26 stations, takes the body’s cross-section at each, pushes it out by the garment’s thickness and lofts a surface through the rings. A coat is that, at {{mm}} millimetres, over the torso, both arms and the top of the thighs widened and flared for the skirt of the coat.',
        mm: mm('coat'),
      }),
      caption: t('atelier.s4.caption', { defaultValue: 'A coat to the knee, lofted over everything beneath it.' }),
    },
    {
      n: 'V',
      title: t('atelier.s5.title', { defaultValue: 'One place, one thing' }),
      body: t('atelier.s5.body', {
        defaultValue:
          'The coat and the parka both claim the outer layer, so putting the parka on takes the coat off. It is the rule every dressing room already has, and it is the only rule: everything else the wardrobe does follows from it and from the millimetres.',
      }),
      caption: t('atelier.s5.caption', { defaultValue: 'The parka goes on; the coat goes back on the rail.' }),
    },
    {
      n: 'VI',
      title: t('atelier.s6.title', { defaultValue: 'Dye it, then poke it' }),
      body: t('atelier.s6.body', {
        defaultValue:
          'Twelve fixed dyes, re-applied to any worn piece without changing its shape. Then the ripple: every surface on the figure measures its distance from the same point on the chest, so one poke sends one wave across the body and everything on it, instead of each garment ringing on its own.',
      }),
      caption: t('atelier.s6.caption', { defaultValue: 'The same outfit in rose, sky and bone.' }),
    },
  ];

  const scenes = steps.map((s, i) => ({
    id: `step-${i + 1}`,
    visual: (
      <GiltFrame tone={i % 2 ? 'celadon' : 'ivory'} className="look-frame" as="figure">
        <FashionPlate outfit={outfits[i]!} title={s.caption} />
      </GiltFrame>
    ),
    content: (
      <div className="look-copy">
        <Cartouche className="look-n">{s.n}</Cartouche>
        <h3 className="f-title">{s.title}</h3>
        <p className="f-body">{s.body}</p>
        <p className="f-caption">{s.caption}</p>
      </div>
    ),
  }));

  return (
    <FashionPage>
      <PageHero
        kicker={t('nav.atelier', { defaultValue: 'Atelier' })}
        title={t('atelier.title', { defaultValue: 'From a body to a garment' })}
        script={t('atelier.script', { defaultValue: 'Six gestes du métier' })}
        lede={t('atelier.lede', {
          defaultValue:
            'There is no garment geometry anywhere in this house, only body geometry with an offset. Here is how a figure is measured, covered, thickened, lofted, dressed and dyed, one step at a time.',
        })}
      >
        <Shears className="hero-shears" />
      </PageHero>

      <div className="fwrap">
        <TapeRule className="tape-rule" />
      </div>

      <PinnedScenes scenes={scenes} className="atelier-scenes" label={t('atelier.steps-label', { defaultValue: 'Six steps' })} />

      <Bow />

      <section className="fsec" aria-labelledby="rmhf-notions">
        <div className="fwrap">
          <p className="f-kicker">{t('atelier.notions-kicker', { defaultValue: 'The notions tray' })}</p>
          <h2 id="rmhf-notions" className="f-title">
            {t('atelier.notions-title', { defaultValue: 'Pick them up, throw them, watch them settle.' })}
          </h2>
          <MomentumField
            className="notions"
            label={t('atelier.notions-label', { defaultValue: 'A tray of sewing notions you can drag and throw' })}
            gravity={0.6}
            environment
            bodies={[
              { shape: 'cylinder', color: '#d98c98', metalness: 0.2, roughness: 0.4, size: 0.12, label: t('atelier.notion-spool', { defaultValue: 'Spool of rose silk' }) },
              { shape: 'cone', color: '#d3e4d9', metalness: 0.1, roughness: 0.35, size: 0.1, label: t('atelier.notion-thimble', { defaultValue: 'Celadon thimble' }) },
              { shape: 'torus', color: '#b8893a', metalness: 1, roughness: 0.25, size: 0.12, label: t('atelier.notion-ring', { defaultValue: 'Gilt tape ring' }) },
              { shape: 'sphere', color: '#fffaf3', metalness: 0.2, roughness: 0.2, clearcoat: 1, size: 0.1, label: t('atelier.notion-pearl', { defaultValue: 'Pearl button' }) },
              { shape: 'octahedron', color: '#b8893a', metalness: 1, roughness: 0.2, size: 0.09, label: t('atelier.notion-stud', { defaultValue: 'Gold stud' }) },
              { shape: 'capsule', color: '#94414f', metalness: 0.3, roughness: 0.3, size: 0.1, label: t('atelier.notion-needle', { defaultValue: 'Needle case' }) },
            ]}
          />
        </div>
      </section>

      <section className="fsec" aria-labelledby="rmhf-craft">
        <AgenticBuild
          className="fwrap craft"
          agents={[
            { name: t('atelier.agent-cutter', { defaultValue: 'Cutter' }), color: '#94414f' },
            { name: t('atelier.agent-fitter', { defaultValue: 'Fitter' }), color: '#3d6858' },
            { name: t('atelier.agent-dyer', { defaultValue: 'Dyer' }), color: '#74501a' },
          ]}
        >
          <h2 id="rmhf-craft" className="f-title" data-fx-build="">
            {t('atelier.craft-title', { defaultValue: 'What the studio refuses to do' })}
          </h2>
          <ul className="craft-list">
            <li data-fx-build="">
              <h3 className="f-heading">{t('atelier.craft-1.title', { defaultValue: 'No second pattern for a second size.' })}</h3>
              <p className="f-body">
                {t('atelier.craft-1.body', { defaultValue: 'One entry per garment fits every figure from the shortest to the tallest, because the entry never mentions a size.' })}
              </p>
            </li>
            <li data-fx-build="">
              <h3 className="f-heading">{t('atelier.craft-2.title', { defaultValue: 'No drawing order to maintain.' })}</h3>
              <p className="f-body">
                {t('atelier.craft-2.body', { defaultValue: 'Layers sort by their thickness. A new garment finds its own place in the stack the moment it has a number.' })}
              </p>
            </li>
            <li data-fx-build="">
              <h3 className="f-heading">{t('atelier.craft-3.title', { defaultValue: 'No colour that changes with the lights.' })}</h3>
              <p className="f-body">
                {t('atelier.craft-3.body', { defaultValue: 'The dyes are fixed values, read by the swatch and the cloth alike, so what you picked is what you get.' })}
              </p>
            </li>
          </ul>
          <Needle className="craft-needle" />
          <div className="center-cta">
            <Cta to="/rmh-fashion/studio">{t('home.cta-studio', { defaultValue: 'Enter the studio' })}</Cta>
          </div>
        </AgenticBuild>
      </section>
    </FashionPage>
  );
}
