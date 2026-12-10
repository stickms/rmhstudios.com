/**
 * The clinic walk (`/deeplink/clinic`, a preview, not linked and not in the sitemap): scrolling the document walks a
 * camera down a bright corridor, one room per screen. Each room's words are a fixed layer that the scene scales and
 * fades past (`ClinicScene.tsx`); a floor-plan rail on the inline-end edge has a button per room and a readout counts the
 * metres. Server HTML is complete: every room's words are in flow, readable and linked, until the page arms itself.
 *
 * The headline splits into letter spans in React (never by touching the DOM afterwards), so server and client agree. The
 * heading carries the whole text as its `aria-label` and the spans are `aria-hidden`.
 */
import { Fragment, useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { motionStill } from '@/lib/appearance/prefs';
import { DlLink } from '../shared';
import { ClinicScene } from './ClinicScene';
import type { ClinicMode, ClinicProgress } from './ClinicScene';
import { CLINIC_ROOMS } from './rooms';

interface Part {
  text: string;
  /** The lighter-weight phrase. */
  light?: boolean;
}

interface RoomCopy {
  name: string;
  eyebrow: string;
  head: Part[];
  lede: string;
  links: string[];
}

/** Letters that join (Arabic, Hebrew) or stack (Indic) are never cut apart: those words move as one unit. */
const units = (word: string): string[] => (/[^ -ɏ -⁯]/.test(word) ? [word] : Array.from(word));

function Kinetic({ id, level, parts }: { id: string; level: 1 | 2; parts: Part[] }) {
  const label = parts.map((p) => p.text).join(' ');
  let n = 0;
  const Tag = level === 1 ? 'h1' : 'h2';
  return (
    <Tag id={id} className="dlc-h" aria-label={label}>
      {/* dir="auto": an untranslated Latin headline on an Arabic page keeps its letters and words in reading order. */}
      <span dir="auto">
        {parts.map((part, pi) => {
          const words = part.text.split(/\s+/).filter(Boolean);
          const inner = words.map((word, wi) => (
            <Fragment key={wi}>
              {wi > 0 ? ' ' : null}
              <span className="dlc-w" aria-hidden="true">
                {units(word).map((u, ui) => (
                  <span key={ui} className="dlc-c" style={{ '--i': n++ } as CSSProperties}>
                    {u}
                  </span>
                ))}
              </span>
            </Fragment>
          ));
          return (
            <Fragment key={pi}>
              {pi > 0 ? ' ' : null}
              {part.light ? <span className="dlc-lt">{inner}</span> : inner}
            </Fragment>
          );
        })}
      </span>
    </Tag>
  );
}

const anchor = (id: string) => `clinic-${id}`;

function go(i: number) {
  document
    .getElementById(anchor(CLINIC_ROOMS[i]!.id))
    ?.scrollIntoView({ behavior: motionStill() ? 'auto' : 'smooth', block: 'start' });
}

export function ClinicPage() {
  const { t } = useTranslation('c-deeplink');
  const rootRef = useRef<HTMLDivElement>(null);
  const [armed, setArmed] = useState(false);
  const [mode, setMode] = useState<ClinicMode>('pending');
  const [progress, setProgress] = useState<ClinicProgress>({ at: 0, metres: 0, start: true });
  useEffect(() => setArmed(true), []);

  const copy: RoomCopy[] = [
    {
      name: t('clinic.lobby-name', { defaultValue: 'Lobby' }),
      eyebrow: t('clinic.lobby-eyebrow', { defaultValue: 'RMH Deeplink / Night City' }),
      head: [
        { text: t('clinic.lobby-h1', { defaultValue: 'Cyberware, designed and built' }) },
        { text: t('clinic.lobby-h2', { defaultValue: 'in one building.' }), light: true },
      ],
      lede: t('clinic.lobby-lede', {
        defaultValue:
          'RMH Deeplink designs, machines and fits neural links, optics and limbs here. Every part ships with its measured failure rate.',
      }),
      links: [t('clinic.link-charter', { defaultValue: 'Charter' })],
    },
    {
      name: t('clinic.research-name', { defaultValue: 'Research wing' }),
      eyebrow: t('clinic.research-eyebrow', { defaultValue: 'Room 02 / Research' }),
      head: [
        { text: t('clinic.research-h1', { defaultValue: 'Four studies' }) },
        { text: t('clinic.research-h2', { defaultValue: 'are running now.' }), light: true },
      ],
      lede: t('clinic.research-lede', {
        defaultValue:
          'Decoder drift, closed-loop simulation, signal quality and implant rejection. Each study runs on simulated data with a known answer before it reaches a patient.',
      }),
      links: [
        t('clinic.link-co-scientist', { defaultValue: 'The co-scientist' }),
        t('clinic.link-methods', { defaultValue: 'Methods' }),
        t('clinic.link-open-problems', { defaultValue: 'Open problems' }),
        t('clinic.link-bibliography', { defaultValue: 'Bibliography' }),
      ],
    },
    {
      name: t('clinic.scan-name', { defaultValue: 'Scan room' }),
      eyebrow: t('clinic.scan-eyebrow', { defaultValue: 'Room 03 / Scan' }),
      head: [
        { text: t('clinic.scan-h1', { defaultValue: 'The implant load scan' }) },
        { text: t('clinic.scan-h2', { defaultValue: 'comes first.' }), light: true },
      ],
      lede: t('clinic.scan-lede', {
        defaultValue:
          'The scan counts the hardware you already carry and how your nervous system is coping with it. The result decides what we will fit.',
      }),
      links: [t('clinic.link-instrument', { defaultValue: 'Instrument' })],
    },
    {
      name: t('clinic.optics-name', { defaultValue: 'Optics lab' }),
      eyebrow: t('clinic.optics-eyebrow', { defaultValue: 'Room 04 / Optics / lenses by Kiroshi Opticals' }),
      head: [
        { text: t('clinic.optics-h1', { defaultValue: 'The Deeplink optic' }) },
        { text: t('clinic.optics-h2', { defaultValue: 'shows its confidence.' }), light: true },
      ],
      lede: t('clinic.optics-lede', {
        defaultValue:
          'A retinal implant with Kiroshi lenses. Each overlay carries a confidence value, so you can tell a measurement from an estimate.',
      }),
      links: [
        t('clinic.link-signal-quality', { defaultValue: 'Signal quality' }),
        t('clinic.link-decoder-design', { defaultValue: 'Decoder design' }),
      ],
    },
    {
      name: t('clinic.neural-name', { defaultValue: 'Neural lab' }),
      eyebrow: t('clinic.neural-eyebrow', { defaultValue: 'Room 05 / Neural / hardware by Zetatech' }),
      head: [
        { text: t('clinic.neural-h1', { defaultValue: 'The neural link' }) },
        { text: t('clinic.neural-h2', { defaultValue: 'logs its own drift.' }), light: true },
      ],
      lede: t('clinic.neural-lede', {
        defaultValue:
          'A cortical array paired with a Zetatech Sandevistan. Decoders lose accuracy over months, so the link records the loss and books its own retune.',
      }),
      links: [
        t('clinic.link-atlas', { defaultValue: 'Atlas' }),
        t('clinic.link-calibration-drift', { defaultValue: 'Calibration drift' }),
      ],
    },
    {
      name: t('clinic.foundry-name', { defaultValue: 'Foundry' }),
      eyebrow: t('clinic.foundry-eyebrow', { defaultValue: 'Room 06 / Foundry / steel from the Arasaka Corporation' }),
      head: [
        { text: t('clinic.foundry-h1', { defaultValue: 'Every part is machined' }) },
        { text: t('clinic.foundry-h2', { defaultValue: 'and tested here.' }), light: true },
      ],
      lede: t('clinic.foundry-lede', {
        defaultValue:
          'Housings, electrodes and blades are made on site. Each batch is tested to failure and the results are published with the part.',
      }),
      links: [
        t('clinic.link-capabilities', { defaultValue: 'Capabilities' }),
        t('clinic.link-closed-loop', { defaultValue: 'Closed-loop simulation' }),
        t('clinic.link-dataset-audit', { defaultValue: 'Dataset audit' }),
      ],
    },
    {
      name: t('clinic.theatre-name', { defaultValue: 'Theatre' }),
      eyebrow: t('clinic.theatre-eyebrow', { defaultValue: 'Room 07 / Theatre / cover by Trauma Team International' }),
      head: [
        { text: t('clinic.theatre-h1', { defaultValue: 'One surgeon' }) },
        { text: t('clinic.theatre-h2', { defaultValue: 'signs every chart.' }), light: true },
      ],
      lede: t('clinic.theatre-lede', {
        defaultValue:
          'A named surgeon carries out the install and answers for it. Trauma Team cover begins at the first incision.',
      }),
      links: [t('clinic.link-ethics', { defaultValue: 'Ethics' })],
    },
    {
      name: t('clinic.recovery-name', { defaultValue: 'Recovery' }),
      eyebrow: t('clinic.recovery-eyebrow', { defaultValue: 'Room 08 / Recovery' }),
      head: [
        { text: t('clinic.recovery-h1', { defaultValue: 'Calibration' }) },
        { text: t('clinic.recovery-h2', { defaultValue: 'at thirty days.' }), light: true },
      ],
      lede: t('clinic.recovery-lede', {
        defaultValue:
          'You stay one night. You return after thirty days for calibration, which is included in the price.',
      }),
      links: [
        t('clinic.link-write-up', { defaultValue: 'Write-up' }),
        t('clinic.link-glossary', { defaultValue: 'Glossary' }),
      ],
    },
  ];

  const total = CLINIC_ROOMS.length;
  const toTop = (e: React.MouseEvent) => {
    e.preventDefault();
    go(0);
  };
  const toLast = (e: React.MouseEvent) => {
    e.preventDefault();
    go(total - 1);
  };

  return (
    <div ref={rootRef} className="dlc" data-armed={armed ? '' : undefined} data-mode={mode}>
      <ClinicScene rootRef={rootRef} onProgress={setProgress} onMode={setMode} />
      <header className="dlc-top">
        <Link to="/deeplink/clinic" className="dlc-brand" onClick={toTop}>
          <i aria-hidden="true" />
          {t('clinic.brand', { defaultValue: 'RMH Deeplink' })}
        </Link>
        <a className="dlc-book" href={`#${anchor(CLINIC_ROOMS[total - 1]!.id)}`} onClick={toLast}>
          {t('clinic.book', { defaultValue: 'Book a chair' })}
        </a>
      </header>
      <div className="dlc-rooms">
        {CLINIC_ROOMS.map((room, i) => {
          const c = copy[i]!;
          const hid = `${anchor(room.id)}-h`;
          return (
            <section
              key={room.id}
              id={anchor(room.id)}
              className="dlc-room"
              data-room
              data-words={room.words}
              aria-labelledby={hid}
            >
              <div className="dlc-in" data-layer>
                <div className="dlc-txt">
                  <p className="dlc-k">{c.eyebrow}</p>
                  <Kinetic id={hid} level={i === 0 ? 1 : 2} parts={c.head} />
                  <p className="dlc-lede"><span dir="auto">{c.lede}</span></p>
                  <ul className="dlc-links">
                    {room.links.map((to, li) => (
                      <li key={to}>
                        <DlLink to={to} className="dlc-link">
                          {c.links[li]}
                        </DlLink>
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            </section>
          );
        })}
      </div>
      <nav className="dlc-plan" aria-label={t('clinic.rail', { defaultValue: 'Rooms' })}>
        {CLINIC_ROOMS.map((room, i) => (
          <button
            key={room.id}
            type="button"
            className="dlc-node"
            data-state={i === progress.at ? 'at' : i < progress.at ? 'past' : 'ahead'}
            aria-current={i === progress.at ? 'step' : undefined}
            aria-label={t('clinic.rail-room', {
              defaultValue: 'Room {{n}} of {{total}}, {{name}}',
              n: i + 1,
              total,
              name: copy[i]!.name,
            })}
            onClick={() => go(i)}
          >
            <span aria-hidden="true">{`${String(i + 1).padStart(2, '0')} ${copy[i]!.name}`}</span>
            <i aria-hidden="true" />
          </button>
        ))}
      </nav>
      <div className="dlc-depth" aria-hidden="true">
        <b>{String(progress.metres).padStart(2, '0')}</b>
        <span>
          {t('clinic.metres-in', { defaultValue: 'metres in' })} / {copy[progress.at]?.name}
        </span>
      </div>
      <div className="dlc-hint" data-show={progress.start ? '' : undefined} aria-hidden="true">
        <span>{t('clinic.hint', { defaultValue: 'Scroll to walk in' })}</span>
        <i />
      </div>
    </div>
  );
}
