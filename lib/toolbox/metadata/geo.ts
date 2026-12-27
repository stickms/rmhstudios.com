/** Places as the editor shows them, "40.7128, -74.006", and as files store them. Pure. */

export interface Place {
  lat: number;
  lon: number;
}

/** Two decimal numbers, or null. Accepts what a map copies: "40.7128, -74.0060", "40.7128° N, 74.006° W". */
export function parsePlace(text: string): Place | null {
  const m = /^\s*([+-]?\d+(?:\.\d+)?)\s*°?\s*([NS])?\s*[,;\s]\s*([+-]?\d+(?:\.\d+)?)\s*°?\s*([EW])?\s*$/i.exec(text);
  if (!m) return null;
  const lat = Number(m[1]) * (m[2]?.toUpperCase() === 'S' ? -1 : 1);
  const lon = Number(m[3]) * (m[4]?.toUpperCase() === 'W' ? -1 : 1);
  return Math.abs(lat) <= 90 && Math.abs(lon) <= 180 ? { lat, lon } : null;
}

const round = (n: number): string => String(Number(n.toFixed(6)));
export const formatPlace = ({ lat, lon }: Place): string => `${round(lat)}, ${round(lon)}`;

/** ISO 6709, as cameras write it in a video: "+40.7128-074.0060+010.000/". */
export function parseIso6709(text: string): Place | null {
  const m = /^([+-]\d{1,3}(?:\.\d+)?)([+-]\d{1,3}(?:\.\d+)?)/.exec(text.trim());
  return m ? { lat: Number(m[1]), lon: Number(m[2]) } : null;
}

export function toIso6709({ lat, lon }: Place): string {
  const part = (n: number, digits: number) => `${n < 0 ? '-' : '+'}${Math.abs(n).toFixed(4).padStart(digits + 5, '0')}`;
  return `${part(lat, 2)}${part(lon, 3)}/`;
}
