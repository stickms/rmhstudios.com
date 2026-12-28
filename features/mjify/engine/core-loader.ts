/** Page-thread loading of the core: the one fetch + compile, and the page's shared sim instance. */
import { compileWasm } from '@/lib/core/compile-wasm';
import wasmUrl from './wasm/mjify_core.wasm?url';
import { instantiateCore } from './core';
import type { Core } from './types';

let modulePromise: Promise<WebAssembly.Module> | null = null;
let corePromise: Promise<Core> | null = null;

/** Fetch and compile once per page; a failure is not remembered, so a later call retries. */
export function loadCoreModule(): Promise<WebAssembly.Module> {
  if (!modulePromise) {
    const attempt = compileWasm(wasmUrl);
    modulePromise = attempt;
    attempt.catch(() => {
      if (modulePromise === attempt) modulePromise = null;
    });
  }
  return modulePromise;
}

/** The page thread's one instance (the physics sim only; solving happens in the worker). */
export function getPageCore(): Promise<Core> {
  if (!corePromise) {
    const attempt = loadCoreModule().then(instantiateCore);
    corePromise = attempt;
    attempt.catch(() => {
      if (corePromise === attempt) corePromise = null;
    });
  }
  return corePromise;
}
