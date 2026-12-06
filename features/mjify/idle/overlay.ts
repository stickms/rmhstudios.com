// Task 8 replaces this file
import type { IdleEngine } from './types';

export function createIdleEngine(): IdleEngine {
  return { prepare: () => Promise.resolve(null) };
}
