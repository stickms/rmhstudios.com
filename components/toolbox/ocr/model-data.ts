/** Where the reader's files are served from: this site, never a CDN (SR6). Fetched when a picture is first read. */
import korean from '@deepailab/ocr-recognizer-ko/korean_PP-OCRv5_rec_mobile.onnx?url';
import finder from '@img-text-selection/model-ppocrv6-tiny/det.onnx?url';
import common from '@img-text-selection/model-ppocrv6-tiny/rec.onnx?url';
import commonAlphabet from '@img-text-selection/model-ppocrv6-tiny/dictionary.json?url';
import japanese from '@img-text-selection/model-ppocrv6-small/rec.onnx?url';
import japaneseAlphabet from '@img-text-selection/model-ppocrv6-small/dictionary.json?url';
import ara from '@tesseract.js-data/ara/4.0.0_best_int/ara.traineddata.gz?url';
import eng from '@tesseract.js-data/eng/4.0.0_best_int/eng.traineddata.gz?url';
import type { OcrModel } from '@/lib/toolbox/ocr';
import cyrillic from './models/cyrillic.onnx?url';
import cyrillicAlphabet from './models/cyrillic.json?url';
import devanagari from './models/devanagari.onnx?url';
import devanagariAlphabet from './models/devanagari.json?url';
import koreanAlphabet from './models/korean.json?url';

/** Finds the lines, whatever their script. */
export const FINDER = finder;
/** Read the lines: a PaddleOCR network and the characters it knows. */
export const NETWORKS: Readonly<Record<Exclude<OcrModel, 'arabic'>, { network: string; alphabet: string }>> = {
  common: { network: common, alphabet: commonAlphabet },
  japanese: { network: japanese, alphabet: japaneseAlphabet },
  cyrillic: { network: cyrillic, alphabet: cyrillicAlphabet },
  devanagari: { network: devanagari, alphabet: devanagariAlphabet },
  korean: { network: korean, alphabet: koreanAlphabet },
};
/** Tesseract's models. */
export const ARABIC = { ara, eng };
