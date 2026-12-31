/**
 * What RMH Music in Rust takes from the TypeScript as data (`pnpm games:tables rmhmusic`): each entry is written to
 * `data/<name>.json`.
 */
import {
  PATH,
  PIANO_PATH,
  VOICE_PATH,
} from "@/lib/rmhmusic/learn/content/path";

export default {
  path: { guitar: PATH, piano: PIANO_PATH, voice: VOICE_PATH },
};
