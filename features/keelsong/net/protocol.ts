/** Wire contract between the browser and the games hub. Everything is prefixed `ks:` (the hub isolates by prefix). */
import { z } from 'zod';
import type { Snapshot } from '../engine/types';

export const C2S = { JOIN: 'ks:join', LEAVE: 'ks:leave', POSE: 'ks:pose', ACT: 'ks:act', LIST: 'ks:list' } as const;
export const S2C = { SNAP: 'ks:snap' } as const;

const angle = z.number().finite().min(-100).max(100);
const metre = z.number().finite().min(-5000).max(5000);

export const poseSchema = z.object({
  x: metre,
  y: metre,
  z: metre,
  yaw: angle,
  pitch: angle,
  roll: angle,
  cut: z.boolean(),
});

export const actionSchema = z.discriminatedUnion('a', [
  z.object({ a: z.literal('use') }),
  z.object({ a: z.literal('hook') }),
  z.object({ a: z.literal('buoy') }),
  z.object({ a: z.literal('buyBuoy') }),
  z.object({ a: z.literal('buy'), id: z.enum(['cutter', 'flask', 'wings']) }),
]);

export const joinSchema = z.object({
  /** Empty: join any open crew, or start one. */
  code: z.string().max(8).default(''),
  name: z.string().max(40).default(''),
  /** Start a private crew that only its code can reach. */
  hidden: z.boolean().default(false),
});
export type JoinRequest = z.input<typeof joinSchema>;

export type JoinReply =
  | { ok: true; id: string; code: string; snap: Snapshot }
  | { ok: false; why: 'full' | 'missing' | 'busy' | 'bad' };

export interface CrewRow {
  code: string;
  crew: number;
  total: number;
}
