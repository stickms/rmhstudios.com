import type { Domain } from './cases';

export const delight: Domain = {
  name: 'delight',
  cases: [
    {
      endpoint: 'GET /api/delight/config',
      paths: ['/api/delight/config'],
      fresh: true,
    },
  ],
};
