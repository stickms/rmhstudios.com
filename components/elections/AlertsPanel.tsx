import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Bell, BellOff } from 'lucide-react';
import type { ElectionEvent } from '@/lib/elections/events';
import {
  DEFAULT_ALERTS,
  alertTitle,
  parseAlertPrefs,
  shouldAlert,
  toggleState,
  type AlertPrefs,
} from '@/lib/elections/alerts';
import { STATE_CODES, stateName } from '@/lib/elections/states';
import { getAudioContext, requestScreenWakeLock } from '@/lib/shared/platform';
import { Switch } from '@/components/ui/switch';
import { Tabs } from '@/components/ui/tabs';

const KEY = 'rmh-elections-alerts';

type Perm = 'unsupported' | 'default' | 'granted' | 'denied';
const readPerm = (): Perm => (typeof Notification === 'undefined' ? 'unsupported' : (Notification.permission as Perm));

/** Alert choices, kept in this browser. */
export function useAlertPrefs(): [AlertPrefs, (next: AlertPrefs) => void] {
  const [prefs, setPrefs] = useState<AlertPrefs>(DEFAULT_ALERTS);
  useEffect(() => {
    try {
      setPrefs(parseAlertPrefs(localStorage.getItem(KEY)));
    } catch {
      /* private mode: defaults for this visit */
    }
  }, []);
  const set = (next: AlertPrefs) => {
    setPrefs(next);
    try {
      localStorage.setItem(KEY, JSON.stringify(next));
    } catch {
      /* ignore */
    }
  };
  return [prefs, set];
}

/** A short two-note chime through the shared audio context. Silent if audio is unavailable or not yet unlocked. */
function chime() {
  const ctx = getAudioContext();
  if (!ctx) return;
  try {
    void ctx.resume();
    const t0 = ctx.currentTime;
    [660, 880].forEach((hz, i) => {
      const o = ctx.createOscillator();
      const g = ctx.createGain();
      o.type = 'sine';
      o.frequency.value = hz;
      g.gain.setValueAtTime(0.0001, t0 + i * 0.14);
      g.gain.exponentialRampToValueAtTime(0.12, t0 + i * 0.14 + 0.02);
      g.gain.exponentialRampToValueAtTime(0.0001, t0 + i * 0.14 + 0.22);
      o.connect(g).connect(ctx.destination);
      o.start(t0 + i * 0.14);
      o.stop(t0 + i * 0.14 + 0.25);
    });
  } catch {
    /* ignore */
  }
}

/** Raise a browser notification and/or chime for each live event the viewer asked about (once per event). */
export function useElectionAlerts(events: ElectionEvent[], prefs: AlertPrefs): void {
  const seen = useRef(new Set<string>());
  useEffect(() => {
    for (const ev of events) {
      // Only events that arrived live: opening the page mid-night must not replay the evening.
      if (!ev.fresh || seen.current.has(ev.id)) continue;
      seen.current.add(ev.id);
      if (!shouldAlert(ev, prefs)) continue;
      if (prefs.sound) chime();
      if (readPerm() !== 'granted') continue;
      try {
        new Notification(alertTitle(ev), { body: ev.text, tag: ev.id });
      } catch {
        /* some mobile browsers only allow notifications from a service worker */
      }
    }
  }, [events, prefs]);
}

type Mode = 'major' | 'calls' | 'none';
const modeOf = (p: AlertPrefs): Mode => (p.calls ? 'calls' : p.major ? 'major' : 'none');

/**
 * The teleprinter's control panel: a mode selector (shared Tabs), switches (shared Switch) and the states you follow.
 * Every control is 44px and 13px or larger. The browser-permission message states what the setting does and what to do.
 */
export function AlertsPanel({ prefs, onChange }: { prefs: AlertPrefs; onChange: (p: AlertPrefs) => void }) {
  const { t } = useTranslation('c-elections');
  const [perm, setPerm] = useState<Perm>('default');
  const [awake, setAwake] = useState(false);
  useEffect(() => setPerm(readPerm()), []);
  // Keep the screen on while the viewer asks for it (election night is long); released on toggle or leaving.
  useEffect(() => {
    if (!awake) return;
    return requestScreenWakeLock();
  }, [awake]);

  const enable = async () => {
    if (typeof Notification === 'undefined') return;
    setPerm((await Notification.requestPermission()) as Perm);
  };
  const setMode = (m: string) =>
    onChange({ ...prefs, major: m !== 'none', calls: m === 'calls' });

  return (
    <section className="nw-panel" aria-labelledby="nw-panel-h">
      <header className="nw-panel__head">
        <span className="nw-cap" aria-hidden>
          {perm === 'granted' ? <Bell size={16} aria-hidden /> : <BellOff size={16} aria-hidden />}
        </span>
        <h2 id="nw-panel-h">{t('alerts.title', { defaultValue: 'Alerts' })}</h2>
      </header>
      {perm === 'unsupported' ? (
        <p className="nw-panel__note">
          {t('alerts.unsupported', { defaultValue: 'This browser can’t show notifications. On iPhone, add this page to your Home Screen first.' })}
        </p>
      ) : perm === 'denied' ? (
        <p className="nw-panel__note" role="status">
          {t('alerts.denied', { defaultValue: 'Notifications are blocked for this site. Allow them in your browser settings, then reload.' })}
        </p>
      ) : perm !== 'granted' ? (
        <>
          <p className="nw-panel__note">
            {t('alerts.lede', { defaultValue: 'Get a notification when something big happens — while this page is open.' })}
          </p>
          <button type="button" className="nw-key" onClick={enable}>
            <Bell size={16} aria-hidden />
            {t('alerts.enable', { defaultValue: 'Turn on alerts' })}
          </button>
        </>
      ) : null}

      <div className="nw-field">
        <span id="nw-mode-l" className="nw-lab">
          {t('alerts.mode', { defaultValue: 'Alert me for' })}
        </span>
        <Tabs
          sheet={false}
          size="sm"
          className="nw-tabs"
          aria-label={t('alerts.what', { defaultValue: 'What to alert' })}
          value={modeOf(prefs)}
          onChange={setMode}
          tabs={[
            { id: 'major', label: t('alerts.major', { defaultValue: 'Big moments' }) },
            { id: 'calls', label: t('alerts.calls', { defaultValue: 'Every call' }) },
            { id: 'none', label: t('alerts.mine', { defaultValue: 'My states' }) },
          ]}
        />
      </div>

      <div className="nw-field">
        <label className="nw-lab" htmlFor="el-alert-state">
          {t('alerts.follow', { defaultValue: 'Follow a state' })}
        </label>
        <select
          id="el-alert-state"
          className="nw-select"
          value=""
          onChange={(e) => e.target.value && onChange({ ...prefs, states: toggleState(prefs.states, e.target.value) })}
        >
          <option value="">{t('alerts.pick', { defaultValue: 'Choose a state…' })}</option>
          {STATE_CODES.filter((c) => !prefs.states.includes(c)).map((c) => (
            <option key={c} value={c}>
              {stateName(c)}
            </option>
          ))}
        </select>
        {prefs.states.length ? (
          <ul className="nw-chips">
            {prefs.states.map((s) => (
              <li key={s}>
                <button
                  type="button"
                  className="nw-chip"
                  onClick={() => onChange({ ...prefs, states: toggleState(prefs.states, s) })}
                  aria-label={t('alerts.unfollow', { defaultValue: 'Stop following {{state}}', state: stateName(s) })}
                >
                  {s} <span aria-hidden>×</span>
                </button>
              </li>
            ))}
          </ul>
        ) : null}
      </div>

      <ul className="nw-switches" aria-label={t('alerts.extras', { defaultValue: 'Extras' })}>
        <li>
          <span id="nw-sw-sound">{t('alerts.sound', { defaultValue: 'Chime on alerts' })}</span>
          <span className="nw-state" aria-hidden>
            {prefs.sound ? t('alerts.on', { defaultValue: 'ON' }) : t('alerts.off', { defaultValue: 'OFF' })}
          </span>
          <Switch checked={prefs.sound} onCheckedChange={(v) => onChange({ ...prefs, sound: v })} aria-labelledby="nw-sw-sound" />
        </li>
        <li>
          <span id="nw-sw-awake">{t('alerts.awake', { defaultValue: 'Keep screen on' })}</span>
          <span className="nw-state" aria-hidden>
            {awake ? t('alerts.on', { defaultValue: 'ON' }) : t('alerts.off', { defaultValue: 'OFF' })}
          </span>
          <Switch checked={awake} onCheckedChange={setAwake} aria-labelledby="nw-sw-awake" />
        </li>
      </ul>
    </section>
  );
}
