/** Read a User-Agent string. Order matters: Edge and Opera also say Chrome, and Chrome also says Safari. */

export type DeviceType = 'desktop' | 'mobile' | 'tablet' | 'bot' | 'tv' | 'console';

export interface UserAgentInfo {
  browser: string | null;
  browserVersion: string | null;
  engine: string | null;
  os: string | null;
  osVersion: string | null;
  device: DeviceType;
}

const BROWSERS: [string, RegExp][] = [
  ['Edge', /\b(?:Edg|EdgA|EdgiOS|Edge)\/([\d.]+)/],
  ['Opera', /\b(?:OPR|Opera)\/([\d.]+)/],
  ['Samsung Internet', /\bSamsungBrowser\/([\d.]+)/],
  ['Firefox', /\b(?:Firefox|FxiOS)\/([\d.]+)/],
  ['Chrome', /\b(?:Chrome|CriOS)\/([\d.]+)/],
  ['Safari', /\bVersion\/([\d.]+).*Safari\//],
  ['Internet Explorer', /\b(?:MSIE |rv:)([\d.]+)(?=.*Trident|\))/],
];

const WINDOWS: Record<string, string> = { '10.0': '10 or 11', '6.3': '8.1', '6.2': '8', '6.1': '7', '6.0': 'Vista', '5.1': 'XP' };

export function parseUserAgent(ua: string): UserAgentInfo {
  const info: UserAgentInfo = { browser: null, browserVersion: null, engine: null, os: null, osVersion: null, device: 'desktop' };
  if (!ua.trim()) return info;

  for (const [name, re] of BROWSERS) {
    const m = re.exec(ua);
    if (m && (name !== 'Internet Explorer' || /Trident|MSIE/.test(ua))) {
      info.browser = name;
      info.browserVersion = m[1] ?? null;
      break;
    }
  }

  if (/Trident\//.test(ua)) info.engine = 'Trident';
  else if (/Firefox\/|FxiOS\//.test(ua) && /Gecko\//.test(ua) && !/like Gecko\)? (?:Chrome|Version)/.test(ua)) info.engine = 'Gecko';
  else if (/Chrome\/|CriOS\/|Edg\/|OPR\//.test(ua) && !/(iPhone|iPad|iPod)/.test(ua)) info.engine = 'Blink';
  else if (/AppleWebKit\//.test(ua)) info.engine = 'WebKit';

  let m: RegExpExecArray | null;
  if ((m = /Windows NT ([\d.]+)/.exec(ua))) {
    info.os = 'Windows';
    info.osVersion = WINDOWS[m[1] as string] ?? (m[1] ?? null);
  } else if ((m = /(?:iPhone|CPU) OS ([\d_]+)/.exec(ua)) || (m = /iPad.*OS ([\d_]+)/.exec(ua))) {
    info.os = /iPad/.test(ua) ? 'iPadOS' : 'iOS';
    info.osVersion = (m[1] as string).replace(/_/g, '.');
  } else if ((m = /Android ([\d.]+)/.exec(ua))) {
    info.os = 'Android';
    info.osVersion = m[1] ?? null;
  } else if ((m = /Mac OS X ([\d_.]+)/.exec(ua))) {
    info.os = 'macOS';
    info.osVersion = (m[1] as string).replace(/_/g, '.');
  } else if (/CrOS/.test(ua)) info.os = 'ChromeOS';
  else if (/Linux|X11/.test(ua)) info.os = 'Linux';

  if (/bot|crawler|spider|slurp|bingpreview|facebookexternalhit|headless/i.test(ua)) info.device = 'bot';
  else if (/PlayStation|Xbox|Nintendo/i.test(ua)) info.device = 'console';
  else if (/SmartTV|Tizen|WebOS|Roku|AppleTV|HbbTV/i.test(ua)) info.device = 'tv';
  else if (/iPad|Tablet|PlayBook|Silk/i.test(ua) || (/Android/.test(ua) && !/Mobile/.test(ua))) info.device = 'tablet';
  else if (/Mobi|iPhone|iPod|Android/.test(ua)) info.device = 'mobile';
  return info;
}
