/**
 * The clinic walk, the front page of RMH Deeplink (`/deeplink`): scrolling the document walks a
 * camera down a bright corridor, one room per screen. Each room's words are a fixed layer that the scene scales and
 * fades past (`ClinicScene.tsx`); a floor-plan rail on the inline-end edge has a button per room and a readout counts the
 * metres. Server HTML is complete: every room's words are in flow, readable and linked, until the page arms itself.
 *
 * The headline splits into letter spans in React (never by touching the DOM afterwards), so server and client agree. The
 * heading carries the whole text as its `aria-label` and the spans are `aria-hidden`.
 */
import { Fragment, useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { motionStill } from '@/lib/appearance/prefs';
import { ClinicHeader } from '../Chrome';
import { DlLink } from '../shared';
import { ClinicScene } from './ClinicScene';
import type { ClinicMode, ClinicProgress } from './ClinicScene';
import { useClinicCopy } from './copy';
import type { Part } from './copy';
import { CLINIC_ROOMS, roomAnchor } from './rooms';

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

const anchor = roomAnchor;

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
  // The room the camera is in names the panel that grows into a page (`morph.ts`).
  useEffect(() => {
    const el = document.documentElement;
    el.dataset.dlRoom = CLINIC_ROOMS[progress.at]?.id ?? CLINIC_ROOMS[0]!.id;
  }, [progress.at]);

  const copy = useClinicCopy();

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
      <ClinicHeader walk={{ toTop, toLast }} />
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
                        <DlLink to={to} className={li === 0 ? 'dlc-link dlc-go' : 'dlc-link'}>
                          {c.links[li]}
                          {li === 0 ? (
                            <svg viewBox="0 0 16 16" aria-hidden="true" focusable="false">
                              <path d="M2.5 8h11M9 3.5 13.5 8 9 12.5" />
                            </svg>
                          ) : null}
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
