/**
 * Counts a refusal by API, reason code and game version (`refusals.ts`). No person, world, address or token.
 *
 * An API's `refuse` tags its answer and `defineHandler`, which has the request, counts what is tagged. The answer is
 * not touched, and nothing here can throw into it.
 */

import { recordCounter } from './process-metrics';
import { gameVersion, REFUSAL_PREFIX } from './refusals';

/** The User-Agent is anybody's to write, and a process has 200 counters for everything. */
const MAX_VERSIONS = 5;
export const MAX_REFUSAL_NAMES = 120;

const tags = new WeakMap<Response, { api: string; code: string }>();
const versions = new Set<string>();
const names = new Set<string>();

export function tagRefusal(answer: Response, api: string, code: string): Response {
  tags.set(answer, { api, code });
  return answer;
}

/** A numbered version takes one of the few places, the first that came. */
function bounded(version: string): string {
  if (!/^\d/.test(version) || versions.has(version)) return version;
  if (versions.size >= MAX_VERSIONS) return 'other';
  versions.add(version);
  return version;
}

export function countRefusal(request: Request, answer: Response): void {
  try {
    const tag = tags.get(answer);
    if (!tag) return;
    let name = `${REFUSAL_PREFIX}${tag.api}|${tag.code}|${bounded(gameVersion(request.headers.get('user-agent')))}`;
    if (!names.has(name)) {
      if (names.size >= MAX_REFUSAL_NAMES) name = `${REFUSAL_PREFIX}other|other|other`;
      else names.add(name);
    }
    recordCounter(name);
  } catch {
    /* telemetry must never change or break an answer */
  }
}
