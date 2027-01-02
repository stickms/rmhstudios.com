/**
 * Contracts for the med schools endpoints, one module per area. Client-safe: no zod, no server imports.
 * Add an endpoint to its area's module; importers keep this path.
 */

export * from './aliases.contract';
export * from './public.contract';
export * from './tracker.contract';
export * from './lists.contract';
export * from './ask.contract';
export * from './secondaries.contract';
