/**
 * What the Rust Deadlock pages (web-rs/crates/ui/src/pages/deadlock/) take from the React app and from `Intl`: how each
 * language writes a number, and the version of the tracker's own share cards.
 */
import { LOCALES } from "@/lib/i18n/config";
import { DEADLOCK_CARD_VERSION } from "@/lib/og/static-card-index";

/** One language's numbers, as `calc/deadlock.rs` reads them. `units` are compact notation's, smallest first. */
function numbers(locale: string) {
  const plain = new Intl.NumberFormat(locale);
  const parts = plain.formatToParts(1234567.5);
  const of = (type: string, fallback: string) =>
    parts.find((p) => p.type === type)?.value ?? fallback;
  const compact = new Intl.NumberFormat(locale, {
    notation: "compact",
    maximumFractionDigits: 1,
  });
  const units: [number, number, string][] = [];
  for (let power = 3; power <= 15; power += 1) {
    const at = 10 ** power;
    const written = compact.formatToParts(at);
    if (!written.some((p) => p.type === "compact")) continue;
    const number = ["integer", "group", "decimal", "fraction"];
    const digits = written.filter(
      (p) => p.type === "integer" || p.type === "fraction",
    );
    const value = Number(digits.map((p) => p.value).join(""));
    const first = written.findIndex((p) => number.includes(p.type));
    const pattern = written
      .map((p, i) =>
        i === first ? "{n}" : number.includes(p.type) ? "" : p.value,
      )
      .join("");
    units.push([at, at / value, pattern]);
  }
  const percent = new Intl.NumberFormat(locale, { style: "percent" })
    .formatToParts(0.5)
    .map((p) => (p.type === "integer" ? "{n}" : p.value))
    .join("");
  const minus = new Intl.NumberFormat(locale)
    .formatToParts(-1)
    .find((p) => p.type === "minusSign");
  return {
    group: of("group", ","),
    decimal: of("decimal", "."),
    // Some languages group only from five digits; India groups by two above the thousand.
    min: plain.format(1000).length === 4 ? 2 : 1,
    indian: /^\d\d\D\d\d\D\d{3}/.test(plain.format(1234567)),
    minus: minus?.value ?? "-",
    percent,
    units,
  };
}

export function deadlockData() {
  return {
    card: DEADLOCK_CARD_VERSION,
    numbers: Object.fromEntries(
      LOCALES.map((locale) => [locale, numbers(locale)]),
    ),
  };
}
