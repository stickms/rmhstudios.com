import { CHIP_FACE, SPLIT_WORDMARK, type ChipId } from './identities';

/**
 * The swatch strip, the hubs' one ornament: the destination's ground, ink and accent as three squares, then the family
 * its wordmark is set in. The squares are decoration; the family name is a brand fact and stays in Latin. No script.
 */
export function Swatches({ chip }: { chip: ChipId }) {
  return (
    <span className="hub-swatches">
      <span className="hub-swatch hub-swatch--bg" aria-hidden="true" />
      <span className="hub-swatch hub-swatch--ink" aria-hidden="true" />
      <span className="hub-swatch hub-swatch--accent" aria-hidden="true" />
      <span className="hub-swatch-name" dir="ltr">
        {CHIP_FACE[chip]}
      </span>
    </span>
  );
}

/**
 * A destination's name as its wordmark. Deeplink, Research and Fashion set "RMH" in a second face (hubs.css), and Rebar
 * & Rutabaga sets its ampersand in blackletter. The text is the plain name either way, so a reader hears it once.
 */
export function Wordmark({ chip, name }: { chip: ChipId; name: string }) {
  if (chip === 'rebar') {
    const [a, b] = name.split(' & ');
    return (
      <>
        {a} <span className="hub-amp">&amp;</span> {b}
      </>
    );
  }
  if (SPLIT_WORDMARK.has(chip) && name.startsWith('RMH ')) {
    return (
      <>
        <span className="hub-rmh">RMH</span> {name.slice(4)}
      </>
    );
  }
  return <>{name}</>;
}
