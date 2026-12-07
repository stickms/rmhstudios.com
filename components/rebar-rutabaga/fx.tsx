/**
 * The ten venture-fx effects, skinned for the banquet: each one is a page
 * section here, and each page takes two or three at most.
 *
 *  - home: the candle's liquid trail (foundry → banquet), a genie on the doors,
 *    a tunnel into the closing line
 *  - menu: the nine courses on a cylinder, three cards that turn over
 *  - kitchen: a sphere breaking into particles and re-forming, the brigade
 *    assembled by a swarm of cursors
 *  - cellar: throwable bottles and pearls, a clip-path opening on the oil store
 *  - rooms: the evening as a flight through four rooms
 *
 * Every one renders its finished content on the server and with reduced motion.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import {
  AgenticBuild,
  ClipReveal,
  Cylinder,
  Disintegrate,
  Flip3D,
  Flythrough,
  FlythroughSection,
  Genie,
  LiquidReveal,
  MomentumField,
  Tunnel,
} from '@/components/venture-fx';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { courseText } from './copy';
import { Frame, Pearl } from './ornament';
import { RrLink, SectionHead } from './shared';

const IMG = '/images/rebar-rutabaga';

/** Home: the foundry in daylight, and under the candle's trail the banquet it became. */
export function FoundryToBanquet() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-section rr-section-tight" aria-labelledby="rr-liquid">
      <div className="rr-wrap">
        <SectionHead
          id="rr-liquid"
          kicker={t('fx.liquidKicker', { defaultValue: 'Before and after' })}
          title={t('fx.liquidTitle', { defaultValue: 'Draw the candle across the hall.' })}
          lede={t('fx.liquidLede', {
            defaultValue: 'The foundry as we found it, in 1998 light. Run a finger or the pointer over it and the table it became shows through the wake.',
          })}
        />
        <Frame>
          <LiquidReveal
            base={`${IMG}/foundry.svg`}
            reveal={`${IMG}/banquet.svg`}
            alt={t('fx.liquidAlt', { defaultValue: 'The foundry hall with its bulbs off, and, under the trail, the laid banquet table with lemon, oyster and pearls.' })}
            tint="#c9a24f"
            className="rr-liquid"
          />
        </Frame>
      </div>
    </section>
  );
}

/** Home: the three doors pour out of the page like a genie. */
export function GenieDoors({ children }: { children: ReactNode }) {
  return <Genie className="rr-genie">{children}</Genie>;
}

/** Home: the foot of the page is a tunnel that resolves into the closing line. */
export function ClosingTunnel({ children }: { children: ReactNode }) {
  return (
    <Tunnel colors={['#a9afb1', '#ffb45a', '#fff1d0']} background="#0a0807" className="rr-tunnel">
      {children}
    </Tunnel>
  );
}

/** Menu: the nine courses on a ring that turns with a drag. */
export function CourseCylinder() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-section" aria-labelledby="rr-cyl">
      <div className="rr-wrap">
        <SectionHead
          id="rr-cyl"
          kicker={t('fx.cylKicker', { defaultValue: 'Turn the table' })}
          title={t('fx.cylTitle', { defaultValue: 'The nine, on a carousel.' })}
          lede={t('fx.cylLede', { defaultValue: 'Drag or scroll sideways, or use the arrow keys. The course in front is the one being served.' })}
        />
      </div>
      <Cylinder
        items={COURSES}
        getKey={(c) => c.id}
        label={t('fx.cylLabel', { defaultValue: 'The nine courses' })}
        className="rr-cyl"
        listClassName="rr-cyl-list"
        faceClassName="rr-cyl-face"
        renderItem={(c) => {
          const text = courseText(c.id, t);
          return (
            <RrLink to={`/rebar-rutabaga/menu/${c.id}`} className="rr-cyl-link">
              <span className="rr-course-no" aria-hidden="true">
                {c.no}
              </span>
              <Pearl course={c.id} className="rr-cyl-pearl" style={{ width: `${56 + c.diameterMm * 1.6}px` }} />
              <span className="rr-heading">{text.name}</span>
              <span className="rr-track-specs">
                <span>{t('site.course.mm', { defaultValue: '{{mm}} mm', mm: c.diameterMm })}</span>
                <span>{t('site.course.temp', { defaultValue: '{{temp}} °C', temp: c.tempC })}</span>
              </span>
            </RrLink>
          );
        }}
      />
    </section>
  );
}

/** Menu: three signature courses, each a card that turns to its bath. */
export function TurnCards() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const picks = COURSES.filter((c) => c.signature || c.no === 1 || c.no === 9).slice(0, 3);
  return (
    <section className="rr-section" aria-labelledby="rr-turn">
      <div className="rr-wrap">
        <SectionHead
          id="rr-turn"
          kicker={t('fx.turnKicker', { defaultValue: 'Both sides of the plate' })}
          title={t('fx.turnTitle', { defaultValue: 'Turn it over for the bath.' })}
          lede={t('fx.turnLede', { defaultValue: 'Hover, tap or focus a card: the back is the recipe for the skin.' })}
        />
        <div className="rr-grid rr-grid-3">
          {picks.map((c) => {
            const text = courseText(c.id, t);
            return (
              <Flip3D
                key={c.id}
                className="rr-flip"
                label={t('fx.turnLabel', { defaultValue: 'Turn {{name}} over', name: text.name })}
                front={
                  <Frame className="rr-flip-face">
                    <Pearl course={c.id} className="rr-flip-pearl" style={{ width: `${70 + c.diameterMm * 1.4}px` }} />
                    <h3 className="rr-heading">{text.name}</h3>
                    <p className="rr-track-specs">
                      <span>{t('site.course.mm', { defaultValue: '{{mm}} mm', mm: c.diameterMm })}</span>
                      <span>{t('site.course.temp', { defaultValue: '{{temp}} °C', temp: c.tempC })}</span>
                    </p>
                  </Frame>
                }
                back={
                  <Frame className="rr-flip-face">
                    <p className="rr-label">{t('fx.turnBath', { defaultValue: 'The bath' })}</p>
                    <p className="rr-body">{text.bath}</p>
                    <p className="rr-label">{t('fx.turnAllergens', { defaultValue: 'Contains' })}</p>
                    <p className="rr-body">{text.allergens}</p>
                  </Frame>
                }
              />
            );
          })}
        </div>
      </div>
    </section>
  );
}

/** Kitchen: juice, bath, sphere. The picture breaks into particles and re-forms as the next. */
export function SphereChapters() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const chapters = [
    {
      id: 'juice',
      image: `${IMG}/juice.svg`,
      alt: t('fx.chJuiceAlt', { defaultValue: 'Gold droplets of pressed juice on black.' }),
      title: t('fx.chJuiceTitle', { defaultValue: 'One: a liquid.' }),
      body: t('fx.chJuiceBody', { defaultValue: 'Juice or stock, thickened to 0.5 per cent alginate. It pours, it runs, it has no shape of its own.' }),
    },
    {
      id: 'bath',
      image: `${IMG}/bath.svg`,
      alt: t('fx.chBathAlt', { defaultValue: 'Concentric ripples spreading from a drop on the surface of the bath.' }),
      title: t('fx.chBathTitle', { defaultValue: 'Two: the bath.' }),
      body: t('fx.chBathBody', { defaultValue: 'A drop into calcium at 4 °C. The skin forms from the outside in, about a tenth of a millimetre a second.' }),
    },
    {
      id: 'sphere',
      image: `${IMG}/sphere.svg`,
      alt: t('fx.chSphereAlt', { defaultValue: 'A gold sphere on a pewter plate.' }),
      title: t('fx.chSphereTitle', { defaultValue: 'Three: a sphere.' }),
      body: t('fx.chSphereBody', { defaultValue: 'Rinsed, plated and told what it is in one sentence. It holds for four minutes; then it is liquid again, in your mouth.' }),
    },
  ];
  return (
    <section aria-labelledby="rr-chapters" className="rr-chapters">
      <h2 id="rr-chapters" className="rr-skip-h">
        {t('fx.chaptersTitle', { defaultValue: 'From liquid to sphere in three steps' })}
      </h2>
      <Disintegrate
        background="#0a0807"
        className="rr-disint"
        copyClassName="rr-disint-copy"
        chapters={chapters.map((c) => ({
          id: c.id,
          image: c.image,
          alt: c.alt,
          content: (
            <>
              <h3 className="rr-title">{c.title}</h3>
              <p className="rr-body">{c.body}</p>
            </>
          ),
        }))}
      />
    </section>
  );
}

/** Kitchen: the brigade, assembled by a swarm of labelled cursors. */
export function BuildBrigade({ children }: { children: ReactNode }) {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <AgenticBuild
      agents={[
        { name: t('fx.agentBath', { defaultValue: 'Bath' }), color: '#c9a24f', ink: '#0a0807' },
        { name: t('fx.agentPass', { defaultValue: 'Pass' }), color: '#a9afb1', ink: '#0a0807' },
        { name: t('fx.agentCold', { defaultValue: 'Garde-manger' }), color: '#c0404b', ink: '#fff' },
      ]}
    >
      {children}
    </AgenticBuild>
  );
}

/** Cellar: throwable bottles, a cork and pearls over the oil store's floor. */
export function CellarToys() {
  const { t } = useTranslation('c-rebar-rutabaga');
  return (
    <section className="rr-section" aria-labelledby="rr-toys">
      <div className="rr-wrap">
        <SectionHead
          id="rr-toys"
          kicker={t('fx.toysKicker', { defaultValue: 'Handle with care' })}
          title={t('fx.toysTitle', { defaultValue: 'Pick up a bottle.' })}
          lede={t('fx.toysLede', { defaultValue: 'Drag one and let go; they knock into each other and the pearls. Nothing here breaks.' })}
        />
        <Frame>
          <MomentumField
            label={t('fx.toysLabel', { defaultValue: 'Bottles, a cork and pearls to throw' })}
            className="rr-toys"
            gravity={0.35}
            float={0.2}
            bodies={[
              { shape: 'capsule', color: '#2a4a2e', metalness: 0.2, roughness: 0.25, size: 0.2, label: t('fx.toyMosel', { defaultValue: 'Mosel riesling' }) },
              { shape: 'capsule', color: '#5d1a22', metalness: 0.2, roughness: 0.25, size: 0.2, label: t('fx.toyRhone', { defaultValue: 'Northern Rhône syrah' }) },
              { shape: 'capsule', color: '#c9a24f', metalness: 0.9, roughness: 0.3, size: 0.2, label: t('fx.toyJura', { defaultValue: 'Jura savagnin' }) },
              { shape: 'cylinder', color: '#a9afb1', metalness: 1, roughness: 0.3, size: 0.14, label: t('fx.toyPewter', { defaultValue: 'Pewter tankard' }) },
              { shape: 'sphere', color: '#edc845', metalness: 0.3, roughness: 0.2, size: 0.12, label: t('fx.toyPearl', { defaultValue: 'Birch pearl' }) },
              { shape: 'sphere', color: '#cfd3cc', metalness: 0.3, roughness: 0.2, size: 0.1, label: t('fx.toyOyster', { defaultValue: 'Oyster pearl' }) },
              { shape: 'torus', color: '#7d5a22', metalness: 0.5, roughness: 0.5, size: 0.11, label: t('fx.toyCork', { defaultValue: 'Cork ring' }) },
            ]}
          />
        </Frame>
      </div>
    </section>
  );
}

/** Cellar: the oil store opens through a clip-path. */
export function OpenFrame({ children }: { children: ReactNode }) {
  return (
    <ClipReveal shape="inset" zoom={1} className="rr-clip">
      {children}
    </ClipReveal>
  );
}

/** Rooms: the evening as four rooms to fly through. */
export function NightFlight() {
  const { t } = useTranslation('c-rebar-rutabaga');
  const stages = [
    ['17:15', t('fx.nightArrive', { defaultValue: 'Arrive' }), t('fx.nightArriveBody', { defaultValue: 'Over the weighbridge, coat taken, a glass of cold birch sap while the table is finished.' })],
    ['17:30', t('fx.nightSit', { defaultValue: 'Sit' }), t('fx.nightSitBody', { defaultValue: 'Twenty-two chairs, six steel tables, one candle each. Course one is already in the bath.' })],
    ['19:00', t('fx.nightTurn', { defaultValue: 'Turn' }), t('fx.nightTurnBody', { defaultValue: 'The first seating leaves at 19:00 and the second is seated by 20:15; the table is relaid in under fifteen minutes.' })],
    ['22:30', t('fx.nightLast', { defaultValue: 'Last glass' }), t('fx.nightLastBody', { defaultValue: 'The ninth course is a frozen sphere, and the last pour is the one from the cellar.' })],
  ] as const;
  return (
    <section className="rr-section" aria-labelledby="rr-night">
      <div className="rr-wrap">
        <SectionHead
          id="rr-night"
          kicker={t('fx.nightKicker', { defaultValue: 'An evening, in order' })}
          title={t('fx.nightTitle', { defaultValue: 'Fly through a night at the foundry.' })}
        />
      </div>
      <Flythrough
        enterLabel={t('fx.flyOn', { defaultValue: 'Fly through the night' })}
        exitLabel={t('fx.flyOff', { defaultValue: 'Back to the page' })}
        navLabel={t('fx.flyNav', { defaultValue: 'Stages of the evening' })}
        className="rr-fly"
        toggleClassName="rr-btn rr-btn-line"
      >
        {stages.map(([time, title, body]) => (
          <FlythroughSection key={time} label={title} className="rr-fly-plane">
            <Frame className="rr-panel">
              <p className="rr-label">{time}</p>
              <h3 className="rr-title">{title}</h3>
              <p className="rr-body">{body}</p>
            </Frame>
          </FlythroughSection>
        ))}
      </Flythrough>
    </section>
  );
}
