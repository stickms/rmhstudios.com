/**
 * What may not be kept of a game's report, taken out again on the server: whatever the game already removed, a user
 * folder's name, an e-mail address and a network address never reach the database.
 */
import { isIPv6 } from 'node:net';
import type { GameReport } from './schema';

/**
 * `C:\Users\NAME`, `/home/NAME`, `/Users/NAME`, also with doubled or forward slashes. A name may hold spaces, so what
 * follows it up to the next separator goes with it. A game's own `res://` and `user://` paths are left alone.
 */
const USER_FOLDER =
  /(?<!(?:res|user):(?:\/[^\s"':]*)?)([\\/]+(?:users|home)[\\/]+)[^\\/"'<>|:\r\n]+/gi;
const EMAIL = /[^\s@<>"'()\\/]+@[^\s@<>"'()\\/]+\.[^\s@<>"'()\\/]+/g;
const OCTET = String.raw`(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)`;
/** Four numbers up to 255 and no more: `31.0.15.3623` is a driver and stays. */
const IPV4 = new RegExp(String.raw`(?<![\d.])(?:${OCTET}\.){3}${OCTET}(?!\d|\.\d)`, 'g');
const MAC = /(?<![\w:-])(?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}(?![\w:-])/gi;
/** Anything with two colons or more; `isIPv6` decides. */
const COLONED = /[\w.%]*:[\w.%]*:[\w:.%]*/g;

function scrubIpv6(token: string): string {
  // A label before a single colon (`addr:2001:db8::1`) is not part of the address. `std::fs` has no single colon.
  for (let start = 0; start < token.length; start++) {
    const labelled = token[start - 1] === ':' && token[start - 2] !== ':' && token[start] !== ':';
    if (start > 0 && !labelled) continue;
    const address = token.slice(start).replace(/(?<!:):$|\.+$/, '');
    if (/[0-9a-f]/i.test(address) && isIPv6(address)) {
      return `${token.slice(0, start)}[ip]${token.slice(start + address.length)}`;
    }
  }
  return token;
}

/** Text made safe to keep. Control characters and halves of a pair are removed too: Postgres keeps neither. */
export function scrubGameText(text: string): string {
  return (
    text
      .toWellFormed()
      // eslint-disable-next-line no-control-regex
      .replace(/[\u0000-\u0008\u000b-\u001f\u007f]/g, '')
      .replace(USER_FOLDER, '$1*')
      .replace(EMAIL, '[email]')
      .replace(MAC, '[mac]')
      .replace(COLONED, scrubIpv6)
      .replace(IPV4, '[ip]')
  );
}

/** A value that is only a version number (`8.17.13.33`) would read as an address; in the driver's field it is one. */
const VERSION_ONLY = /^\s*\d+(?:\.\d+){1,3}\s*$/;

/** The report as it may be stored: every free text scrubbed and held to the length the contract gave it. */
export function scrubGameReport(report: GameReport): GameReport {
  const clean = (text: string, max: number) => scrubGameText(text).slice(0, max).toWellFormed();
  return {
    version: report.version,
    commit: report.commit,
    os: clean(report.os, 80),
    processor: clean(report.processor, 80),
    graphics: clean(report.graphics, 120),
    driver: VERSION_ONLY.test(report.driver) ? report.driver : clean(report.driver, 80),
    preset: clean(report.preset, 20),
    kind: report.kind,
    seconds: report.seconds,
    errors: report.errors.map((error) => ({
      text: clean(error.text, 300),
      at: error.at.map((frame) => clean(frame, 200)),
    })),
  };
}
