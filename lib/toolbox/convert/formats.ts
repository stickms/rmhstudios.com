/**
 * The file converter's formats (`/tools/convert`): what a dropped file is, what it can become, and the default.
 *
 * A file converts within its own kind (a video to another video, a picture to another picture), plus the crossings
 * that make sense: a video can give up its sound, its frames or a GIF; a GIF can become a video or its frames. Pure and
 * client-safe; the engines that do the work are in `components/toolbox/convert/`, and the toolbox suite tests this.
 */

/** What a file is, as the converter treats it. `animation` is a GIF: moving pictures with no sound. */
export type InputKind = 'video' | 'audio' | 'animation' | 'image' | 'data';

/** What a conversion produces, which decides the settings that apply to it. */
export type OutputKind = 'video' | 'audio' | 'animation' | 'frames' | 'image' | 'data';

/** Which engine does the work: ffmpeg (WebAssembly), the browser's canvas, or the data parsers. */
export type Engine = 'ffmpeg' | 'canvas' | 'data';

export type TargetId =
  | 'mp4'
  | 'webm'
  | 'mov'
  | 'mkv'
  | 'avi'
  | 'gif'
  | 'webp-anim'
  | 'apng'
  | 'mp3'
  | 'm4a'
  | 'wav'
  | 'ogg'
  | 'opus'
  | 'flac'
  | 'frames-png'
  | 'frames-jpg'
  | 'frame'
  | 'png'
  | 'jpg'
  | 'webp'
  | 'avif'
  | 'bmp'
  | 'ico'
  | 'gif-still'
  | 'json'
  | 'yaml'
  | 'toml'
  | 'csv';

export interface Target {
  id: TargetId;
  /** The format's own name, which is not translated (MP4, FLAC). Words around it are, in the UI. */
  label: string;
  output: OutputKind;
  /** The file extension written, without the dot. A frame sequence is zipped. */
  ext: string;
  mime: string;
}

export const TARGETS: Record<TargetId, Target> = {
  mp4: { id: 'mp4', label: 'MP4', output: 'video', ext: 'mp4', mime: 'video/mp4' },
  webm: { id: 'webm', label: 'WebM', output: 'video', ext: 'webm', mime: 'video/webm' },
  mov: { id: 'mov', label: 'MOV', output: 'video', ext: 'mov', mime: 'video/quicktime' },
  mkv: { id: 'mkv', label: 'MKV', output: 'video', ext: 'mkv', mime: 'video/x-matroska' },
  avi: { id: 'avi', label: 'AVI', output: 'video', ext: 'avi', mime: 'video/x-msvideo' },
  gif: { id: 'gif', label: 'GIF', output: 'animation', ext: 'gif', mime: 'image/gif' },
  'webp-anim': { id: 'webp-anim', label: 'WebP', output: 'animation', ext: 'webp', mime: 'image/webp' },
  apng: { id: 'apng', label: 'APNG', output: 'animation', ext: 'png', mime: 'image/apng' },
  mp3: { id: 'mp3', label: 'MP3', output: 'audio', ext: 'mp3', mime: 'audio/mpeg' },
  m4a: { id: 'm4a', label: 'M4A (AAC)', output: 'audio', ext: 'm4a', mime: 'audio/mp4' },
  wav: { id: 'wav', label: 'WAV', output: 'audio', ext: 'wav', mime: 'audio/wav' },
  ogg: { id: 'ogg', label: 'OGG (Vorbis)', output: 'audio', ext: 'ogg', mime: 'audio/ogg' },
  opus: { id: 'opus', label: 'Opus', output: 'audio', ext: 'opus', mime: 'audio/ogg' },
  flac: { id: 'flac', label: 'FLAC', output: 'audio', ext: 'flac', mime: 'audio/flac' },
  'frames-png': { id: 'frames-png', label: 'PNG', output: 'frames', ext: 'zip', mime: 'application/zip' },
  'frames-jpg': { id: 'frames-jpg', label: 'JPEG', output: 'frames', ext: 'zip', mime: 'application/zip' },
  frame: { id: 'frame', label: 'PNG', output: 'image', ext: 'png', mime: 'image/png' },
  png: { id: 'png', label: 'PNG', output: 'image', ext: 'png', mime: 'image/png' },
  jpg: { id: 'jpg', label: 'JPEG', output: 'image', ext: 'jpg', mime: 'image/jpeg' },
  webp: { id: 'webp', label: 'WebP', output: 'image', ext: 'webp', mime: 'image/webp' },
  avif: { id: 'avif', label: 'AVIF', output: 'image', ext: 'avif', mime: 'image/avif' },
  bmp: { id: 'bmp', label: 'BMP', output: 'image', ext: 'bmp', mime: 'image/bmp' },
  ico: { id: 'ico', label: 'ICO', output: 'image', ext: 'ico', mime: 'image/x-icon' },
  'gif-still': { id: 'gif-still', label: 'GIF', output: 'image', ext: 'gif', mime: 'image/gif' },
  json: { id: 'json', label: 'JSON', output: 'data', ext: 'json', mime: 'application/json' },
  yaml: { id: 'yaml', label: 'YAML', output: 'data', ext: 'yaml', mime: 'application/yaml' },
  toml: { id: 'toml', label: 'TOML', output: 'data', ext: 'toml', mime: 'application/toml' },
  csv: { id: 'csv', label: 'CSV', output: 'data', ext: 'csv', mime: 'text/csv' },
};

const EXT_KIND: Record<string, InputKind> = {};
const add = (kind: InputKind, exts: string) => {
  for (const ext of exts.split(' ')) EXT_KIND[ext] = kind;
};
add('video', 'mp4 m4v mov qt webm mkv avi wmv flv mpeg mpg mpe ts mts m2ts 3gp 3g2 ogv vob f4v asf');
add('audio', 'mp3 wav wave ogg oga opus flac m4a m4b aac wma aif aiff aifc amr weba caf ac3 mka au snd');
add('animation', 'gif');
add('image', 'png apng jpg jpeg jfif pjpeg webp avif bmp dib ico cur svg tif tiff heic heif');
add('data', 'json yaml yml toml csv tsv');

/** The lower-case extension of a file name, without the dot; empty when it has none. */
export function extensionOf(name: string): string {
  const dot = name.lastIndexOf('.');
  return dot > 0 && dot < name.length - 1 ? name.slice(dot + 1).toLowerCase() : '';
}

/** What a file is, from its extension and then its MIME type; `null` when the converter cannot take it. */
export function detectKind(name: string, mime = ''): InputKind | null {
  const byExt = EXT_KIND[extensionOf(name)];
  if (byExt) return byExt;
  if (mime === 'image/gif') return 'animation';
  if (mime.startsWith('video/')) return 'video';
  if (mime.startsWith('audio/')) return 'audio';
  if (mime.startsWith('image/')) return 'image';
  if (mime === 'application/json' || mime === 'text/csv' || mime.endsWith('yaml') || mime.endsWith('toml')) return 'data';
  return null;
}

/** A group of choices in the "Convert to" list. `key` names the group's translated heading. */
export interface TargetGroup {
  key: 'video' | 'animation' | 'audio' | 'audio-only' | 'frames' | 'frame' | 'image' | 'data';
  targets: TargetId[];
}

const VIDEO: TargetId[] = ['mp4', 'webm', 'mov', 'mkv', 'avi'];
const ANIMATION: TargetId[] = ['gif', 'webp-anim', 'apng'];
const AUDIO: TargetId[] = ['mp3', 'm4a', 'wav', 'ogg', 'opus', 'flac'];
const FRAMES: TargetId[] = ['frames-png', 'frames-jpg'];
const IMAGE: TargetId[] = ['png', 'jpg', 'webp', 'avif', 'bmp', 'ico', 'gif-still'];
const DATA: TargetId[] = ['json', 'yaml', 'toml', 'csv'];

/** Everything a file of `kind` can become, grouped for the list. */
export function targetGroups(kind: InputKind): TargetGroup[] {
  switch (kind) {
    case 'video':
      return [
        { key: 'video', targets: VIDEO },
        { key: 'animation', targets: ANIMATION },
        { key: 'audio-only', targets: AUDIO },
        { key: 'frames', targets: FRAMES },
        { key: 'frame', targets: ['frame'] },
      ];
    case 'animation':
      return [
        { key: 'video', targets: VIDEO },
        { key: 'animation', targets: ANIMATION },
        { key: 'frames', targets: FRAMES },
        { key: 'frame', targets: ['frame'] },
      ];
    case 'audio':
      return [{ key: 'audio', targets: AUDIO }];
    case 'image':
      return [{ key: 'image', targets: IMAGE }];
    case 'data':
      return [{ key: 'data', targets: DATA }];
  }
}

export function targetsFor(kind: InputKind): TargetId[] {
  return targetGroups(kind).flatMap((group) => group.targets);
}

/** The target a file of this format would be converted to without changing anything, if any. */
function sameFormat(ext: string): TargetId | null {
  const map: Record<string, TargetId> = {
    mp4: 'mp4', m4v: 'mp4', webm: 'webm', mov: 'mov', qt: 'mov', mkv: 'mkv', avi: 'avi', gif: 'gif',
    mp3: 'mp3', m4a: 'm4a', wav: 'wav', wave: 'wav', ogg: 'ogg', oga: 'ogg', opus: 'opus', flac: 'flac',
    png: 'png', jpg: 'jpg', jpeg: 'jpg', jfif: 'jpg', webp: 'webp', avif: 'avif', bmp: 'bmp', ico: 'ico',
    json: 'json', yaml: 'yaml', yml: 'yaml', toml: 'toml', csv: 'csv',
  };
  return map[ext] ?? null;
}

/** The first choice per kind when the visitor has not picked one: the most widely playable format. */
const PREFERENCE: Record<InputKind, TargetId[]> = {
  video: ['mp4', 'webm'],
  animation: ['mp4', 'webp-anim'],
  audio: ['mp3', 'm4a'],
  image: ['png', 'jpg'],
  data: ['json', 'yaml'],
};

/**
 * The target a new file starts on: the visitor's last choice for its kind when that is a change of format, else the
 * first preferred format that is not the one it already is. Photos from a phone (HEIC, AVIF, TIFF) go to JPEG.
 */
export function defaultTarget(kind: InputKind, name: string, remembered?: TargetId | null): TargetId {
  const ext = extensionOf(name);
  const same = sameFormat(ext);
  const allowed = targetsFor(kind);
  if (remembered && allowed.includes(remembered) && remembered !== same) return remembered;
  if (kind === 'image' && ['heic', 'heif', 'avif', 'tif', 'tiff'].includes(ext)) return 'jpg';
  return PREFERENCE[kind].find((id) => id !== same) ?? PREFERENCE[kind][0]!;
}

/** Whether `target` needs ffmpeg for a file of `kind`. Pictures use the browser's canvas, except a still GIF. */
export function engineFor(kind: InputKind, target: TargetId): Engine {
  if (kind === 'data') return 'data';
  if (kind === 'image') return target === 'gif-still' ? 'ffmpeg' : 'canvas';
  return 'ffmpeg';
}

/** The downloaded file's name: the old stem and the new extension, marked when the extension did not change. */
export function outputFileName(inputName: string, target: TargetId): string {
  const t = TARGETS[target];
  const stem = inputName.replace(/\.[^./\\]+$/, '') || 'file';
  if (t.output === 'frames') return `${stem}-frames.zip`;
  if (target === 'frame') return `${stem}-frame.png`;
  const name = `${stem}.${t.ext}`;
  return name.toLowerCase() === inputName.toLowerCase() ? `${stem}-converted.${t.ext}` : name;
}

/** Above this the browser may run out of memory: WebAssembly has at most 2 GB, and ffmpeg holds input and output. */
export const LARGE_FILE_BYTES = 1024 * 1024 * 1024;
