/** The game's words: language files as bytes, and which of them count for a language. */
import {
  buildTokens,
  gameLanguageFiles,
  hudLanguageFiles,
  languageForSite,
  layeredTokens,
  parseLanguageBytes,
  tfLanguageOf,
} from "@/lib/tf2-hud/localisation";
import { substituteLabel } from "@/lib/tf2-hud/scene/build";
import type { Case } from "../../../../scripts/web-rs/compare";
import { dice } from "./base";

export const KEPT = 45;
type Dice = ReturnType<typeof dice>;

const TOKENS = ["TF_Foo", "#tf_foo", "Attack", "É_x", "GameUI_Ok", "A"];
const SAYS = [
  "Foo",
  "Zwei\\nZeilen",
  'a \\"b\\" \\\\n \\q',
  "%health% &1",
  "日本語 \u{1f600}",
  "",
  "tab\\t",
  "#A",
];
const LANGUAGES = ["english", "german", "schinese", "x"];
const LOCALES = [
  "en",
  "zh",
  "es",
  "fr",
  "pt",
  "ru",
  "de",
  "ja",
  "ko",
  "it",
  "vi",
  "tr",
  "pl",
  "nl",
  "cs",
  "el",
  "ro",
  "sv",
  "th",
  "uk",
  "hu",
  "da",
  "fi",
  "nb",
  "no",
  "bg",
  "ar",
  "hi",
  "",
  "zh-TW",
  "zh_HK",
  "zh-Hant-TW",
  "zh-cn",
  "pt-PT",
  "pt-BR",
  "es-419",
  "es-ES",
  "es_MX",
  "DE_at",
  "e",
  "-",
];
const PATHS = [
  "resource/tf_english.txt",
  "resource/tf_german.txt",
  "Resource/My_HUD_German.TXT",
  "resource/hud_english.txt",
  "resource/hud_schinese.txt",
  "resource/_english.txt",
  "resource/a_b.txt",
  "resource/ui/hud_english.txt",
  "resource/hud_english.res",
  "resource/english.txt",
  "x/hud_german.txt",
  "resource/chat_german.txt",
  "resource/b_x.txt",
  "resource/é_german.txt",
];

function words(d: Dice): string {
  const tokens = Array.from(
    { length: d.upTo(8) },
    () =>
      `"${d.pick(TOKENS)}" "${d.pick(SAYS)}"${d.pick(["", "", " [$X360]", " [$WIN32]"])}`,
  );
  const language =
    d.next() < 0.9 ? `"Language" "${d.pick(["English", "GERMAN", ""])}"` : "";
  let text = `"lang"\n{\n${language}\n"Tokens"\n{\n${tokens.join("\n")}\n}\n}\n`;
  if (d.next() < 0.2) {
    const at = d.upTo(text.length);
    text =
      text.slice(0, at) +
      d.pick(['"', "}", "{", ""]) +
      text.slice(at + d.upTo(5));
  }
  return text;
}

function bytes(d: Dice): number[] {
  const text = d.pick(["", "", "\ufeff"]) + words(d);
  const kind = d.upTo(4);
  let out: number[];
  if (kind < 2) {
    const pairs = Array.from(text, (_, i) => i).flatMap((i) =>
      i < text.length
        ? [text.charCodeAt(i) & 255, text.charCodeAt(i) >> 8]
        : [],
    );
    if (kind)
      for (let i = 0; i + 1 < pairs.length; i += 2)
        [pairs[i], pairs[i + 1]] = [pairs[i + 1]!, pairs[i]!];
    out = [...(kind ? [0xfe, 0xff] : [0xff, 0xfe]), ...pairs];
  } else
    out = [...(kind === 2 ? [0xef, 0xbb, 0xbf] : []), ...Buffer.from(text)];
  // Cut, or with a byte that belongs to nothing.
  if (d.next() < 0.25) out = out.slice(0, d.upTo(out.length));
  if (d.next() < 0.25) out[d.upTo(out.length)] = d.pick([0xd8, 0xff, 0xc3, 0]);
  return out;
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) {
    const d = dice(i * 6151 + 3);
    const language = d.pick(LANGUAGES);
    const paths = PATHS.filter(() => d.next() < 0.4);
    const files: Record<string, number[]> = {};
    for (const path of [
      ...gameLanguageFiles("english"),
      ...gameLanguageFiles(language),
    ])
      if (d.next() < 0.25) files[path] = bytes(d);
    for (const path of paths)
      if (d.next() < 0.5) files[`hud:${path}`] = bytes(d);
    const read = new Map(
      Object.entries(files).map(([path, all]) => [
        path,
        Uint8Array.from(all, (byte) => byte ?? 0),
      ]),
    );
    const locale = d.pick(LOCALES);
    const fallback = new Map([
      ["a", "fallback"],
      ["only", "fallback"],
    ]);
    const game = (path: string) => read.get(path);
    const tokens = layeredTokens({
      language,
      readGame: game,
      readHud: (path) => read.get(`hud:${path}`),
      hudPaths: paths,
      fallback,
    });
    yield {
      ask: {
        language,
        paths,
        locale,
        files: Object.fromEntries(
          [...read].map(([path, all]) => [
            path,
            Buffer.from(all).toString("hex"),
          ]),
        ),
      },
      got: {
        texts: Object.fromEntries(
          [...read].map(([path, all]) => [
            path,
            parseLanguageBytes(all).language ?? null,
          ]),
        ),
        tokens: Object.fromEntries(tokens),
        said: TOKENS.map((token) =>
          substituteLabel(`#${token}`, new Map([["health", "7"]]), tokens),
        ),
        plain: Object.fromEntries(buildTokens(language, game)),
        paths: hudLanguageFiles(paths, language),
        site: [
          tfLanguageOf(locale) ?? null,
          languageForSite(locale, (path) => path !== "resource/tf_french.txt"),
        ],
      },
    };
  }
}
