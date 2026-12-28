/** Fetch and compile a WebAssembly file served by the site (docs/rust-wasm.md). */
export async function compileWasm(url: string): Promise<WebAssembly.Module> {
  try {
    return await WebAssembly.compileStreaming(fetch(url));
  } catch {
    // A server that does not answer `application/wasm`, or a browser without streaming, still gets the bytes.
    const response = await fetch(url);
    if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
    return WebAssembly.compile(await response.arrayBuffer());
  }
}
