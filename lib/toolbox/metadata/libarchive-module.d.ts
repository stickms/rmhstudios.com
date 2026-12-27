/** The compiled module inside libarchive.js, which its package gives no types for. */
declare module 'libarchive.js/src/webworker/wasm-gen/libarchive.js' {
  const make: (options: { wasmBinary: ArrayBuffer | Uint8Array }) => Promise<unknown>;
  export default make;
}
