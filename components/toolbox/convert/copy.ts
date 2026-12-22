import type { TFunction } from 'i18next';
import type { InputKind, TargetGroup } from '@/lib/toolbox/convert/formats';
import type { JobFailure, JobStage } from './run-job';

/** Words shared by the converter, compressor and clipper, through `t()` in the `toolbox` namespace. */

export function groupLabel(t: TFunction, key: TargetGroup['key']): string {
  switch (key) {
    case 'video':
      return t('fc-group-video', { ns: 'toolbox', defaultValue: 'Video' });
    case 'animation':
      return t('fc-group-animation', { ns: 'toolbox', defaultValue: 'Animation' });
    case 'audio':
      return t('fc-group-audio', { ns: 'toolbox', defaultValue: 'Audio' });
    case 'audio-only':
      return t('fc-group-audio-only', { ns: 'toolbox', defaultValue: 'Audio only' });
    case 'frames':
      return t('fc-group-frames', { ns: 'toolbox', defaultValue: 'Every frame (ZIP)' });
    case 'frame':
      return t('fc-group-frame', { ns: 'toolbox', defaultValue: 'One frame' });
    case 'image':
      return t('fc-group-image', { ns: 'toolbox', defaultValue: 'Picture' });
    case 'data':
      return t('fc-group-data', { ns: 'toolbox', defaultValue: 'Data' });
  }
}

export function kindLabel(t: TFunction, kind: InputKind): string {
  switch (kind) {
    case 'video':
      return t('fc-kind-video', { ns: 'toolbox', defaultValue: 'Video' });
    case 'audio':
      return t('fc-kind-audio', { ns: 'toolbox', defaultValue: 'Audio' });
    case 'animation':
      return t('fc-kind-animation', { ns: 'toolbox', defaultValue: 'GIF' });
    case 'image':
      return t('fc-kind-image', { ns: 'toolbox', defaultValue: 'Picture' });
    case 'data':
      return t('fc-kind-data', { ns: 'toolbox', defaultValue: 'Data' });
  }
}

export function stageLabel(t: TFunction, stage: JobStage | undefined, attempt = 0): string {
  switch (stage) {
    case 'loading':
      return t('fc-stage-loading', { ns: 'toolbox', defaultValue: 'Starting the converter' });
    case 'reading':
      return t('fc-stage-reading', { ns: 'toolbox', defaultValue: 'Reading the file' });
    case 'fitting':
      return t('fc-stage-fitting', { ns: 'toolbox', defaultValue: 'Too big, trying again smaller (try {{n}})', n: attempt + 1 });
    case 'packing':
      return t('fc-stage-packing', { ns: 'toolbox', defaultValue: 'Packing the frames' });
    default:
      return t('fc-stage-working', { ns: 'toolbox', defaultValue: 'Converting' });
  }
}

/** What went wrong, and what to do next, in two sentences at most. */
export function failureText(t: TFunction, reason: JobFailure | undefined): string {
  switch (reason) {
    case 'no-audio':
      return t('fc-err-no-audio', { ns: 'toolbox', defaultValue: 'This file has no sound to keep. Choose a video or picture format.' });
    case 'no-video':
      return t('fc-err-no-video', { ns: 'toolbox', defaultValue: 'This file has no picture. Choose an audio format.' });
    case 'unreadable':
      return t('fc-err-unreadable', { ns: 'toolbox', defaultValue: 'This file could not be read. It may be damaged, or in a format the browser cannot open.' });
    case 'memory':
      return t('fc-err-memory', { ns: 'toolbox', defaultValue: 'The browser ran out of memory. Try a shorter clip or a smaller size.' });
    case 'copy-unsupported':
      return t('fc-err-copy', { ns: 'toolbox', defaultValue: 'These streams cannot be copied into that format. Turn off the fast cut or copying, or pick another format.' });
    case 'load-failed':
      return t('fc-err-load', { ns: 'toolbox', defaultValue: 'The converter could not be downloaded. Check the connection and try again.' });
    case 'outdated':
      return t('fc-err-outdated', { ns: 'toolbox', defaultValue: 'The site was updated while this page was open. Reload the page and add your files again.' });
    case 'start-failed':
      return t('fc-err-start', { ns: 'toolbox', defaultValue: 'The converter could not start in this browser. Update the browser, or try another one.' });
    case 'encode-unsupported':
      return t('fc-err-encode', { ns: 'toolbox', defaultValue: 'This browser cannot write that picture format. Choose PNG, JPEG or another format.' });
    case 'too-large':
      return t('fc-err-too-large', { ns: 'toolbox', defaultValue: 'This picture is too large for the browser to draw. Set a smaller width or height under More settings.' });
    case 'data-too-large':
      return t('fc-err-data-too-large', { ns: 'toolbox', defaultValue: 'Data files up to 20 MB can be converted here, and this one is larger.' });
    case 'too-small':
      return t('fc-err-too-small', { ns: 'toolbox', defaultValue: 'That size is too small for this file. Allow a larger size or clip it shorter.' });
    case 'size-lossless':
      return t('fc-err-lossless', { ns: 'toolbox', defaultValue: 'WAV and FLAC keep every detail, so their size cannot be chosen. Pick MP3, M4A, OGG or Opus.' });
    case 'no-length':
      return t('fc-err-no-length', { ns: 'toolbox', defaultValue: 'The length of this file could not be read, so a size cannot be aimed for. Convert it without a size limit.' });
    case 'data-parse':
      return t('fc-err-data', { ns: 'toolbox', defaultValue: 'This data file could not be read in its format. Check it for a syntax error.' });
    case 'toml-root':
      return t('fc-err-toml', { ns: 'toolbox', defaultValue: 'TOML needs a table at the top level, and this file holds a list or a single value.' });
    case 'csv-shape':
      return t('fc-err-csv', { ns: 'toolbox', defaultValue: 'CSV needs a list of rows. This file holds something else at the top level.' });
    case 'cancelled':
      return t('fc-err-cancelled', { ns: 'toolbox', defaultValue: 'Cancelled.' });
    default:
      return t('fc-err-unknown', { ns: 'toolbox', defaultValue: 'The conversion failed. Try another format or other settings.' });
  }
}
