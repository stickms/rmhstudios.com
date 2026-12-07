/**
 * Safety on the road, as three motorway signs over the lane, driven under in the order of a trip: before, during,
 * after, with a verge for the places a rider keeps. Written from what the rideshare's code does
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
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Slider } from '@/components/ui/slider';
import { Switch } from '@/components/ui/switch';
import { Cta } from './shared';

/** Wide and tall enough to pin, motion allowed. Otherwise the signs are stacked. */
export const GANTRY_QUERY = '(min-width: 1000px) and (min-height: 720px) and (prefers-reduced-motion: no-preference)';
const STOPS = 4;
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
      on = mq.matches;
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
  }, [root]);
}

/** A white direction arrow, as on a gantry: ahead, or ahead-left for the verge. */
function Arrow({ bent = false }: { bent?: boolean }) {
  return (
    <svg className="sf-arrow" viewBox="0 0 80 120" aria-hidden="true" focusable="false">
      {bent ? (
        <path d="M52 118V62Q52 44 34 44H30V62L6 36L30 10V28H34Q80 28 80 62V118Z" />
      ) : (
        <path d="M30 118V50H8L40 4L72 50H50V118Z" />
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
          <li key={s} data-done={i <= stage ? 'yes' : 'no'} aria-current={i === stage ? 'step' : undefined}>
            <span className="sf-bar-dot" aria-hidden="true">
              {i <= stage ? '●' : '○'}
            </span>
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
        <Input
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          disabled={!open}
          aria-label={t('sf-chat-input', { defaultValue: 'Message to your driver' })}
          placeholder={open ? t('sf-chat-placeholder', { defaultValue: 'Write to your driver' }) : undefined}
        />
        <Button type="submit" disabled={!open} variant="primary">
          {t('sf-chat-send', { defaultValue: 'Send' })}
        </Button>
      </form>
      <p className="sf-closed" role="status">
        {open
          ? ''
          : blocked
            ? t('sf-chat-closed-block', { defaultValue: '✕ Chat closed: you blocked this driver.' })
            : t('sf-chat-closed-trip', { defaultValue: '✕ Chat closed: the trip ended.' })}
      </p>
      <div className="sf-controls">
        <Button variant="default" onClick={play} disabled={playing}>
          {t('sf-play', { defaultValue: 'Play the trip' })}
        </Button>
        <Button variant="default" onClick={() => setStage((s) => Math.min(2, s + 1))} disabled={playing || stage >= 2}>
          {t('sf-step', { defaultValue: 'Step' })}
        </Button>
        <label className="sf-block">
          <Switch checked={blocked} onCheckedChange={setBlocked} aria-label={t('sf-block', { defaultValue: 'Block this driver' })} />
          <span>{t('sf-block', { defaultValue: 'Block this driver' })}</span>
        </label>
        <Button variant="ghost" onClick={() => { setStage(1); setBlocked(false); setSent([]); }}>
          {t('sf-reset', { defaultValue: 'Reset' })}
        </Button>
      </div>
    </div>
  );
}

/** The report window: 30 ticks round a dial, filled by the days since the trip; open to day 30, shut from day 31. */
function ReportDial() {
  const { t } = useTranslation('c-rmh-cars');
  const total = RIDE_REPORT_WINDOW_DAYS;
  const [day, setDay] = useState(12);
  const open = day <= total;
  const ticks = Array.from({ length: total }, (_, i) => {
    const a = (i / total) * Math.PI * 2 - Math.PI / 2;
    return { i, x1: Math.round(Math.cos(a) * 46 * 100) / 100, y1: Math.round(Math.sin(a) * 46 * 100) / 100, x2: Math.round(Math.cos(a) * 58 * 100) / 100, y2: Math.round(Math.sin(a) * 58 * 100) / 100 };
  });
  return (
    <div className="sf-demo sf-dial" data-open={open ? 'yes' : 'no'}>
      <p className="sf-demo-title">{t('sf-dial-title', { defaultValue: 'The report window' })}</p>
      <svg viewBox="-66 -66 132 132" className="sf-dial-svg" aria-hidden="true" focusable="false">
        {ticks.map((k) => (
          <line key={k.i} x1={k.x1} y1={k.y1} x2={k.x2} y2={k.y2} data-on={k.i < Math.min(day, total) ? 'yes' : 'no'} />
        ))}
        <text x="0" y="6" textAnchor="middle" className="sf-dial-day">
          {Math.min(day, 99)}
        </text>
      </svg>
      <label className="sf-dial-label" htmlFor="sf-day">
        {t('sf-dial-days', { defaultValue: 'Days since the trip' })}
      </label>
      <Slider id="sf-day" min={0} max={40} step={1} value={[day]} onValueChange={(v) => setDay(v[0] ?? day)} aria-label={t('sf-dial-days', { defaultValue: 'Days since the trip' })} />
      <p className="sf-dial-state" role="status">
        <span aria-hidden="true">{open ? '✓' : '✕'}</span>{' '}
        {open
          ? t('sf-dial-open', { defaultValue: 'Report open: {{left}} days left.', left: total - day })
          : t('sf-dial-shut', { defaultValue: 'Window closed: the {{days}} days are over.', days: total })}
      </p>
    </div>
  );
}

export function SafetyPage() {
  const { t } = useTranslation('c-rmh-cars');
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
          days: RIDE_REPORT_WINDOW_DAYS,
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
      <header className="sf-head">
        <p className="sf-kicker">{t('safety-kicker', { defaultValue: 'Safety' })}</p>
        <h1 className="sf-title">{t('safety-title', { defaultValue: 'Safe conduct' })}</h1>
        <p className="sf-line">
          {t('safety-line', {
            defaultValue: 'A coach used to travel under a letter of safe conduct. Ours is a set of rules built into the rideshare itself, before, during and after every trip.',
          })}
        </p>
      </header>

      <div ref={scene} className="sf-scene">
        <div className="sf-stage">
          <div className="sf-road" aria-hidden="true" />
          <div className="sf-signs">
            {stages.map((s, i) => (
              <section key={s.id} className="sf-sign" data-stop={i} style={{ ['--i' as string]: i }} aria-labelledby={`sf-${s.id}-h`}>
                <div className="sf-sign-main">
                  <p className="sf-tab">{s.kicker}</p>
                  <h2 className="sf-h2" id={`sf-${s.id}-h`}>
                    {s.title}
                  </h2>
                  <ol className="sf-list">
                    {s.items.map((item, k) => (
                      <li key={k}>{item}</li>
                    ))}
                  </ol>
                </div>
                <div className="sf-sign-side">
                  {s.id === 'during' ? <ChatDemo /> : s.id === 'after' ? <ReportDial /> : <Arrow />}
                </div>
              </section>
            ))}
            <section className="sf-sign sf-verge" data-stop={3} style={{ ['--i' as string]: 3 }} aria-labelledby="sf-places-h">
              <div className="sf-sign-main">
                <p className="sf-tab">{t('safety-places-kicker', { defaultValue: 'Your places' })}</p>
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
