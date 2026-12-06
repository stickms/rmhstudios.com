/**
 * The engine modules the page uses, loaded together on the client. They stay behind dynamic import() so the
 * server render and the route chunk carry none of the WASM, WebGL or worker code.
 */
export async function loadEngine() {
  const [image, target, draw, storage, presets, gl, simRunner, coreLoader, clientModule] = await Promise.all([
    import('../engine/image'),
    import('../engine/target'),
    import('../engine/draw'),
    import('../engine/storage'),
    import('../engine/presets'),
    import('../engine/render/voronoi-gl'),
    import('../engine/sim-runner'),
    import('../engine/core-loader'),
    import('../engine/client'),
  ]);
  return { image, target, draw, storage, presets, gl, simRunner, coreLoader, clientModule };
}

export type Engine = Awaited<ReturnType<typeof loadEngine>>;

let loading: Promise<Engine> | null = null;

/** One load per page; a failure is not cached. */
export function getEngine(): Promise<Engine> {
  if (!loading) {
    const attempt = loadEngine();
    loading = attempt;
    attempt.catch(() => {
      if (loading === attempt) loading = null;
    });
  }
  return loading;
}
