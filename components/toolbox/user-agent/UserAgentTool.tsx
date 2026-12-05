import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { AreaField } from '@/components/toolbox/fields';
import { ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { parseUserAgent, type DeviceType } from '@/lib/toolbox/user-agent';

interface Environment {
  screen: string;
  viewport: string;
  pixelRatio: number;
  language: string;
  timeZone: string;
  touch: boolean;
  dark: boolean;
  reducedMotion: boolean;
  online: boolean;
  cores: number | null;
  cookies: boolean;
}

export function UserAgentTool() {
  const { t } = useTranslation('toolbox');
  const [text, setText] = useState('');
  const [env, setEnv] = useState<Environment | null>(null);
  // Everything about the visitor's own browser is only known after hydration.
  useEffect(() => {
    setText(navigator.userAgent);
    setEnv({
      screen: `${screen.width} × ${screen.height}`,
      viewport: `${window.innerWidth} × ${window.innerHeight}`,
      pixelRatio: window.devicePixelRatio,
      language: navigator.language,
      timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
      touch: navigator.maxTouchPoints > 0,
      dark: window.matchMedia('(prefers-color-scheme: dark)').matches,
      reducedMotion: window.matchMedia('(prefers-reduced-motion: reduce)').matches,
      online: navigator.onLine,
      cores: navigator.hardwareConcurrency || null,
      cookies: navigator.cookieEnabled,
    });
  }, []);

  const info = useMemo(() => parseUserAgent(text), [text]);
  const dash = '—';
  const yes = (v: boolean) => (v ? t('ua-yes', { defaultValue: 'Yes' }) : t('ua-no', { defaultValue: 'No' }));
  const device = (d: DeviceType): string => {
    switch (d) {
      case 'desktop':
        return t('ua-desktop', { defaultValue: 'Desktop' });
      case 'mobile':
        return t('ua-mobile', { defaultValue: 'Phone' });
      case 'tablet':
        return t('ua-tablet', { defaultValue: 'Tablet' });
      case 'bot':
        return t('ua-bot', { defaultValue: 'Bot or crawler' });
      case 'tv':
        return t('ua-tv', { defaultValue: 'TV' });
      case 'console':
        return t('ua-console', { defaultValue: 'Game console' });
    }
  };

  return (
    <ToolFrame slug="user-agent">
      <AreaField label={t('ua-input', { defaultValue: 'User-Agent string' })} value={text} onChange={setText} rows={4} />
      {text.trim() && (
        <ToolSection title={t('ua-parsed', { defaultValue: 'What it says' })}>
          <div>
            <ResultRow label={t('ua-browser', { defaultValue: 'Browser' })} mono={false} value={info.browser ? `${info.browser} ${info.browserVersion ?? ''}`.trim() : dash} />
            <ResultRow label={t('ua-engine', { defaultValue: 'Engine' })} mono={false} value={info.engine ?? dash} />
            <ResultRow label={t('ua-os', { defaultValue: 'System' })} mono={false} value={info.os ? `${info.os} ${info.osVersion ?? ''}`.trim() : dash} />
            <ResultRow label={t('ua-device', { defaultValue: 'Device' })} mono={false} value={device(info.device)} />
          </div>
        </ToolSection>
      )}
      {env && (
        <ToolSection title={t('ua-yours', { defaultValue: 'Your browser right now' })}>
          <div>
            <ResultRow label={t('ua-screen', { defaultValue: 'Screen' })} value={env.screen} />
            <ResultRow label={t('ua-viewport', { defaultValue: 'Window' })} value={env.viewport} />
            <ResultRow label={t('ua-dpr', { defaultValue: 'Pixel ratio' })} value={env.pixelRatio} />
            <ResultRow label={t('ua-language', { defaultValue: 'Language' })} value={env.language} />
            <ResultRow label={t('ua-timezone', { defaultValue: 'Time zone' })} value={env.timeZone} />
            <ResultRow label={t('ua-touch', { defaultValue: 'Touch screen' })} mono={false} value={yes(env.touch)} />
            <ResultRow label={t('ua-dark', { defaultValue: 'Prefers dark mode' })} mono={false} value={yes(env.dark)} />
            <ResultRow label={t('ua-motion', { defaultValue: 'Prefers reduced motion' })} mono={false} value={yes(env.reducedMotion)} />
            <ResultRow label={t('ua-cookies', { defaultValue: 'Cookies allowed' })} mono={false} value={yes(env.cookies)} />
            <ResultRow label={t('ua-online', { defaultValue: 'Online' })} mono={false} value={yes(env.online)} />
            {env.cores !== null && <ResultRow label={t('ua-cores', { defaultValue: 'Processor threads' })} value={env.cores} />}
          </div>
        </ToolSection>
      )}
    </ToolFrame>
  );
}
