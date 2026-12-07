/**
 * The Mews' ten effects, skinned from the shared kit (components/venture-fx).
 * Each is a small section a page drops in; every label is a translated prop.
 * Pictures are drawn from the fleet's own cross-sections (public/images/rmh-cars).
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
  ClipReveal,
  Cylinder,
  Disintegrate,
  Flip3D,
  Flythrough,
  FlythroughSection,
  LiquidReveal,
  MomentumField,
  Tunnel,
} from '@/components/venture-fx';
import { CarsLink, Cta, SectionHead } from '../shared';
import { CoachWheel, FrameOrnament } from '../ornament';
import { CoachSilhouette } from '../CoachSilhouette';
import { useModels, type MewsModel } from '../models';
import { LINEAGE } from '../lineage';

/* 1 · Liquid cursor reveal: a lacquered door; the pointer wipes it to the coachbuilder's underdrawing. */
export function DoorReveal() {
  const { t } = useTranslation('c-rmh-cars');
  return (
    <section className="rmhc-sec rmhc-fx-door" aria-labelledby="rmhc-door-h">
      <div className="rmhc-wrap">
        <LiquidReveal
          base="/images/rmh-cars/door-lacquer.webp"
          reveal="/images/rmh-cars/door-draught.webp"
          alt={t('fx-door-alt', { defaultValue: 'A claret coach door lined in gilt, with a spoked wheel at its centre' })}
          tint="#d4af5a"
          tintStrength={0.5}
          radius={0.1}
          className="rmhc-door-reveal"
        >
          <div className="rmhc-door-copy">
            <p className="rmhc-kicker">{t('fx-door-kicker', { defaultValue: 'Under the lacquer' })}</p>
            <h2 className="rmhc-title" id="rmhc-door-h">
              {t('fx-door-title', { defaultValue: 'Every body begins as a line' })}
            </h2>
            <p className="rmhc-lede">
              {t('fx-door-lede', {
                defaultValue: 'Run a finger or the pointer across the door and the lacquer thins to the draughtsman’s first drawing: the side elevation, the wheel circles and the ground line.',
              })}
            </p>
          </div>
        </LiquidReveal>
      </div>
    </section>
  );
}

/* 7 · Hyperspace tunnel: the foot of the home page, lantern-lit, resolving into the closing band. */
export function LanternTunnel({ children }: { children: ReactNode }) {
  return (
    <Tunnel colors={['#8f6f2c', '#d4af5a', '#fff3cf']} background="#14070a" length={2.2}>
      {children}
    </Tunnel>
  );
}
/* 9 · Cylinder carousel: the seven bodies on a carriage-wheel ring. */
export function WheelCylinder() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  return (
    <section className="rmhc-sec rmhc-sec-dark">
      <div className="rmhc-wrap">
        <SectionHead
          kicker={t('fx-ring-kicker', { defaultValue: 'The carriage wheel' })}
          title={t('fx-ring-title', { defaultValue: 'Turn the ring' })}
          lede={t('fx-ring-lede', {
            defaultValue: 'Drag, scroll sideways or use the arrow keys to bring each body round. Choose the one in front to open its door.',
          })}
        />
      </div>
      <Cylinder<MewsModel>
        items={models}
        getKey={(m) => m.slug}
        label={t('fx-ring-label', { defaultValue: 'The seven bodies of the Mews' })}
        className="rmhc-ring"
        listClassName="rmhc-ring-list"
        faceClassName="rmhc-ring-face"
        renderItem={(m) => (
          <CarsLink to={`/rmh-cars/models/${m.slug}`} className="rmhc-frame rmhc-ring-card">
            <FrameOrnament />
            <CoachSilhouette spec={m.body} frame="body" className="rmhc-ring-svg" />
            <span className="rmhc-bay-name">{m.info.name}</span>
            <span className="rmhc-bay-epithet">{m.copy.epithet}</span>
          </CarsLink>
        )}
      />
    </section>
  );
}

/* 3 · Object click momentum: gilt wheels, brass and a ruby to strike and throw. */
export function BrassForge() {
  const { t } = useTranslation('c-rmh-cars');
  return (
    <section className="rmhc-sec">
      <div className="rmhc-wrap">
        <SectionHead
          kicker={t('fx-forge-kicker', { defaultValue: 'The harness room' })}
          title={t('fx-forge-title', { defaultValue: 'Brass to handle' })}
          lede={t('fx-forge-lede', {
            defaultValue: 'A wheel rim, horse brasses and a lamp jewel, hung in the harness room. Strike one, or drag and throw it; they swing back to their pegs.',
          })}
        />
        <MomentumField
          label={t('fx-forge-label', { defaultValue: 'Throwable harness brass: a gilt wheel rim, brasses and a ruby lamp' })}
          className="rmhc-forge"
          gravity={0}
          float={0.2}
          bodies={[
            { shape: 'torus', color: '#d4af5a', metalness: 1, roughness: 0.28, size: 0.2, label: t('fx-forge-rim', { defaultValue: 'Wheel rim' }) },
            { shape: 'sphere', color: '#c79a3e', metalness: 1, roughness: 0.22, size: 0.13, label: t('fx-forge-brass', { defaultValue: 'Horse brass' }) },
            { shape: 'dodecahedron', color: '#b0172f', metalness: 0.2, roughness: 0.12, clearcoat: 1, size: 0.14, label: t('fx-forge-ruby', { defaultValue: 'Lamp jewel' }) },
            { shape: 'cylinder', color: '#8f6f2c', metalness: 1, roughness: 0.35, size: 0.12, label: t('fx-forge-hub', { defaultValue: 'Hub cap' }) },
            { shape: 'torusKnot', color: '#f2d98f', metalness: 1, roughness: 0.3, size: 0.13, label: t('fx-forge-knot', { defaultValue: 'Harness knot' }) },
          ]}
        />
      </div>
    </section>
  );
}

/* 4 · Particle disintegration: one body breaks up and re-forms as the next. */
export function BodyDust() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const pick = (slug: string) => models.find((m) => m.slug === slug)!;
  const chapters = [
    { slug: 'x', image: '/images/rmh-cars/body-x.webp' },
    { slug: 'black', image: '/images/rmh-cars/body-black.webp' },
    { slug: 'heli', image: '/images/rmh-cars/body-heli.webp' },
  ].map(({ slug, image }) => {
    const m = pick(slug);
    return {
      id: slug,
      image,
      alt: t('fx-dust-alt', { defaultValue: '{{name}} in side elevation, lacquered claret and lined in gilt', name: m.info.name }),
      content: (
        <>
          <p className="rmhc-kicker">{m.copy.epithet}</p>
          <h3 className="rmhc-title">{m.info.name}</h3>
          <p>{m.copy.tagline}</p>
          <CarsLink to={`/rmh-cars/models/${m.slug}`} className="rmhc-link">
            {t('showroom-open', { defaultValue: 'Open the {{name}} door', name: m.info.name })}
          </CarsLink>
        </>
      ),
    };
  });
  return (
    <section className="rmhc-fx-dust" aria-label={t('fx-dust-label', { defaultValue: 'Three bodies, one dissolving into the next' })}>
      <Disintegrate chapters={chapters} background="#14070a" aspect={16 / 9} align="end" copyClassName="rmhc-dust-copy" />
    </section>
  );
}

/* 6 · 3D product flip: the door crest turns to its specification. */
export function CrestFlip({ model }: { model: MewsModel }) {
  const { t } = useTranslation('c-rmh-cars');
  return (
    <section className="rmhc-sec rmhc-sec-dark">
      <div className="rmhc-wrap rmhc-split">
        <SectionHead
          kicker={t('fx-crest-kicker', { defaultValue: 'The door crest' })}
          title={t('fx-crest-title', { defaultValue: 'Turn it over' })}
          lede={t('fx-crest-lede', { defaultValue: 'Hover, tap or focus the crest to read what is on the reverse: the figures a driver and a rider both need.' })}
        />
        <Flip3D
          trigger="hover"
          label={t('fx-crest-label', { defaultValue: '{{name}} crest. Press to turn it over.', name: model.info.name })}
          className="rmhc-crest"
          front={
            <div className="rmhc-frame rmhc-crest-face">
              <FrameOrnament crown />
              <CoachWheel className="rmhc-crest-wheel" spokes={12} />
              <p className="rmhc-heading">{model.info.name}</p>
              <p className="rmhc-bay-epithet">{model.copy.epithet}</p>
            </div>
          }
          back={
            <div className="rmhc-frame rmhc-crest-face rmhc-crest-back">
              <FrameOrnament />
              <dl className="rmhc-specs">
                <div>
                  <dt>{t('spec-seats', { defaultValue: 'Seats' })}</dt>
                  <dd>{model.info.seats}</dd>
                </div>
                <div>
                  <dt>{t('spec-pickup', { defaultValue: 'Typical pickup' })}</dt>
                  <dd>{t('fact-eta', { defaultValue: '{{min}}–{{max}} min', min: model.info.etaMinutes[0], max: model.info.etaMinutes[1] })}</dd>
                </div>
                <div>
                  <dt>{t('spec-multiplier', { defaultValue: 'Fare multiplier' })}</dt>
                  <dd>{t('fact-multiplier', { defaultValue: '×{{n}}', n: model.info.fareMultiplier })}</dd>
                </div>
              </dl>
            </div>
          }
        />
      </div>
    </section>
  );
}

/* 8 · Clip-path reveal: the elevation opens through a circle, a wheel arch. */
export function ArchReveal({ model }: { model: MewsModel }) {
  const { t } = useTranslation('c-rmh-cars');
  return (
    <section className="rmhc-sec">
      <div className="rmhc-wrap">
        <figure className="rmhc-frame rmhc-arch">
          <FrameOrnament />
          <ClipReveal shape="circle" duration={1.3} className="rmhc-arch-clip">
            <CoachSilhouette
              spec={model.body}
              frame="body"
              className="rmhc-arch-svg"
              title={t('fx-arch-alt', { defaultValue: '{{name}} in side elevation', name: model.info.name })}
            />
          </ClipReveal>
          <figcaption className="rmhc-caption">
            {t('fx-arch-caption', { defaultValue: 'The {{name}}, in elevation: {{tag}}', name: model.info.name, tag: model.copy.tagline })}
          </figcaption>
        </figure>
      </div>
    </section>
  );
}

/* 2 · 3D flythrough: the lineage laid out in three coach-house halls. */
export function CoachHouseHalls() {
  const { t } = useTranslation('c-rmh-cars');
  const models = useModels();
  const halls = [
    { id: 'coach', title: t('fx-hall-coach', { defaultValue: 'The coach house' }), marks: ['1600s', '1700s'] },
    { id: 'early', title: t('fx-hall-early', { defaultValue: 'The workshop' }), marks: ['1783', '1817', '1838'] },
    { id: 'motor', title: t('fx-hall-motor', { defaultValue: 'The motor age' }), marks: ['1897', '1910s'] },
  ];
  return (
    <section className="rmhc-sec rmhc-fx-halls">
      <div className="rmhc-wrap">
        <SectionHead
          kicker={t('fx-hall-kicker', { defaultValue: 'The mews, room by room' })}
          title={t('fx-hall-title', { defaultValue: 'Fly through the halls' })}
          lede={t('fx-hall-lede', { defaultValue: 'The same seven ancestors, hung in three halls. Switch on the flight and scroll through them in depth.' })}
        />
      </div>
      <Flythrough
        enterLabel={t('fx-hall-on', { defaultValue: 'Fly through the halls' })}
        exitLabel={t('fx-hall-off', { defaultValue: 'Back to the page' })}
        navLabel={t('fx-hall-nav', { defaultValue: 'Halls' })}
        className="rmhc-halls"
        toggleClassName="rmhc-cta rmhc-cta-line"
      >
        {halls.map((h) => (
          <FlythroughSection key={h.id} label={h.title} className="rmhc-hall">
            <div className="rmhc-wrap">
              <h3 className="rmhc-title">{h.title}</h3>
              <ul className="rmhc-hall-list">
                {LINEAGE.filter((l) => h.marks.includes(l.mark)).map((l) => {
                  const m = models.find((x) => x.slug === l.slug)!;
                  return (
                    <li key={l.slug}>
                      <CoachSilhouette spec={m.body} frame="body" className="rmhc-hall-svg" />
                      <p className="rmhc-kicker">{l.mark}</p>
                      <p className="rmhc-heading">{m.copy.ancestor}</p>
                      <CarsLink to={`/rmh-cars/models/${l.slug}`} className="rmhc-link">
                        {t('heritage-became', { defaultValue: 'Became {{name}}', name: m.info.name })}
                      </CarsLink>
                    </li>
                  );
                })}
              </ul>
            </div>
          </FlythroughSection>
        ))}
      </Flythrough>
      <div className="rmhc-center">
        <Cta to="/rmh-cars/models" variant="line">
          {t('cta-showroom', { defaultValue: 'Tour the showroom' })}
        </Cta>
      </div>
    </section>
  );
}
