/**
 * Safety on the road, as three motorway signs over the lane, driven under in the order of a trip: before, during,
 * after, with a verge sign for the places a rider keeps. Square-cornered blue boards with a white inset border on a
 * gantry of posts and a truss, drawn in CSS; the live parts (the chat, the report window) are written in sign language
 * on the boards: white legend on blue, yellow for what is live. Written from what the rideshare's code does
 * (`lib/rideshare/safety.server.ts`, `report-window.ts`, `useDriverLocationShare.ts`, the driver review in
 * `/admin/rideshare`), with its numbers read from the same constants.
 *
 * Wide and tall enough, with motion allowed, the signs hang in a pinned scene and scroll carries the camera under
 * them one at a time (`useGantry`); otherwise they are four signs stacked, each whole. Two demonstrations are
 * the reader's to drive: the chat that closes itself when the trip ends or a block is made, and the 30-day
 * window in which a trip can be reported. Neither loops.
 */
import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { RIDE_REPORT_WINDOW_DAYS } from '@/lib/rideshare/report-window';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Cta } from './shared';
import { useStill } from './motion/still';

/** Wide and tall enough to pin, motion allowed. Otherwise the signs are stacked. */
export const GANTRY_QUERY = '(min-width: 1000px) and (min-height: 720px) and (prefers-reduced-motion: no-preference)';
/** The camera's stops: the approach (0), then the four signs. */
const STOPS = 5;
const smooth = (x: number) => {
  const c = Math.min(1, Math.max(0, x));
  return c * c * (3 - 2 * c);
};

/**
 * The camera: scroll through the tall scene sets `--s`, the stop the camera is at (0 to 3), holding on each sign for
 * most of its span and moving to the next over the rest. Focus on a sign scrolls its stop into place, so Tab can
 * reach everything.
 */
function useGantry(root: React.RefObject<HTMLElement | null>) {
  const still = useStill();
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    const mq = window.matchMedia(GANTRY_QUERY);
    let on = false;
    let queued = 0;
    let visible = false;
    const span = () => Math.max(1, el.offsetHeight - window.innerHeight);
    const paint = () => {
      queued = 0;
      const p = Math.min(1, Math.max(0, -el.getBoundingClientRect().top / span()));
      const raw = p * (STOPS - 1);
      const f = Math.min(STOPS - 2, Math.floor(raw));
      const s = Math.min(STOPS - 1, f + smooth((raw - f - 0.62) / 0.38));
      el.style.setProperty('--s', s.toFixed(3));
      el.dataset.at = String(Math.round(s));
    };
    const schedule = () => {
      if (visible && !queued) queued = requestAnimationFrame(paint);
    };
    const io = new IntersectionObserver(([e]) => {
      visible = Boolean(e?.isIntersecting);
      schedule();
    });
    const onFocus = (e: FocusEvent) => {
      const sign = (e.target as HTMLElement | null)?.closest<HTMLElement>('[data-stop]');
      if (!sign || !on) return;
      const i = Number(sign.dataset.stop);
      if (Math.round(Number(el.style.getPropertyValue('--s'))) === i) return;
      window.scrollTo({ top: el.getBoundingClientRect().top + window.scrollY + (i / (STOPS - 1)) * span() + 2 });
    };
    const apply = () => {
      on = mq.matches && !still;
      if (on) {
        el.dataset.scene = 'on';
        io.observe(el);
        window.addEventListener('scroll', schedule, { passive: true });
        window.addEventListener('resize', schedule);
        el.addEventListener('focusin', onFocus);
        visible = true;
        paint();
      } else {
        delete el.dataset.scene;
        el.style.removeProperty('--s');
        io.unobserve(el);
        window.removeEventListener('scroll', schedule);
        window.removeEventListener('resize', schedule);
        el.removeEventListener('focusin', onFocus);
      }
    };
    apply();
    mq.addEventListener('change', apply);
    return () => {
      mq.removeEventListener('change', apply);
      io.disconnect();
      window.removeEventListener('scroll', schedule);
      window.removeEventListener('resize', schedule);
      el.removeEventListener('focusin', onFocus);
      if (queued) cancelAnimationFrame(queued);
      delete el.dataset.scene;
    };
  }, [root, still]);
}

/** A sign arrow: a slim shaft and a long head, as on a motorway gantry. Ahead, or ahead-left for the verge. */
function Arrow({ bent = false }: { bent?: boolean }) {
  return (
    <svg className="sf-arrow" data-bent={bent ? 'yes' : 'no'} viewBox="0 0 80 140" aria-hidden="true" focusable="false">
      {bent ? (
        <>
          <path d="M44 140V89L33 70" fill="none" stroke="currentColor" strokeWidth="16" strokeLinejoin="miter" />
          <polygon points="0,0 26,46 -26,46" transform="translate(10 30) rotate(-30)" fill="currentColor" />
        </>
      ) : (
        <>
          <rect x="32" y="40" width="16" height="100" fill="currentColor" />
          <polygon points="40,0 74,52 6,52" fill="currentColor" />
        </>
      )}
    </svg>
  );
}

/** The chat that closes itself: live while the trip is under way, shut the moment it arrives or a block is made. */
function ChatDemo() {
  const { t } = useTranslation('c-rmh-cars');
  const [stage, setStage] = useState(1);
  const [blocked, setBlocked] = useState(false);
  const [draft, setDraft] = useState('');
  const [sent, setSent] = useState<string[]>([]);
  const [playing, setPlaying] = useState(false);
  const timer = useRef<number | null>(null);
  const stops = [
    t('sf-stop-pickup', { defaultValue: 'Pickup' }),
    t('sf-stop-route', { defaultValue: 'En route' }),
    t('sf-stop-arrived', { defaultValue: 'Arrived' }),
  ];
  const lines = [
    { from: 'driver', text: t('sf-chat-1', { defaultValue: 'Two minutes away. Silver estate, plate on your map.' }) },
    { from: 'rider', text: t('sf-chat-2', { defaultValue: 'I am by the bakery on the corner.' }) },
    { from: 'driver', text: t('sf-chat-3', { defaultValue: 'Seen you. Pulling in now.' }) },
  ];
  const open = stage < 2 && !blocked;
  useEffect(
    () => () => {
      if (timer.current) window.clearTimeout(timer.current);
    },
    [],
  );
  const play = () => {
    setBlocked(false);
    setStage(0);
    setPlaying(true);
    let n = 0;
    const tick = () => {
      n += 1;
      setStage(n);
      if (n < 2) timer.current = window.setTimeout(tick, 1500);
      else setPlaying(false);
    };
    timer.current = window.setTimeout(tick, 1500);
  };
  const send = (e: React.FormEvent) => {
    e.preventDefault();
    const v = draft.trim();
    if (!v || !open) return;
    setSent((s) => [...s, v]);
    setDraft('');
  };
  return (
    <div className="sf-demo" data-open={open ? 'yes' : 'no'}>
      <p className="sf-demo-title">{t('sf-chat-title', { defaultValue: 'The chat that closes itself' })}</p>
      <ol className="sf-bar" aria-label={t('sf-bar-label', { defaultValue: 'Trip progress' })}>
        {stops.map((s, i) => (
          <li key={s} data-done={i <= stage ? 'yes' : 'no'} data-now={i === stage ? 'yes' : 'no'} aria-current={i === stage ? 'step' : undefined}>
            <span className="sf-bar-dot" aria-hidden="true" />
            {s}
          </li>
        ))}
      </ol>
      <ul className="sf-thread" aria-live="polite">
        {lines.slice(0, Math.min(3, stage + 1)).map((l, i) => (
          <li key={i} data-from={l.from}>
            {l.text}
          </li>
        ))}
        {sent.map((s, i) => (
          <li key={`s${i}`} data-from="rider">
            {s}
          </li>
        ))}
      </ul>
      <form className="sf-compose" onSubmit={send}>
        {/* ui-handrolled-ok: a sign-language field (white rule on blue); the kit's rounded input is the wrong object here. */}
        <input
          className="sf-field"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          disabled={!open}
          aria-label={t('sf-chat-input', { defaultValue: 'Message to your driver' })}
          placeholder={open ? t('sf-chat-placeholder', { defaultValue: 'Write to your driver' }) : undefined}
        />
        <button type="submit" className="sf-btn sf-btn-live" disabled={!open}>
          {t('sf-chat-send', { defaultValue: 'Send' })}
        </button>
      </form>
      <p className="sf-closed" role="status" data-shown={open ? 'no' : 'yes'}>
        {open
          ? ''
          : blocked
            ? t('sf-chat-closed-block', { defaultValue: '✕ Chat closed: you blocked this driver.' })
            : t('sf-chat-closed-trip', { defaultValue: '✕ Chat closed: the trip ended.' })}
      </p>
      <div className="sf-controls">
        <button type="button" className="sf-btn" onClick={play} disabled={playing}>
          {t('sf-play', { defaultValue: 'Play the trip' })}
        </button>
        <button type="button" className="sf-btn" onClick={() => setStage((s) => Math.min(2, s + 1))} disabled={playing || stage >= 2}>
          {t('sf-step', { defaultValue: 'Step' })}
        </button>
        <button
          type="button"
          className="sf-btn"
          role="switch"
          aria-checked={blocked}
          onClick={() => setBlocked((b) => !b)}
        >
          <span className="sf-tick" aria-hidden="true">
            {blocked ? '■' : '□'}
          </span>
          {t('sf-block', { defaultValue: 'Block this driver' })}
        </button>
        <button
          type="button"
          className="sf-btn"
          onClick={() => {
            setStage(1);
            setBlocked(false);
            setSent([]);
          }}
        >
          {t('sf-reset', { defaultValue: 'Reset' })}
        </button>
      </div>
    </div>
  );
}

/** The report window: 30 ticks round a dial, filled by the days since the trip; open to day 30, shut from day 31. */
function ReportDial() {
  const { t } = useTranslation('c-rmh-cars');
  const fmt = useLocaleFormat();
  const total = RIDE_REPORT_WINDOW_DAYS;
  const [day, setDay] = useState(12);
  const open = day <= total;
  const r2 = (n: number) => Math.round(n * 100) / 100;
  const ticks = Array.from({ length: total }, (_, i) => {
    const a = (i / total) * Math.PI * 2 - Math.PI / 2;
    return { i, x1: r2(Math.cos(a) * 46), y1: r2(Math.sin(a) * 46), x2: r2(Math.cos(a) * 58), y2: r2(Math.sin(a) * 58) };
  });
  return (
    <div className="sf-demo sf-dial" data-open={open ? 'yes' : 'no'}>
      <p className="sf-demo-title">{t('sf-dial-title', { defaultValue: 'The report window' })}</p>
      <svg viewBox="-66 -66 132 132" className="sf-dial-svg" aria-hidden="true" focusable="false">
        {ticks.map((k) => (
          <line key={k.i} x1={k.x1} y1={k.y1} x2={k.x2} y2={k.y2} data-on={k.i < Math.min(day, total) ? 'yes' : 'no'} />
        ))}
        <text x="0" y="12" textAnchor="middle" className="sf-dial-day">
          {fmt.number(Math.min(day, 99))}
        </text>
      </svg>
      <label className="sf-dial-label" htmlFor="sf-day">
        {t('sf-dial-days', { defaultValue: 'Days since the trip' })}
      </label>
      {/* ui-handrolled-ok: a native range, drawn as a sign-language scale; the kit slider is rounded. */}
      <input id="sf-day" className="sf-range" type="range" min={0} max={40} step={1} value={day} onChange={(e) => setDay(Number(e.target.value))} />
      <p className="sf-dial-state" role="status">
        <span aria-hidden="true">{open ? '✓' : '✕'}</span>{' '}
        {open
          ? t('sf-dial-open', { defaultValue: 'Report open: {{left}} days left.', left: fmt.number(total - day) })
          : t('sf-dial-shut', { defaultValue: 'Window closed: the {{days}} days are over.', days: fmt.number(total) })}
      </p>
    </div>
  );
}

/** The gantry the board hangs from: two posts, a truss with its diagonals, three lamps. Drawn in CSS, hidden from readers. */
function Gantry({ verge = false }: { verge?: boolean }) {
  return (
    <div className="sf-gantry" data-verge={verge ? 'yes' : 'no'} aria-hidden="true">
      <span className="sf-post sf-post-a" />
      <span className="sf-post sf-post-b" />
      {verge ? null : <span className="sf-truss" />}
      {verge ? null : (
        <span className="sf-lamps">
          <i />
          <i />
          <i />
        </span>
      )}
    </div>
  );
}

export function SafetyPage() {
  const { t } = useTranslation('c-rmh-cars');
  const fmt = useLocaleFormat();
  const scene = useRef<HTMLDivElement>(null);
  useGantry(scene);
  const stages = [
    {
      id: 'before',
      kicker: t('safety-before-kicker', { defaultValue: 'Before the trip' }),
      title: t('safety-before-title', { defaultValue: 'Every driver is reviewed' }),
      items: [
        t('safety-before-1', {
          defaultValue: 'A driver applies with their car’s make, model, year, colour, plate and seats, the class it fits, and their driver’s licence number.',
        }),
        t('safety-before-2', {
          defaultValue: 'An RMH reviewer approves or rejects each application by hand. A rejected driver is told why and can correct the details and apply again.',
        }),
        t('safety-before-3', {
          defaultValue: 'The licence number is shown to reviewers and to no one else. Riders see the driver’s name, car, colour and plate.',
        }),
      ],
    },
    {
      id: 'during',
      kicker: t('safety-during-kicker', { defaultValue: 'During the trip' }),
      title: t('safety-during-title', { defaultValue: 'You can see who is coming' }),
      items: [
        t('safety-during-1', {
          defaultValue: 'Once a driver accepts, the rider sees the car, the plate and the driver’s position on the map. The driver’s phone shares its position about every eight seconds, and only while a trip is live.',
        }),
        t('safety-during-2', {
          defaultValue: 'Rider and driver can message each other while the trip is accepted or under way. Before that and after it, the chat is off.',
        }),
        t('safety-during-3', {
          defaultValue: 'Either party can cancel, and the trip panel keeps a report button on every trip that had a driver.',
        }),
      ],
    },
    {
      id: 'after',
      kicker: t('safety-after-kicker', { defaultValue: 'After the trip' }),
      title: t('safety-after-title', { defaultValue: 'Reports, ratings and blocks' }),
      items: [
        t('safety-after-1', {
          defaultValue: 'Any trip that a driver accepted can be reported by its rider or its driver for {{days}} days after it ended or was cancelled.',
          days: fmt.number(RIDE_REPORT_WINDOW_DAYS),
        }),
        t('safety-after-2', {
          defaultValue: 'A moderator reading a report sees the trip’s times, the names of its pickup and drop-off, the two people involved and the trip’s chat. Never coordinates, never a saved place.',
        }),
        t('safety-after-3', {
          defaultValue: 'Rider and driver rate each other from one to five stars. A block works in both directions: a blocked rider’s requests never appear in that driver’s list, and any chat between them closes.',
        }),
      ],
    },
  ];

  return (
    <div className="rmhc-pg sf-page" data-pg="safety">
      <div ref={scene} className="sf-scene">
        <div className="sf-stage">
          <div className="sf-sky" aria-hidden="true" />
          <div className="sf-ground" aria-hidden="true" />
          <header className="sf-head rmhc-head">
            <p className="rmhc-head-kicker">{t('safety-kicker', { defaultValue: 'Safety' })}</p>
            <h1 className="rmhc-head-title">{t('safety-title', { defaultValue: 'Safe conduct' })}</h1>
            <p className="sf-line">
              {t('safety-line', {
                defaultValue: 'A coach used to travel under a letter of safe conduct. Ours is a set of rules built into the rideshare itself, before, during and after every trip.',
              })}
            </p>
            <p className="sf-hint" aria-hidden="true">
              {t('safety-sign-count', { defaultValue: '{{n}} signs on the road', n: stages.length })}
            </p>
          </header>
          <div className="sf-world">
            {stages.map((s, i) => (
              <div key={s.id} className="sf-bay" data-stop={i + 1} style={{ ['--n' as string]: i + 1 }}>
                <section className="sf-sign" aria-labelledby={`sf-${s.id}-h`}>
                  <Gantry />
                  <div className="sf-sign-main">
                    <p className="sf-route">
                      <span className="sf-box" aria-hidden="true">
                        {fmt.number(i + 1)}
                      </span>
                      <span className="sf-tab">{s.kicker}</span>
                    </p>
                    <h2 className="sf-h2" id={`sf-${s.id}-h`}>
                      {s.title}
                    </h2>
                    <ul className="sf-list">
                      {s.items.map((item, k) => (
                        <li key={k}>{item}</li>
                      ))}
                    </ul>
                  </div>
                  <div className="sf-sign-side">
                    {s.id === 'during' ? <ChatDemo /> : s.id === 'after' ? <ReportDial /> : <Arrow />}
                  </div>
                </section>
              </div>
            ))}
            <div className="sf-bay" data-stop={4} data-verge="yes" style={{ ['--n' as string]: 4 }}>
              <section className="sf-sign sf-verge" aria-labelledby="sf-places-h">
                <Gantry verge />
                <div className="sf-sign-main">
                  <p className="sf-route">
                    <span className="sf-box" aria-hidden="true">
                      {fmt.number(4)}
                    </span>
                    <span className="sf-tab">{t('safety-places-kicker', { defaultValue: 'Your places' })}</span>
                  </p>
                  <h2 className="sf-h2" id="sf-places-h">
                    {t('safety-places-title', { defaultValue: 'Saved places stay yours' })}
                  </h2>
                  <p className="sf-lede">
                    {t('safety-places-lede', {
                      defaultValue: 'Home, work and the rest of your saved places are visible only to you. A trip records the names of its pickup and drop-off, and that is what a driver and, if it is reported, a moderator will read.',
                    })}
                  </p>
                </div>
                <div className="sf-sign-side">
                  <Arrow bent />
                </div>
              </section>
            </div>
          </div>
        </div>
      </div>

      <footer className="sf-close">
        <p className="sf-close-line">{t('safety-closing', { defaultValue: 'Ride under safe conduct.' })}</p>
        <div className="sf-actions">
          <Cta to="/rmh-cars/ride">{t('cta-ride', { defaultValue: 'Request a ride' })}</Cta>
          <Cta to="/rmh-cars/drive" variant="line">
            {t('cta-drive', { defaultValue: 'Drive with us' })}
          </Cta>
        </div>
      </footer>
    </div>
  );
}
