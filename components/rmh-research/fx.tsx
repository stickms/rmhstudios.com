/**
 * The academy's use of the venture effects kit (components/venture-fx), one small wrapper per effect so the pages
 * stay readable. Each is skinned in the academy's own language (vellum, walnut, gilt, wax, the engraved plates in
 * public/rmh-research/) and each says something about the subject:
 *
 *   PlateReveal       clip-path    the frontispiece plate opens like an iris
 *   Assembly          agentic      the archive's section list is set by three named hands
 *   CloseTunnel       tunnel       the foot of the home page, a gilt hyperspace into the motto
 *   EraDisintegrate   particles    three engraved plates break up and re-form as the academy's eras turn
 *   GenieBlock        genie        the charter's figures pour out of the page's foot and are drawn back up as they leave
 *   RefereeFlip       3D flip      the two referees on either face of one report
 *   PlateCylinder     cylinder     the twelve plates of the cabinet on a ring
 *   SpecimenField     momentum     the academy's instruments, to pick up and throw
 *   MarbleReveal      liquid       a fluid trail uncovers the engraving beneath the marbled endpaper
 *
 * The archive, search, paper and report pages carry none of them.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { AgenticBuild } from '@/components/venture-fx/AgenticBuild';
import { ClipReveal } from '@/components/venture-fx/ClipReveal';
import { Cylinder } from '@/components/venture-fx/Cylinder';
import { Disintegrate } from '@/components/venture-fx/Disintegrate';
import { Genie } from '@/components/venture-fx/Genie';
import { Flip3D } from '@/components/venture-fx/Flip3D';
import { LiquidReveal } from '@/components/venture-fx/LiquidReveal';
import { MomentumField } from '@/components/venture-fx/MomentumField';
import { Tunnel } from '@/components/venture-fx/Tunnel';
import type { FieldId } from '@/lib/rmh-research/types';
import { FieldPlate } from './plates';

const PLATE = {
  astro: '/rmh-research/plate-astro.jpg',
  botany: '/rmh-research/plate-botany.jpg',
  geometry: '/rmh-research/plate-geometry.jpg',
  marble: '/rmh-research/marble.jpg',
} as const;

/** Home: the engraved frontispiece plate, opened through a circle. */
export function PlateReveal() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <figure className="fx-plate">
      <ClipReveal shape="circle" zoom={1.15} className="fx-plate-clip">
        <img
          src={PLATE.astro}
          width={1600}
          height={900}
          loading="lazy"
          suppressHydrationWarning
          alt={t('fx-plate-alt', { defaultValue: 'An engraved plate of an armillary sphere: concentric rings crossed by a fan of meridians.' })}
        />
      </ClipReveal>
      <figcaption className="meta">{t('fx-plate-cap', { defaultValue: 'Plate of the celestial sphere, engraved for the academy’s frontispiece.' })}</figcaption>
    </figure>
  );
}

/** Home: the parts inside are marked `data-fx-build`; three named hands set them. */
export function Assembly({ children }: { children: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <AgenticBuild
      className="fx-assembly"
      agents={[
        { name: t('fx-agent-archivist', { defaultValue: 'Archivist' }), color: '#8a1c1c', ink: '#f3ebdb' },
        { name: t('fx-agent-referee', { defaultValue: 'Referee' }), color: '#1d3557', ink: '#f3ebdb' },
        { name: t('fx-agent-engraver', { defaultValue: 'Engraver' }), color: '#a07a2c', ink: '#20140d' },
      ]}
    >
      {children}
    </AgenticBuild>
  );
}

/** Home: the foot of the page, a tunnel of gilt and wax streaks resolving into the motto. */
export function CloseTunnel({ children }: { children: ReactNode }) {
  return (
    <Tunnel className="fx-tunnel" background="#20140d" colors={['#a07a2c', '#b8392d', '#f1e6cf']} blend="add" length={2.2}>
      {children}
    </Tunnel>
  );
}

/** Academy: three plates, one per era of the academy, breaking up into particles and re-forming. */
export function EraDisintegrate() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <Disintegrate
      className="fx-eras"
      copyClassName="fx-eras-copy"
      background="#20140d"
      renderStill={(c) => <img src={c.image} alt={c.alt} width={1600} height={900} loading="lazy" decoding="async" suppressHydrationWarning />}
      chapters={[
        {
          id: 'founding',
          image: PLATE.astro,
          alt: t('fx-era-1-alt', { defaultValue: 'An engraved sphere of rings and meridians.' }),
          content: (
            <>
              <p className="label">{t('fx-era-1-label', { defaultValue: 'The founding' })}</p>
              <h3 className="h2">{t('fx-era-1-title', { defaultValue: 'A few fields, a shared rule' })}</h3>
              <p className="body">{t('fx-era-1-body', { defaultValue: 'The first fellows publish in the older sciences and keep one rule: nothing counts until someone outside the circle has used it.' })}</p>
            </>
          ),
        },
        {
          id: 'growth',
          image: PLATE.botany,
          alt: t('fx-era-2-alt', { defaultValue: 'An engraved fan of branching stems.' }),
          content: (
            <>
              <p className="label">{t('fx-era-2-label', { defaultValue: 'The branching' })}</p>
              <h3 className="h2">{t('fx-era-2-title', { defaultValue: 'Fields open, references multiply' })}</h3>
              <p className="body">{t('fx-era-2-body', { defaultValue: 'New fields open from old ones, and each paper starts to name papers from further away than its own bench.' })}</p>
            </>
          ),
        },
        {
          id: 'crossing',
          image: PLATE.geometry,
          alt: t('fx-era-3-alt', { defaultValue: 'An engraved spiral of nested hexagons.' }),
          content: (
            <>
              <p className="label">{t('fx-era-3-label', { defaultValue: 'The crossings' })}</p>
              <h3 className="h2">{t('fx-era-3-title', { defaultValue: 'Results begin to travel' })}</h3>
              <p className="body">{t('fx-era-3-body', { defaultValue: 'A growing share of references cross a field, which is what the r-index was built to count twice.' })}</p>
            </>
          ),
        },
      ]}
    />
  );
}

/** Methods: the two referees on the two faces of one report. */
export function RefereeFlip() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <Flip3D className="fx-flip" trigger="hover" label={t('fx-flip-label', { defaultValue: 'Turn the report over to read the second referee' })}
      front={
        <div className="fx-flip-face">
          <p className="label">{t('fx-flip-a-label', { defaultValue: 'Referee A' })}</p>
          <h3 className="h3">{t('fx-flip-a-title', { defaultValue: 'From inside the field' })}</h3>
          <p className="body">{t('fx-flip-a-body', { defaultValue: 'Checks the method against the field’s own standards: the proof, the measurement, the prior work the paper must name.' })}</p>
        </div>
      }
      back={
        <div className="fx-flip-face fx-flip-face--back">
          <p className="label">{t('fx-flip-b-label', { defaultValue: 'Referee B' })}</p>
          <h3 className="h3">{t('fx-flip-b-title', { defaultValue: 'From another division' })}</h3>
          <p className="body">{t('fx-flip-b-body', { defaultValue: 'Reads it as someone it might travel to would: is the claim legible outside its home field, and does the abstract say only what the paper shows?' })}</p>
        </div>
      }
    />
  );
}

/** Cabinet: the twelve plates on a ring. */
export function PlateCylinder({ fields }: { fields: { id: FieldId; name: string; no: string; href: ReactNode }[] }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <Cylinder
      className="fx-ring"
      listClassName="fx-ring-list"
      faceClassName="fx-ring-face"
      label={t('fx-ring-label', { defaultValue: 'The twelve plates of the cabinet, on a ring. Drag or use the arrow keys to turn it.' })}
      items={fields}
      getKey={(f) => f.id}
      renderItem={(f) => (
        <>
          <span className="fx-ring-art" aria-hidden="true">
            <FieldPlate field={f.id} />
          </span>
          <span className="meta">{f.no}</span>
          {f.href}
        </>
      )}
    />
  );
}

/** Colophon: the academy's instruments, to pick up and throw. */
export function SpecimenField() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <MomentumField
      className="fx-instruments"
      label={t('fx-inst-label', { defaultValue: 'The academy’s instruments, to handle: drag one to throw it, tap one to strike it.' })}
      gravity={0.35}
      bodies={[
        { shape: 'torus', color: '#c08a35', metalness: 1, roughness: 0.28, size: 0.17, label: t('fx-inst-ring', { defaultValue: 'Armillary ring' }) },
        { shape: 'sphere', color: '#a07a2c', metalness: 1, roughness: 0.2, size: 0.15, label: t('fx-inst-globe', { defaultValue: 'Brass globe' }) },
        { shape: 'dodecahedron', color: '#1d3557', metalness: 0.2, roughness: 0.2, size: 0.15, label: t('fx-inst-dodeca', { defaultValue: 'Lapis dodecahedron' }) },
        { shape: 'cone', color: '#8a1c1c', metalness: 0.1, roughness: 0.3, size: 0.14, label: t('fx-inst-seal', { defaultValue: 'Wax seal' }) },
        { shape: 'octahedron', color: '#2f6b5e', metalness: 0.3, roughness: 0.25, size: 0.14, label: t('fx-inst-prism', { defaultValue: 'Verdigris prism' }) },
        { shape: 'capsule', color: '#f1e6cf', metalness: 0, roughness: 0.5, size: 0.13, label: t('fx-inst-quill', { defaultValue: 'Ivory stylus' }) },
      ]}
    />
  );
}

/** Colophon: a fluid trail uncovers the engraving beneath the marbled endpaper. */
export function MarbleReveal({ children }: { children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  return (
    <LiquidReveal
      className="fx-marble"
      base={PLATE.marble}
      reveal={PLATE.botany}
      alt={t('fx-marble-alt', { defaultValue: 'A marbled endpaper in oxblood, indigo and gilt, with an engraving beneath it.' })}
      tint="#a07a2c"
    >
      {children}
    </LiquidReveal>
  );
}

/** Academy: static figures that pour in from below the fold like a genie, and are sucked away above it. */
export function GenieBlock({ children }: { children: ReactNode }) {
  return <Genie className="fx-genie">{children}</Genie>;
}
