import type { GameReport } from '../schema';

export const report = (over: Partial<GameReport> = {}): GameReport => ({
  version: '0.7.1',
  commit: '1a2b3c4d5',
  os: 'Windows 11',
  processor: 'AMD Ryzen 7 5800X',
  graphics: 'NVIDIA GeForce RTX 3070',
  driver: '31.0.15.3623',
  preset: 'high',
  kind: 'error',
  seconds: 620,
  errors: [
    {
      text: "Invalid get index '3' on a base",
      at: ['res://scripts/client/world.gd:120 in _ready'],
    },
  ],
  ...over,
});
