/** The compiled module inside tesseract.js-core, whose package has no types. */
declare module 'tesseract.js-core/tesseract-core-simd-lstm.js' {
  const make: (options: import('./ocr-tesseract').TesseractOptions) => Promise<import('./ocr-tesseract').TesseractCore>;
  export default make;
}
