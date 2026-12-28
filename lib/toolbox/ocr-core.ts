/** Starts the Tesseract that tesseract.js-core ships. Apart from `ocr-tesseract.ts` so that only the worker carries it. */
import make from 'tesseract.js-core/tesseract-core-simd-lstm.js';
import type { TesseractCore, TesseractOptions } from './ocr-tesseract';

const quiet = () => {};

export const loadTesseract = (options: TesseractOptions): Promise<TesseractCore> => make({ print: quiet, printErr: quiet, ...options });
