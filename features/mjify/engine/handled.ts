/**
 * Marks a promise as handled without turning its failure into a value. The rejection still reaches every caller that
 * awaits `promise`; this only keeps the copy nobody awaits (the loser of a race, a readiness signal nobody is waiting
 * on yet, a job with no result to wait for) from being reported as an unhandled rejection, which the site would send
 * as a client error. It is not a fallback: where a failure should become a value, use `orFallback`
 * (lib/errors/settle.ts).
 */
export function handled<T>(promise: Promise<T>): Promise<T> {
  promise.then(undefined, ignore);
  return promise;
}

function ignore(): void {}
