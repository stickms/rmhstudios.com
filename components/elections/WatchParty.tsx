import { useMemo, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ExternalLink } from 'lucide-react';
import { parseEmbed } from '@/lib/elections/streams';
import { useLiveStreams } from './useLiveStreams';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

const MAX_PREVIEWS = 6;

/**
 * The monitor wall: one program monitor and a row of preview monitors, one per featured stream (configured server-side)
 * plus whatever YouTube or Twitch link you paste. The program monitor is the one "on air" (an orange tally and the word
 * ON AIR in its lower third); every other shows STBY, and choosing one cuts to it at once, like a vision mixer.
 * The player loads only after a cut: no third-party requests and no autoplay until you ask, the preview monitors are
 * slates, not players, and the iframe URL is built from the parsed id, never from the pasted text.
 */
export function WatchParty() {
  const { t } = useTranslation('c-elections');
  const [url, setUrl] = useState('');
  const [active, setActive] = useState<{ url: string; label: string } | null>(null);
  const [bad, setBad] = useState(false);

  const streams = useLiveStreams();
  const arrival = useArrival(streams.length > 0);

  const embed = useMemo(() => (active ? parseEmbed(active.url) : null), [active]);
  const src = embed && typeof location !== 'undefined' ? embed.src(location.hostname) : null;
  const label = active?.label ?? embed?.label ?? '';
  const previews = streams.filter((s) => s.url !== active?.url).slice(0, MAX_PREVIEWS);

  const cut = (s: { url: string; label: string }) => {
    setBad(false);
    setActive(s);
  };
  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (parseEmbed(url.trim())) cut({ url: url.trim(), label: t('watch.custom', { defaultValue: 'Your stream' }) });
    else setBad(true);
  };

  return (
    <div className="wt">
      <div className="wt-mon wt-mon--program" data-air={src ? '' : undefined}>
        <div className="wt-screen">
          {src && embed ? (
            <iframe
              title={t('watch.frame', { defaultValue: 'Live stream: {{label}}', label })}
              src={src}
              allow="autoplay; fullscreen; picture-in-picture"
              allowFullScreen
              referrerPolicy="strict-origin-when-cross-origin"
              sandbox="allow-scripts allow-same-origin allow-presentation allow-popups"
            />
          ) : (
            <p className="wt-slate">
              {streams.length
                ? t('watch.idle', {
                    defaultValue: 'Pick a stream or paste a YouTube or Twitch link. Nothing loads until you do.',
                  })
                : t('watch.none', {
                    defaultValue:
                      'No newsroom is live right now — we check every few minutes. Paste a YouTube or Twitch link to watch anything else.',
                  })}
            </p>
          )}
        </div>
        <div className="wt-lower">
          <span className="wt-tally" aria-hidden />
          <b>{src ? t('watch.onAir', { defaultValue: 'On air' }) : t('watch.standby', { defaultValue: 'Standby' })}</b>
          <span className="wt-lower__name" title={src ? label : undefined}>
            {src ? label : t('watch.noSource', { defaultValue: 'No source' })}
          </span>
          {embed ? (
            <a className="wt-open" href={embed.watchUrl} target="_blank" rel="noopener noreferrer">
              <ExternalLink size={14} aria-hidden />
              {t('watch.open', { defaultValue: 'Open on {{site}}', site: embed.label })}
            </a>
          ) : null}
        </div>
      </div>

      <ul className={cn('wt-previews', arrival)} aria-label={t('watch.live', { defaultValue: 'Live now' })}>
        {previews.map((s, i) => (
          <li key={s.url} className="wt-mon">
            <button type="button" className="wt-screen wt-cue" onClick={() => cut(s)}>
              <span className="wt-cam" aria-hidden>
                CAM {i + 2}
              </span>
              <span className="wt-cue__name">{s.label}</span>
              <span className="wt-cue__go">{t('watch.cut', { defaultValue: 'Cut to this' })}</span>
              <span className="el-sr">{t('watch.cutTo', { defaultValue: 'Cut to {{label}}', label: s.label })}</span>
            </button>
            <div className="wt-lower">
              <span className="wt-tally" aria-hidden />
              <b>{t('watch.standby', { defaultValue: 'Standby' })}</b>
              <span className="wt-lower__name" title={s.label}>
                {s.label}
              </span>
              {s.auto ? <span className="wt-live">{t('watch.liveTag', { defaultValue: 'Live' })}</span> : null}
            </div>
          </li>
        ))}
        <li className="wt-mon wt-mon--add">
          <form onSubmit={submit} className="wt-screen wt-add">
            <label htmlFor="el-stream-url">{t('watch.label', { defaultValue: 'Stream link' })}</label>
            <input
              id="el-stream-url"
              inputMode="url"
              placeholder={t('watch.ph', { defaultValue: 'youtube.com/watch?v=… or twitch.tv/…' })}
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              aria-invalid={bad}
              aria-describedby={bad ? 'el-stream-bad' : undefined}
            />
            <button type="submit" disabled={!url.trim()}>
              {t('watch.go', { defaultValue: 'Watch' })}
            </button>
            {bad ? (
              <p id="el-stream-bad" role="alert">
                {t('watch.bad', { defaultValue: 'That is not a YouTube or Twitch link we can embed.' })}
              </p>
            ) : null}
          </form>
          <div className="wt-lower">
            <span className="wt-tally" aria-hidden />
            <b>{t('watch.standby', { defaultValue: 'Standby' })}</b>
            <span className="wt-lower__name">{t('watch.addSource', { defaultValue: 'Add a source' })}</span>
          </div>
        </li>
      </ul>

      <p className="wt-together">
        <Link to="/rmhtube">{t('watch.together-v2', { defaultValue: 'Watch together on RMH Tube' })}</Link>
      </p>
    </div>
  );
}
