/** Resolve after `ms`. A wait that can be cancelled needs its own version, since callers differ on what an abort does. */
export const sleep = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));
